use std::sync::Arc;

use async_trait::async_trait;

use super::sync::{fetch_changes, SYNC_ATTEMPTS};
use super::{
    country_codes, plaid_error, LinkPurpose, LinkToken, LinkTokenRequest, PlaidAccount, PlaidApi,
    PlaidCredentialSource, PlaidCredentials, PlaidProduct,
};
use crate::error::{AppError, AppResult};
use crate::models::{BankAccountKind, BankConnection, BankProvider, BankProviderKind, PlaidEnvironment};
use crate::providers::{
    BankChanges, BankProviderAdapter, BankRepairOutcome, BankSignInOutcome, BankSyncError, FinishedBankSignIn,
    LinkedBank, ReportedBankAccount, StartedBankSignIn,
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

    async fn sign_in_credentials(&self, provider: BankProvider) -> AppResult<PlaidCredentials> {
        self.source.credentials_for(environment(provider)).await?.ok_or_else(|| {
            AppError::new("The Plaid credentials this sign-in started with were removed. Add them in Settings and connect the bank again.")
        })
    }

    async fn item_access(&self, connection: &BankConnection) -> AppResult<(PlaidCredentials, Secret)> {
        let environment = environment(connection.provider);
        let credentials = self
            .source
            .credentials_for(environment)
            .await?
            .ok_or_else(|| AppError::new(missing_keys_message(environment)))?;

        let token_key = SecretKey::plaid_access_token(&connection.id);
        let access_token = self
            .tokens
            .get(&token_key)
            .await?
            .ok_or_else(|| AppError::new("Kauri lost this bank's sign-in. Disconnect it and connect it again."))?;

        Ok((credentials, access_token))
    }

    async fn create_sign_in_page(
        &self,
        credentials: &PlaidCredentials,
        client_user_id: &str,
        purpose: LinkPurpose,
    ) -> AppResult<StartedBankSignIn> {
        let request = LinkTokenRequest {
            client_name: LINK_CLIENT_NAME.to_string(),
            client_user_id: client_user_id.to_string(),
            language: LINK_LANGUAGE.to_string(),
            country_codes: country_codes(),
            purpose,
        };

        let LinkToken {
            link_token,
            expiration,
            hosted_link_url,
        } = self
            .api
            .create_link_token(credentials, &request)
            .await
            .map_err(plaid_error)?;

        Ok(StartedBankSignIn {
            provider: BankProvider::Plaid {
                environment: credentials.environment,
            },
            token: link_token,
            url: hosted_link_url,
            expires_at: expiration,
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

    async fn start_sign_in(&self, client_user_id: &str) -> AppResult<StartedBankSignIn> {
        let credentials = self.source.required_credentials().await?;

        let purpose = LinkPurpose::AddItem {
            products: LINK_PRODUCTS.to_vec(),
            transactions_days_requested: TRANSACTION_HISTORY_DAYS,
        };
        self.create_sign_in_page(&credentials, client_user_id, purpose).await
    }

    async fn check_sign_in(&self, sign_in: &StartedBankSignIn) -> AppResult<BankSignInOutcome> {
        let credentials = self.sign_in_credentials(sign_in.provider).await?;

        let sessions = self
            .api
            .get_link_sessions(&credentials, &sign_in.token)
            .await
            .map_err(plaid_error)?;

        let all_ended = !sessions.is_empty() && sessions.iter().all(|session| session.ended);
        let last_error = sessions.last().and_then(|session| session.error.clone());

        if let Some(item) = sessions.into_iter().find_map(|session| session.added_item) {
            return Ok(BankSignInOutcome::Finished(FinishedBankSignIn {
                provider: sign_in.provider,
                token: item.public_token,
                institution_id: item.institution_id,
                institution_name: item.institution_name,
            }));
        }

        Ok(match last_error {
            _ if !all_ended => BankSignInOutcome::Waiting,
            Some(message) => BankSignInOutcome::Failed(message),
            None => BankSignInOutcome::Canceled,
        })
    }

    async fn complete_sign_in(&self, connection_id: &str, sign_in: &FinishedBankSignIn) -> AppResult<LinkedBank> {
        let credentials = self.sign_in_credentials(sign_in.provider).await?;

        let exchange = self
            .api
            .exchange_public_token(&credentials, sign_in.token.expose())
            .await
            .map_err(plaid_error)?;

        let token_key = SecretKey::plaid_access_token(connection_id);
        if let Err(error) = self.tokens.set(&token_key, &exchange.access_token).await {
            self.forget_item(&credentials, &exchange.access_token, &exchange.item_id)
                .await;
            return Err(error);
        }

        Ok(LinkedBank {
            provider: sign_in.provider,
            external_id: exchange.item_id,
            institution_id: sign_in.institution_id.clone(),
            institution_name: sign_in.institution_name.clone(),
        })
    }

    async fn fetch_accounts(&self, connection: &BankConnection) -> AppResult<Vec<ReportedBankAccount>> {
        let (credentials, access_token) = self.item_access(connection).await?;

        let accounts = self
            .api
            .get_accounts(&credentials, &access_token)
            .await
            .map_err(plaid_error)?;
        Ok(accounts.into_iter().map(reported_account).collect())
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

    async fn start_repair(&self, connection: &BankConnection, client_user_id: &str) -> AppResult<StartedBankSignIn> {
        let (credentials, access_token) = self.item_access(connection).await?;

        self.create_sign_in_page(&credentials, client_user_id, LinkPurpose::RepairItem { access_token })
            .await
    }

    async fn check_repair(
        &self,
        connection: &BankConnection,
        sign_in: &StartedBankSignIn,
    ) -> AppResult<BankRepairOutcome> {
        let (credentials, access_token) = self.item_access(connection).await?;

        let sessions = self
            .api
            .get_link_sessions(&credentials, &sign_in.token)
            .await
            .map_err(plaid_error)?;

        if !sessions.iter().any(|session| session.ended) {
            return Ok(BankRepairOutcome::Waiting);
        }

        let item = self
            .api
            .get_item(&credentials, &access_token)
            .await
            .map_err(plaid_error)?;
        if item.error.is_none() {
            return Ok(BankRepairOutcome::Repaired);
        }

        if !sessions.iter().all(|session| session.ended) {
            return Ok(BankRepairOutcome::Waiting);
        }

        let exited = sessions.last().is_some_and(|session| session.exited);
        let last_error = sessions.into_iter().last().and_then(|session| session.error);

        Ok(match last_error {
            Some(message) => BankRepairOutcome::Failed(message),
            None if exited => BankRepairOutcome::Canceled,
            None => BankRepairOutcome::Failed("The bank still needs you to sign in. Try again.".to_string()),
        })
    }

    async fn fetch_changes(
        &self,
        connection: &BankConnection,
        cursor: Option<&str>,
    ) -> Result<BankChanges, BankSyncError> {
        let (credentials, access_token) = self.item_access(connection).await?;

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
    use super::*;
    use crate::models::BankConnectionStatus;
    use crate::providers::plaid::api::PlaidBalances;
    use crate::providers::plaid::fake::{
        added_item, item_error, keyring, link_session, no_plaid_keys, plaid_keys, plaid_settings, FakePlaidApi,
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

    fn finished_sign_in(public_token: &str) -> FinishedBankSignIn {
        FinishedBankSignIn {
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
    async fn sign_ins_require_saved_keys() {
        let Plaid { provider, .. } = plaid().await;

        let error = provider.start_sign_in("local").await.unwrap_err();

        assert!(error.message.contains("Add your Plaid credentials"));
    }

    #[tokio::test]
    async fn starts_sign_ins_with_stored_keys_for_the_given_user() {
        let Plaid { provider, api, .. } = configured().await;

        let started = provider.start_sign_in("local").await.unwrap();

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
        assert_eq!(
            request.purpose,
            LinkPurpose::AddItem {
                products: vec![PlaidProduct::Transactions],
                transactions_days_requested: 730
            }
        );

        let verified = api.verified_country_codes.lock().unwrap();
        assert_eq!(verified[0], request.country_codes);
    }

    #[tokio::test]
    async fn linking_stores_the_access_token_under_the_connection() {
        let Plaid {
            provider, api, tokens, ..
        } = configured().await;

        let linked = provider
            .complete_sign_in("connection-1", &finished_sign_in("public-sandbox-1"))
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
        assert_eq!(
            token(&tokens, "connection-1").await.as_deref(),
            Some("access-sandbox-1")
        );
        assert_eq!(*api.exchanged_public_tokens.lock().unwrap(), ["public-sandbox-1"]);
    }

    #[tokio::test]
    async fn a_sign_in_waits_until_every_session_ends_or_one_adds_a_bank() {
        let Plaid { provider, api, .. } = configured().await;
        let started = provider.start_sign_in("local").await.unwrap();

        api.set_link_sessions(Vec::new);
        assert!(matches!(
            provider.check_sign_in(&started).await.unwrap(),
            BankSignInOutcome::Waiting
        ));

        api.set_link_sessions(|| vec![link_session(true, None), link_session(false, None)]);
        assert!(matches!(
            provider.check_sign_in(&started).await.unwrap(),
            BankSignInOutcome::Waiting
        ));

        api.set_link_sessions(|| vec![link_session(true, None), link_session(true, None)]);
        assert!(matches!(
            provider.check_sign_in(&started).await.unwrap(),
            BankSignInOutcome::Canceled
        ));

        api.set_link_sessions(|| {
            let mut failed = link_session(true, None);
            failed.error = Some("This bank isn't responding.".into());
            vec![link_session(true, None), failed]
        });
        assert!(matches!(
            provider.check_sign_in(&started).await.unwrap(),
            BankSignInOutcome::Failed(message) if message == "This bank isn't responding."
        ));

        api.set_link_sessions(|| {
            vec![
                link_session(true, None),
                link_session(true, Some(added_item("public-1"))),
            ]
        });
        let BankSignInOutcome::Finished(finished) = provider.check_sign_in(&started).await.unwrap() else {
            panic!("expected a finished sign-in");
        };
        assert_eq!(finished.token.expose(), "public-1");
        assert_eq!(finished.provider, started.provider);
    }

    #[tokio::test]
    async fn a_sign_in_keeps_the_environment_it_started_in() {
        let Plaid {
            provider, api, keys, ..
        } = configured().await;
        let started = provider.start_sign_in("local").await.unwrap();
        api.set_link_sessions(Vec::new);

        keys.update_settings(&plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();
        provider.check_sign_in(&started).await.unwrap();
        let linked = provider
            .complete_sign_in("connection-1", &finished_sign_in("public-1"))
            .await
            .unwrap();

        assert_eq!(*api.link_checks.lock().unwrap(), [PlaidEnvironment::Sandbox]);
        assert_eq!(linked.provider, started.provider);

        keys.update_settings(&no_plaid_keys()).await.unwrap();
        let error = provider.check_sign_in(&started).await.unwrap_err();
        assert!(error.message.contains("were removed"));
    }

    fn connection(environment: PlaidEnvironment) -> BankConnection {
        BankConnection {
            id: "connection-1".into(),
            provider: BankProvider::Plaid { environment },
            external_id: "item-1".into(),
            institution_id: None,
            institution_name: None,
            status: BankConnectionStatus::ReconnectRequired,
            created_at: "2026-12-01T00:00:00Z".into(),
            last_synced_at: None,
            accounts: Vec::new(),
        }
    }

    #[tokio::test]
    async fn repairs_use_the_connections_token_and_environment() {
        let Plaid {
            provider, api, keys, ..
        } = configured().await;
        let bank = connection(PlaidEnvironment::Sandbox);
        assert!(provider.start_repair(&bank, "local").await.is_err());

        provider
            .complete_sign_in("connection-1", &finished_sign_in("public-1"))
            .await
            .unwrap();
        keys.update_settings(&plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();
        let started = provider.start_repair(&bank, "local").await.unwrap();

        assert_eq!(started.provider, bank.provider);
        assert_eq!(
            api.link_requests.lock().unwrap()[0].1.purpose,
            LinkPurpose::RepairItem {
                access_token: Secret::new("access-sandbox-1")
            }
        );
    }

    #[tokio::test]
    async fn a_repair_succeeds_only_once_the_item_has_no_error() {
        let Plaid { provider, api, .. } = configured().await;
        let bank = connection(PlaidEnvironment::Sandbox);
        provider
            .complete_sign_in("connection-1", &finished_sign_in("public-1"))
            .await
            .unwrap();
        let started = provider.start_repair(&bank, "local").await.unwrap();
        *api.item_error.lock().unwrap() = Some(item_error("ITEM_LOGIN_REQUIRED"));

        let check = || provider.check_repair(&bank, &started);

        api.set_link_sessions(|| vec![link_session(false, None)]);
        assert_eq!(check().await.unwrap(), BankRepairOutcome::Waiting);
        assert!(api.checked_items.lock().unwrap().is_empty());

        api.set_link_sessions(|| vec![link_session(true, None), link_session(false, None)]);
        assert_eq!(check().await.unwrap(), BankRepairOutcome::Waiting);

        api.set_link_sessions(|| vec![link_session(true, None)]);
        assert_eq!(check().await.unwrap(), BankRepairOutcome::Canceled);

        api.set_link_sessions(|| {
            let mut failed = link_session(true, None);
            failed.error = Some("This bank isn't responding.".into());
            vec![failed]
        });
        assert_eq!(
            check().await.unwrap(),
            BankRepairOutcome::Failed("This bank isn't responding.".into())
        );

        *api.item_error.lock().unwrap() = None;
        api.set_link_sessions(|| vec![link_session(false, None), link_session(true, None)]);
        assert_eq!(check().await.unwrap(), BankRepairOutcome::Repaired);
    }

    struct UnwritableSecrets;

    #[async_trait]
    impl SecretStore for UnwritableSecrets {
        async fn get(&self, _key: &SecretKey) -> AppResult<Option<Secret>> {
            Ok(None)
        }

        async fn set(&self, _key: &SecretKey, _secret: &Secret) -> AppResult<()> {
            Err(AppError::new("locked"))
        }

        async fn delete(&self, _key: &SecretKey) -> AppResult<bool> {
            Ok(false)
        }
    }

    #[tokio::test]
    async fn a_token_that_cannot_be_saved_removes_the_plaid_item() {
        let Plaid { mut provider, api, .. } = configured().await;
        provider.tokens = Arc::new(UnwritableSecrets);

        assert!(provider
            .complete_sign_in("connection-1", &finished_sign_in("public-sandbox-1"))
            .await
            .is_err());

        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
    }

    #[tokio::test]
    async fn discarding_removes_the_plaid_item_and_the_token() {
        let Plaid {
            provider, api, tokens, ..
        } = configured().await;
        let linked = provider
            .complete_sign_in("connection-1", &finished_sign_in("public-sandbox-1"))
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
