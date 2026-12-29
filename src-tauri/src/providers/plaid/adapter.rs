use std::sync::Arc;

use async_trait::async_trait;

use super::sync::{fetch_changes, SYNC_ATTEMPTS};
use super::{
    country_codes, plaid_error, LinkTokenRequest, PlaidAccount, PlaidApi, PlaidCredentialSource, PlaidCredentials,
    PlaidProduct,
};
use crate::error::{AppError, AppResult};
use crate::models::{BankAccountKind, BankConnection, BankProvider, BankProviderKind, PlaidEnvironment};
use crate::providers::{
    BankChanges, BankLinkOutcome, BankProviderAdapter, BankSyncError, FinishedBankLink, LinkedBank,
    ReportedBankAccount, StartedBankLink,
};
use crate::secrets::{Secret, SecretKey, SecretStore};

const LINK_CLIENT_NAME: &str = "Kauri";
const LINK_LANGUAGE: &str = "en";
const LINK_PRODUCTS: [PlaidProduct; 1] = [PlaidProduct::Transactions];
const TRANSACTION_HISTORY_DAYS: u16 = 730;

pub struct PlaidProvider {
    source: Arc<PlaidCredentialSource>,
    api: Arc<dyn PlaidApi>,
    tokens: Arc<dyn SecretStore>,
}

fn missing_keys_message(environment: PlaidEnvironment) -> &'static str {
    match environment {
        PlaidEnvironment::Sandbox => "Add your Plaid Sandbox credentials in Settings to sync this bank.",
        PlaidEnvironment::Production => "Add your Plaid Production credentials in Settings to sync this bank.",
    }
}

fn account_kind(account: &PlaidAccount) -> BankAccountKind {
    match (account.account_type.as_str(), account.subtype.as_deref()) {
        ("depository", Some("checking")) => BankAccountKind::Checking,
        ("depository", Some("savings")) => BankAccountKind::Savings,
        ("credit", _) => BankAccountKind::CreditCard,
        ("loan", _) => BankAccountKind::Loan,
        ("investment" | "brokerage", _) => BankAccountKind::Investment,
        _ => BankAccountKind::Other,
    }
}

fn reported_account(account: PlaidAccount) -> ReportedBankAccount {
    ReportedBankAccount {
        kind: account_kind(&account),
        external_id: account.account_id,
        name: account.name,
        official_name: account.official_name,
        mask: account.mask,
        iso_currency_code: account.balances.iso_currency_code,
    }
}

fn environment(provider: BankProvider) -> PlaidEnvironment {
    let BankProvider::Plaid { environment } = provider;
    environment
}

impl PlaidProvider {
    pub fn new(source: Arc<PlaidCredentialSource>, api: Arc<dyn PlaidApi>, tokens: Arc<dyn SecretStore>) -> Self {
        Self { source, api, tokens }
    }

    async fn link_credentials(&self, provider: BankProvider) -> AppResult<PlaidCredentials> {
        self.source.credentials_for(environment(provider)).await?.ok_or_else(|| {
            AppError::new("The Plaid credentials this sign-in started with were removed. Add them in Settings and connect the bank again.")
        })
    }

    async fn remove_item(&self, environment: PlaidEnvironment, token_key: &SecretKey) -> AppResult<bool> {
        let credentials = self.source.credentials_for(environment).await?;
        let access_token = self.tokens.get(token_key).await?;

        let (Some(credentials), Some(access_token)) = (credentials, access_token) else {
            return Ok(false);
        };

        match self.api.remove_item(&credentials, &access_token).await {
            Ok(()) => Ok(true),
            Err(error) if error.is_item_gone() => Ok(true),
            Err(error) => Err(plaid_error(error)),
        }
    }

    async fn forget_item(&self, credentials: &PlaidCredentials, access_token: &Secret, item_id: &str) {
        if let Err(cleanup) = self.api.remove_item(credentials, access_token).await {
            eprintln!("couldn't remove Plaid item {item_id} after a failed connection: {cleanup}");
        }
    }
}

#[async_trait]
impl BankProviderAdapter for PlaidProvider {
    fn kind(&self) -> BankProviderKind {
        BankProviderKind::Plaid
    }

