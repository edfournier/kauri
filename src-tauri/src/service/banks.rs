use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use uuid::Uuid;

use super::plaid::{country_codes, plaid_error, PlaidCredentialSource};
use crate::error::{AppError, AppResult};
use crate::models::{
    BankAccount, BankAccountType, BankConnection, BankConnectionStatus, BankDisconnection,
    PlaidLinkSuccess, PlaidLinkToken,
};
use crate::plaid::{
    LinkTokenRequest, PlaidAccount, PlaidApi, PlaidCredentials, PlaidProduct, PublicTokenExchange,
};
use crate::secrets::{SecretKey, SecretStore};
use crate::store::BankConnectionStore;

const LINK_CLIENT_NAME: &str = "Kauri";
const LINK_LANGUAGE: &str = "en";
const LINK_PRODUCTS: [PlaidProduct; 1] = [PlaidProduct::Transactions];
const TRANSACTION_HISTORY_DAYS: u16 = 730;

pub struct BankService {
    source: Arc<PlaidCredentialSource>,
    api: Arc<dyn PlaidApi>,
    connections: Arc<dyn BankConnectionStore>,
    tokens: Arc<dyn SecretStore>,
}

fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(String::from)
}

fn account_type(plaid_type: &str) -> BankAccountType {
    match plaid_type {
        "depository" => BankAccountType::Depository,
        "credit" => BankAccountType::Credit,
        "loan" => BankAccountType::Loan,
        "investment" | "brokerage" => BankAccountType::Investment,
        _ => BankAccountType::Other,
    }
}

fn bank_account(connection_id: &str, account: PlaidAccount) -> BankAccount {
    BankAccount {
        id: Uuid::new_v4().to_string(),
        connection_id: connection_id.to_string(),
        plaid_account_id: account.account_id,
        name: account.name,
        official_name: account.official_name,
        mask: account.mask,
        account_type: account_type(&account.account_type),
        subtype: account.subtype,
        current_balance_cents: account.balances.current_cents,
        available_balance_cents: account.balances.available_cents,
        limit_cents: account.balances.limit_cents,
        iso_currency_code: account.balances.iso_currency_code,
    }
}

impl BankService {
    pub fn new(
        source: Arc<PlaidCredentialSource>,
        api: Arc<dyn PlaidApi>,
        connections: Arc<dyn BankConnectionStore>,
        tokens: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            source,
            api,
            connections,
            tokens,
        }
    }

    pub async fn list_connections(&self) -> AppResult<Vec<BankConnection>> {
        self.connections.list_bank_connections().await
    }

    pub async fn create_link_token(&self, client_user_id: &str) -> AppResult<PlaidLinkToken> {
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

        Ok(PlaidLinkToken {
            link_token: token.link_token,
            expiration: token.expiration,
        })
    }

    pub async fn connect_bank(&self, link: &PlaidLinkSuccess) -> AppResult<BankConnection> {
        let credentials = self.source.required_credentials().await?;

        let public_token = link.public_token.trim();
        if public_token.is_empty() {
            return Err(AppError::new(
                "Plaid didn't finish connecting the bank. Try connecting again.",
            ));
        }

        let exchange = self
            .api
            .exchange_public_token(&credentials, public_token)
            .await
            .map_err(plaid_error)?;

        match self.save_connection(&credentials, link, &exchange).await {
            Ok(connection) => Ok(connection),
            Err(error) => {
                if let Err(cleanup) = self
                    .api
                    .remove_item(&credentials, &exchange.access_token)
                    .await
                {
                    eprintln!(
                        "couldn't remove Plaid item {} after a failed connection: {cleanup}",
                        exchange.item_id
                    );
                }
                Err(error)
            }
        }
    }

    pub async fn disconnect_bank(&self, id: &str) -> AppResult<BankDisconnection> {
        let Some(connection) = self.connections.find_bank_connection(id).await? else {
            return Err(AppError::new("That bank is no longer connected."));
        };

        let token_key = SecretKey::plaid_access_token(&connection.id);
        let removed_from_plaid = self.remove_plaid_item(&connection, &token_key).await?;

        self.tokens.delete(&token_key).await?;
        self.connections
            .delete_bank_connection(&connection.id)
            .await?;

        Ok(BankDisconnection { removed_from_plaid })
    }

    async fn remove_plaid_item(
        &self,
        connection: &BankConnection,
        token_key: &SecretKey,
    ) -> AppResult<bool> {
        let credentials = self.source.credentials().await?;
        let access_token = self.tokens.get(token_key).await?;

        let (Some(credentials), Some(access_token)) = (credentials, access_token) else {
            return Ok(false);
        };
        if credentials.environment != connection.environment {
            return Ok(false);
        }

        match self.api.remove_item(&credentials, &access_token).await {
            Ok(()) => Ok(true),
            Err(error) if error.is_item_gone() => Ok(true),
            Err(error) => Err(plaid_error(error)),
        }
    }

    async fn save_connection(
        &self,
        credentials: &PlaidCredentials,
        link: &PlaidLinkSuccess,
        exchange: &PublicTokenExchange,
    ) -> AppResult<BankConnection> {
        let accounts = self
            .api
            .get_accounts(credentials, &exchange.access_token)
            .await
            .map_err(plaid_error)?;

        let id = Uuid::new_v4().to_string();
        let accounts = accounts
            .into_iter()
            .map(|account| bank_account(&id, account))
            .collect();
        let connection = BankConnection {
            id,
            plaid_item_id: exchange.item_id.clone(),
            environment: credentials.environment,
            institution_id: optional_text(link.institution_id.as_deref()),
            institution_name: optional_text(link.institution_name.as_deref()),
            status: BankConnectionStatus::Connected,
            created_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            last_synced_at: None,
            accounts,
        };

        let token_key = SecretKey::plaid_access_token(&connection.id);
        self.tokens.set(&token_key, &exchange.access_token).await?;

        if let Err(error) = self.connections.insert_bank_connection(&connection).await {
            if let Err(cleanup) = self.tokens.delete(&token_key).await {
                eprintln!(
                    "couldn't remove the access token for connection {}: {cleanup}",
                    connection.id
                );
            }
            return Err(error);
        }

        Ok(connection)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::{PlaidCredentialsInput, PlaidEnvironment};
    use crate::secrets::KeyringSecretStore;
    use crate::service::plaid::fake::{keyring, managed_source, FakePlaidApi};
    use crate::service::PlaidService;
    use crate::store::SqliteStore;

    struct Banks {
        service: BankService,
        keys: PlaidService,
        api: Arc<FakePlaidApi>,
        secrets: Arc<KeyringSecretStore>,
        store: Arc<SqliteStore>,
    }

    async fn banks() -> Banks {
        let api = Arc::new(FakePlaidApi::default());
        let secrets = keyring();
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let source = Arc::new(PlaidCredentialSource::Byok {
            secrets: secrets.clone(),
            settings: store.clone(),
        });

        Banks {
            service: BankService::new(source.clone(), api.clone(), store.clone(), secrets.clone()),
            keys: PlaidService::new(source, api.clone()),
            api,
            secrets,
            store,
        }
    }

    async fn configured() -> Banks {
        let banks = banks().await;
        banks
            .keys
            .save_credentials(&PlaidCredentialsInput {
                client_id: "client".into(),
                secret: "secret".into(),
                environment: PlaidEnvironment::Sandbox,
            })
            .await
            .unwrap();
        banks
    }

    async fn managed(vars: &[(&str, &str)], environment: Option<PlaidEnvironment>) -> BankService {
        let source = Arc::new(managed_source(vars, environment));
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());

        BankService::new(source, Arc::new(FakePlaidApi::default()), store, keyring())
    }

    fn link(public_token: &str) -> PlaidLinkSuccess {
        PlaidLinkSuccess {
            public_token: public_token.into(),
            institution_id: Some("ins_109508".into()),
            institution_name: Some("  First Platypus Bank ".into()),
        }
    }

    #[tokio::test]
    async fn link_tokens_require_saved_keys() {
        let Banks { service, .. } = banks().await;
        let unconfigured_server = managed(&[], None).await;

        let byok_error = service.create_link_token("local").await.unwrap_err();
        let managed_error = unconfigured_server
            .create_link_token("user-1")
            .await
            .unwrap_err();

        assert!(byok_error.message.contains("Add your Plaid keys"));
        assert!(managed_error.message.contains("aren't available"));
    }

    #[tokio::test]
    async fn creates_link_tokens_with_stored_keys_for_the_given_user() {
        let Banks { service, api, .. } = configured().await;

        let token = service.create_link_token("local").await.unwrap();

        assert_eq!(token.link_token, "link-sandbox-token");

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
    async fn managed_mode_creates_link_tokens_with_server_keys() {
        let service = managed(
            &[
                ("KAURI_PLAID_CLIENT_ID", "client"),
                ("KAURI_PLAID_SECRET", "secret"),
            ],
            Some(PlaidEnvironment::Production),
        )
        .await;

        let token = service.create_link_token("user-1").await.unwrap();

        assert_eq!(token.link_token, "link-production-token");
    }

    #[tokio::test]
    async fn connecting_a_bank_saves_it_with_its_accounts() {
        let Banks { service, store, .. } = configured().await;

        let connection = service
            .connect_bank(&link(" public-sandbox-1 "))
            .await
            .unwrap();

        assert_eq!(connection.plaid_item_id, "item-1");
        assert_eq!(connection.environment, PlaidEnvironment::Sandbox);
        assert_eq!(connection.status, BankConnectionStatus::Connected);
        assert_eq!(connection.institution_id.as_deref(), Some("ins_109508"));
        assert_eq!(
            connection.institution_name.as_deref(),
            Some("First Platypus Bank")
        );

        let types: Vec<_> = connection
            .accounts
            .iter()
            .map(|account| account.account_type)
            .collect();
        assert_eq!(
            types,
            [
                BankAccountType::Depository,
                BankAccountType::Credit,
                BankAccountType::Other
            ]
        );
        assert_eq!(connection.accounts[0].current_balance_cents, Some(110_000));
        assert!(connection
            .accounts
            .iter()
            .all(|account| account.connection_id == connection.id));

        let stored = store.find_bank_connection(&connection.id).await.unwrap();
        assert_eq!(stored, Some(connection));
    }

    #[tokio::test]
    async fn access_token_goes_to_the_secret_store_under_the_connection() {
        let Banks {
            service,
            api,
            secrets,
            ..
        } = configured().await;

        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        let token = secrets
            .get(&SecretKey::plaid_access_token(&connection.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(token.expose(), "access-sandbox-1");
        assert_eq!(
            *api.exchanged_public_tokens.lock().unwrap(),
            ["public-sandbox-1"]
        );
    }

    #[tokio::test]
    async fn connecting_requires_saved_keys_and_a_public_token() {
        let unconfigured = banks().await;
        let configured = configured().await;

        let missing_keys = unconfigured
            .service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap_err();
        let blank_token = configured
            .service
            .connect_bank(&link("  "))
            .await
            .unwrap_err();

        assert!(missing_keys.message.contains("Add your Plaid keys"));
        assert!(blank_token.message.contains("Try connecting again"));
        assert!(configured
            .api
            .exchanged_public_tokens
            .lock()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn failed_account_fetch_removes_the_plaid_item_and_saves_nothing() {
        let Banks {
            service,
            api,
            store,
            ..
        } = configured().await;
        api.accounts_fail.store(true, Ordering::SeqCst);

        assert!(service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .is_err());

        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(
            *api.removed_access_tokens.lock().unwrap(),
            ["access-sandbox-1"]
        );
    }

    #[tokio::test]
    async fn failed_save_removes_the_plaid_item_and_keeps_other_tokens() {
        let Banks {
            service,
            api,
            secrets,
            store,
            ..
        } = configured().await;
        let first = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        let duplicate = service.connect_bank(&link("public-sandbox-2")).await;

        assert!(duplicate.is_err());
        assert!(secrets
            .get(&SecretKey::plaid_access_token(&first.id))
            .await
            .unwrap()
            .is_some());
        assert_eq!(store.list_bank_connections().await.unwrap(), [first]);
        assert_eq!(
            *api.removed_access_tokens.lock().unwrap(),
            ["access-sandbox-1"]
        );
    }

    #[tokio::test]
    async fn lists_connected_banks_with_their_accounts() {
        let Banks { service, .. } = configured().await;
        assert!(service.list_connections().await.unwrap().is_empty());

        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        assert_eq!(service.list_connections().await.unwrap(), [connection]);
    }

    async fn token_for(
        secrets: &KeyringSecretStore,
        connection: &BankConnection,
    ) -> Option<String> {
        secrets
            .get(&SecretKey::plaid_access_token(&connection.id))
            .await
            .unwrap()
            .map(|token| token.expose().to_string())
    }

    #[tokio::test]
    async fn disconnecting_removes_the_plaid_item_token_and_bank() {
        let Banks {
            service,
            api,
            secrets,
            store,
            ..
        } = configured().await;
        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_plaid);
        assert_eq!(
            *api.removed_access_tokens.lock().unwrap(),
            ["access-sandbox-1"]
        );
        assert!(token_for(&secrets, &connection).await.is_none());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn disconnecting_an_unknown_bank_is_an_error() {
        let Banks { service, .. } = configured().await;

        let error = service.disconnect_bank("missing").await.unwrap_err();

        assert!(error.message.contains("no longer connected"));
    }

    #[tokio::test]
    async fn unreachable_plaid_keeps_the_bank_so_it_can_be_retried() {
        let Banks {
            service,
            api,
            secrets,
            store,
            ..
        } = configured().await;
        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        api.remove_unreachable.store(true, Ordering::SeqCst);

        assert!(service.disconnect_bank(&connection.id).await.is_err());

        assert!(token_for(&secrets, &connection).await.is_some());
        assert_eq!(store.list_bank_connections().await.unwrap(), [connection]);
    }

    #[tokio::test]
    async fn bank_already_gone_at_plaid_is_removed_locally() {
        let Banks {
            service,
            api,
            store,
            ..
        } = configured().await;
        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        api.remove_finds_no_item.store(true, Ordering::SeqCst);

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_plaid);
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn without_keys_the_bank_is_removed_locally_only() {
        let Banks {
            service,
            keys,
            api,
            secrets,
            store,
        } = configured().await;
        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        keys.clear_credentials().await.unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(!result.removed_from_plaid);
        assert!(api.removed_access_tokens.lock().unwrap().is_empty());
        assert!(token_for(&secrets, &connection).await.is_none());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn bank_from_another_environment_is_removed_locally_only() {
        let Banks {
            service,
            keys,
            api,
            store,
            ..
        } = configured().await;
        let connection = service
            .connect_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        keys.save_credentials(&PlaidCredentialsInput {
            client_id: "client".into(),
            secret: "production-secret".into(),
            environment: PlaidEnvironment::Production,
        })
        .await
        .unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(!result.removed_from_plaid);
        assert!(api.removed_access_tokens.lock().unwrap().is_empty());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }
}