    async fn start_link(&self, client_user_id: &str) -> AppResult<StartedBankLink> {
        let credentials = self.source.required_credentials().await?;

        let request = LinkTokenRequest {
            client_name: LINK_CLIENT_NAME.to_string(),
            client_user_id: client_user_id.to_string(),
            language: LINK_LANGUAGE.to_string(),
            country_codes: country_codes(),
            products: LINK_PRODUCTS.to_vec(),
            transactions_days_requested: TRANSACTION_HISTORY_DAYS,
        };

        let token = self
            .api
            .create_link_token(&credentials, &request)
            .await
            .map_err(plaid_error)?;

        Ok(StartedBankLink {
            provider: BankProvider::Plaid {
                environment: credentials.environment,
            },
            token: token.link_token,
            url: token.hosted_link_url,
            expires_at: token.expiration,
        })
    }

    async fn check_link(&self, link: &StartedBankLink) -> AppResult<BankLinkOutcome> {
        let credentials = self.link_credentials(link.provider).await?;

        let sessions = self
            .api
            .get_link_sessions(&credentials, &link.token)
            .await
            .map_err(plaid_error)?;

        // Opening the page again can start another session, so one that ended doesn't end the link while another is open.
        let all_ended = !sessions.is_empty() && sessions.iter().all(|session| session.ended);
        let last_error = sessions.last().and_then(|session| session.error.clone());

        if let Some(item) = sessions.into_iter().find_map(|session| session.added_item) {
            return Ok(BankLinkOutcome::Finished(FinishedBankLink {
                provider: link.provider,
                token: item.public_token,
                institution_id: item.institution_id,
                institution_name: item.institution_name,
            }));
        }

        Ok(match last_error {
            _ if !all_ended => BankLinkOutcome::Waiting,
            Some(message) => BankLinkOutcome::Failed(message),
            None => BankLinkOutcome::Canceled,
        })
    }

    async fn complete_link(&self, connection_id: &str, link: &FinishedBankLink) -> AppResult<LinkedBank> {
        let credentials = self.link_credentials(link.provider).await?;

        let exchange = self
            .api
            .exchange_public_token(&credentials, link.token.expose())
            .await
            .map_err(plaid_error)?;

        let saved = async {
            let accounts = self
                .api
                .get_accounts(&credentials, &exchange.access_token)
                .await
                .map_err(plaid_error)?;

            let token_key = SecretKey::plaid_access_token(connection_id);
            self.tokens.set(&token_key, &exchange.access_token).await?;
            Ok::<Vec<PlaidAccount>, AppError>(accounts)
        }
        .await;

        let accounts = match saved {
            Ok(accounts) => accounts,
            Err(error) => {
                self.forget_item(&credentials, &exchange.access_token, &exchange.item_id)
                    .await;
                return Err(error);
            }
        };

        Ok(LinkedBank {
            provider: link.provider,
            external_id: exchange.item_id,
            institution_id: link.institution_id.clone(),
            institution_name: link.institution_name.clone(),
            accounts: accounts.into_iter().map(reported_account).collect(),
        })
    }

    async fn discard(&self, connection_id: &str, bank: &LinkedBank) {
        let token_key = SecretKey::plaid_access_token(connection_id);

        if let Err(cleanup) = self.remove_item(environment(bank.provider), &token_key).await {
            eprintln!(
                "couldn't remove Plaid item {} after a failed connection: {cleanup}",
                bank.external_id
            );
        }
        if let Err(cleanup) = self.tokens.delete(&token_key).await {
            eprintln!("couldn't remove the access token for connection {connection_id}: {cleanup}");
        }
    }

    async fn fetch_changes(
        &self,
        connection: &BankConnection,
        cursor: Option<&str>,
    ) -> Result<BankChanges, BankSyncError> {
        let environment = environment(connection.provider);
        let credentials = self
            .source
            .credentials_for(environment)
            .await?
            .ok_or_else(|| AppError::new(missing_keys_message(environment)))?;

        let token_key = SecretKey::plaid_access_token(&connection.id);
        let Some(access_token) = self.tokens.get(&token_key).await? else {
            return Err(AppError::new("Kauri lost this bank's sign-in. Disconnect it and connect it again.").into());
        };

        let mut attempt = 1;
        loop {
            match fetch_changes(self.api.as_ref(), &credentials, &access_token, cursor).await {
                Ok(changes) => return Ok(changes),
                Err(error) if error.is_sync_mutation() && attempt < SYNC_ATTEMPTS => attempt += 1,
                Err(error) if error.is_login_required() => return Err(BankSyncError::SignInNeeded),
                Err(error) => return Err(plaid_error(error).into()),
            }
        }
    }

    async fn remove(&self, connection: &BankConnection) -> AppResult<bool> {
        let token_key = SecretKey::plaid_access_token(&connection.id);
        let removed = self.remove_item(environment(connection.provider), &token_key).await?;

        self.tokens.delete(&token_key).await?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::providers::plaid::api::PlaidBalances;
    use crate::providers::plaid::fake::{
        added_item, keyring, link_session, no_plaid_keys, plaid_keys, plaid_settings, FakePlaidApi,
    };
    use crate::secrets::KeyringSecretStore;
    use crate::service::SettingsService;
    use crate::settings::SettingStorage;
    use crate::store::SqliteStore;

    struct Plaid {
        provider: PlaidProvider,
        keys: SettingsService,
        api: Arc<FakePlaidApi>,
        tokens: Arc<KeyringSecretStore>,
    }

    async fn plaid() -> Plaid {
        let api = Arc::new(FakePlaidApi::default());
        let tokens = keyring();
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let storage = Arc::new(SettingStorage::new(store, tokens.clone()));
        let source = Arc::new(PlaidCredentialSource::new(storage.clone()));

        Plaid {
            provider: PlaidProvider::new(source, api.clone(), tokens.clone()),
            keys: plaid_settings(storage, api.clone()),
            api,
            tokens,
        }
    }

    async fn configured() -> Plaid {
        let plaid = plaid().await;
        plaid
            .keys
            .update_settings(&plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();
        plaid
    }

    fn link(public_token: &str) -> FinishedBankLink {
        FinishedBankLink {
            provider: BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox,
            },
            token: Secret::new(public_token),
            institution_id: Some("ins_109508".into()),
            institution_name: Some("First Platypus Bank".into()),
        }
    }

    async fn token(tokens: &KeyringSecretStore, connection_id: &str) -> Option<String> {
        tokens
            .get(&SecretKey::plaid_access_token(connection_id))
            .await
            .unwrap()
            .map(|token| token.expose().to_string())
    }

    #[tokio::test]
    async fn links_require_saved_keys() {
        let Plaid { provider, .. } = plaid().await;

        let error = provider.start_link("local").await.unwrap_err();

        assert!(error.message.contains("Add your Plaid credentials"));
    }

    #[tokio::test]
    async fn starts_links_with_stored_keys_for_the_given_user() {
        let Plaid { provider, api, .. } = configured().await;

        let started = provider.start_link("local").await.unwrap();

        assert_eq!(started.token.expose(), "link-sandbox-token");
        assert_eq!(started.url, "https://secure.plaid.test/link-sandbox-token");
        assert_eq!(
            started.provider,
            BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox
            }
        );

        let requests = api.link_requests.lock().unwrap();
        let (client_id, request) = &requests[0];
        assert_eq!(client_id, "client");
        assert_eq!(request.client_user_id, "local");
        assert_eq!(request.products, vec![PlaidProduct::Transactions]);
        assert_eq!(request.transactions_days_requested, 730);

        let verified = api.verified_country_codes.lock().unwrap();
        assert_eq!(verified[0], request.country_codes);
    }

    #[tokio::test]
    async fn linking_stores_the_access_token_under_the_connection_and_reports_the_accounts() {
        let Plaid {
            provider, api, tokens, ..
        } = configured().await;

        let linked = provider
            .complete_link("connection-1", &link("public-sandbox-1"))
            .await
            .unwrap();

        assert_eq!(
            linked.provider,
            BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox
            }
        );
        assert_eq!(linked.external_id, "item-1");
        assert_eq!(linked.institution_name.as_deref(), Some("First Platypus Bank"));
        assert_eq!(linked.accounts.len(), 4);
        assert_eq!(
            token(&tokens, "connection-1").await.as_deref(),
            Some("access-sandbox-1")
        );
        assert_eq!(*api.exchanged_public_tokens.lock().unwrap(), ["public-sandbox-1"]);
    }

    #[tokio::test]
    async fn a_link_waits_until_every_session_ends_or_one_adds_a_bank() {
        let Plaid { provider, api, .. } = configured().await;
        let started = provider.start_link("local").await.unwrap();

        api.set_link_sessions(Vec::new);
        assert!(matches!(
            provider.check_link(&started).await.unwrap(),
            BankLinkOutcome::Waiting
        ));

        api.set_link_sessions(|| vec![link_session(true, None), link_session(false, None)]);
        assert!(matches!(
            provider.check_link(&started).await.unwrap(),
            BankLinkOutcome::Waiting
        ));

        api.set_link_sessions(|| vec![link_session(true, None), link_session(true, None)]);
        assert!(matches!(
            provider.check_link(&started).await.unwrap(),
            BankLinkOutcome::Canceled
        ));

        api.set_link_sessions(|| {
            let mut failed = link_session(true, None);
            failed.error = Some("This bank isn't responding.".into());
            vec![link_session(true, None), failed]
        });
        assert!(matches!(
            provider.check_link(&started).await.unwrap(),
            BankLinkOutcome::Failed(message) if message == "This bank isn't responding."
        ));

        api.set_link_sessions(|| {
            vec![
                link_session(true, None),
                link_session(true, Some(added_item("public-1"))),
            ]
        });
        let BankLinkOutcome::Finished(finished) = provider.check_link(&started).await.unwrap() else {
            panic!("expected a finished link");
        };
        assert_eq!(finished.token.expose(), "public-1");
        assert_eq!(finished.provider, started.provider);
    }

    #[tokio::test]
    async fn a_link_keeps_the_environment_it_started_in() {
        let Plaid {
            provider, api, keys, ..
        } = configured().await;
        let started = provider.start_link("local").await.unwrap();
        api.set_link_sessions(Vec::new);

        keys.update_settings(&plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();
        provider.check_link(&started).await.unwrap();
        let linked = provider.complete_link("connection-1", &link("public-1")).await.unwrap();

        assert_eq!(*api.link_checks.lock().unwrap(), [PlaidEnvironment::Sandbox]);
        assert_eq!(linked.provider, started.provider);

        keys.update_settings(&no_plaid_keys()).await.unwrap();
        let error = provider.check_link(&started).await.unwrap_err();
        assert!(error.message.contains("were removed"));
    }

    #[tokio::test]
    async fn failed_account_fetch_removes_the_plaid_item_and_keeps_no_token() {
        let Plaid {
            provider, api, tokens, ..
        } = configured().await;
        api.accounts_fail.store(true, Ordering::SeqCst);

        assert!(provider
            .complete_link("connection-1", &link("public-sandbox-1"))
            .await
            .is_err());

        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
        assert!(token(&tokens, "connection-1").await.is_none());
    }

    #[tokio::test]
    async fn discarding_removes_the_plaid_item_and_the_token() {
        let Plaid {
            provider, api, tokens, ..
        } = configured().await;
        let linked = provider
            .complete_link("connection-1", &link("public-sandbox-1"))
            .await
            .unwrap();

        provider.discard("connection-1", &linked).await;

        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
        assert!(token(&tokens, "connection-1").await.is_none());
    }

    fn plaid_account(account_type: &str, subtype: Option<&str>) -> PlaidAccount {
        PlaidAccount {
            account_id: "account".into(),
            name: "Account".into(),
            official_name: None,
            mask: None,
            account_type: account_type.into(),
            subtype: subtype.map(String::from),
            balances: PlaidBalances {
                iso_currency_code: None,
                unofficial_currency_code: None,
            },
        }
    }

    #[test]
    fn plaid_account_types_map_to_bank_account_kinds() {
        let kinds: Vec<_> = [
            ("depository", Some("checking")),
            ("depository", Some("savings")),
            ("depository", Some("cd")),
            ("credit", Some("credit card")),
            ("loan", Some("mortgage")),
            ("investment", None),
            ("brokerage", None),
            ("other", None),
        ]
        .into_iter()
        .map(|(account_type, subtype)| account_kind(&plaid_account(account_type, subtype)))
        .collect();

        assert_eq!(
            kinds,
            [
                BankAccountKind::Checking,
                BankAccountKind::Savings,
                BankAccountKind::Other,
                BankAccountKind::CreditCard,
                BankAccountKind::Loan,
                BankAccountKind::Investment,
                BankAccountKind::Investment,
                BankAccountKind::Other,
            ]
        );
    }
}
