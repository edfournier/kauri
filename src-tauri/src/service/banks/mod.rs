mod plaid;

use std::sync::Arc;

use uuid::Uuid;

use self::plaid::PlaidBanks;
use super::plaid::PlaidCredentialSource;
use crate::error::{AppError, AppResult};
use crate::models::{
    Account, BankAccountChoice, BankAccountKind, BankAccountTarget, BankConnection,
    BankDisconnection, BankProvider, PlaidLinkSuccess, PlaidLinkToken,
};
use crate::plaid::PlaidApi;
use crate::secrets::SecretStore;
use crate::store::{AccountStore, BankConnectionStore, NewLinkedAccount};

pub struct BankService {
    plaid: PlaidBanks,
    connections: Arc<dyn BankConnectionStore>,
    accounts: Arc<dyn AccountStore>,
}

fn bank_account_name(name: &str) -> String {
    match name.trim() {
        "" => "Bank account".to_string(),
        name => name.to_string(),
    }
}

fn can_become_account(kind: BankAccountKind) -> bool {
    !matches!(kind, BankAccountKind::Loan | BankAccountKind::Investment)
}

impl BankService {
    pub fn new(
        source: Arc<PlaidCredentialSource>,
        api: Arc<dyn PlaidApi>,
        connections: Arc<dyn BankConnectionStore>,
        accounts: Arc<dyn AccountStore>,
        tokens: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            plaid: PlaidBanks::new(source, api, tokens),
            connections,
            accounts,
        }
    }

    pub async fn list_connections(&self) -> AppResult<Vec<BankConnection>> {
        self.connections.list_bank_connections().await
    }

    pub async fn create_plaid_link_token(&self, client_user_id: &str) -> AppResult<PlaidLinkToken> {
        self.plaid.create_link_token(client_user_id).await
    }

    pub async fn connect_plaid_bank(&self, link: &PlaidLinkSuccess) -> AppResult<BankConnection> {
        let id = Uuid::new_v4().to_string();
        let new_bank = self.plaid.link_bank(&id, link).await?;

        if let Err(error) = self
            .connections
            .insert_bank_connection(&new_bank.connection)
            .await
        {
            self.plaid.forget(new_bank).await;
            return Err(error);
        }
        Ok(new_bank.connection)
    }

    pub async fn add_accounts(
        &self,
        connection_id: &str,
        choices: &[BankAccountChoice],
    ) -> AppResult<Vec<Account>> {
        let Some(connection) = self.connections.find_bank_connection(connection_id).await? else {
            return Err(AppError::new("That bank is no longer connected."));
        };

        let mut links: Vec<NewLinkedAccount> = Vec::new();
        for choice in choices {
            let Some(bank_account) = connection
                .accounts
                .iter()
                .find(|account| account.id == choice.bank_account_id)
            else {
                return Err(AppError::new("That account is no longer at this bank."));
            };
            if !can_become_account(bank_account.kind) {
                return Err(AppError::new(
                    "Kauri doesn't track loan or investment accounts.",
                ));
            }
            let already_added = bank_account.account_id.is_some()
                || links
                    .iter()
                    .any(|link| link.bank_account_id == bank_account.id);
            if already_added {
                return Err(AppError::new(format!(
                    "{} is already added.",
                    bank_account.name
                )));
            }

            let account = match &choice.target {
                BankAccountTarget::New(details) => Account {
                    id: Uuid::new_v4().to_string(),
                    name: bank_account_name(&bank_account.name),
                    account_type: details.account_type,
                    link: None,
                },
            };

            links.push(NewLinkedAccount {
                bank_account_id: bank_account.id.clone(),
                account,
            });
        }

        self.connections.link_new_accounts(&links).await?;

        let mut added = Vec::with_capacity(links.len());
        for link in &links {
            if let Some(account) = self.accounts.find_account(&link.account.id).await? {
                added.push(account);
            }
        }
        Ok(added)
    }

    pub async fn disconnect_bank(&self, id: &str) -> AppResult<BankDisconnection> {
        let Some(connection) = self.connections.find_bank_connection(id).await? else {
            return Err(AppError::new("That bank is no longer connected."));
        };

        let removed_from_provider = match connection.provider {
            BankProvider::Plaid { environment } => {
                self.plaid.disconnect(&connection.id, environment).await?
            }
        };

        self.connections
            .delete_bank_connection(&connection.id)
            .await?;

        Ok(BankDisconnection {
            removed_from_provider,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::{
        AccountType, BankAccount, BankConnectionStatus, NewAccountFromBank, PlaidCredentialsInput,
        PlaidEnvironment,
    };
    use crate::plaid::PlaidProduct;
    use crate::secrets::KeyringSecretStore;
    use crate::secrets::SecretKey;
    use crate::service::plaid::fake::{keyring, managed_source, FakePlaidApi};
    use crate::service::PlaidService;
    use crate::store::{AccountStore, SqliteStore};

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
            service: BankService::new(
                source.clone(),
                api.clone(),
                store.clone(),
                store.clone(),
                secrets.clone(),
            ),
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

        BankService::new(
            source,
            Arc::new(FakePlaidApi::default()),
            store.clone(),
            store,
            keyring(),
        )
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

        let byok_error = service.create_plaid_link_token("local").await.unwrap_err();
        let managed_error = unconfigured_server
            .create_plaid_link_token("user-1")
            .await
            .unwrap_err();

        assert!(byok_error.message.contains("Add your Plaid keys"));
        assert!(managed_error.message.contains("aren't available"));
    }

    #[tokio::test]
    async fn creates_link_tokens_with_stored_keys_for_the_given_user() {
        let Banks { service, api, .. } = configured().await;

        let token = service.create_plaid_link_token("local").await.unwrap();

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

        let token = service.create_plaid_link_token("user-1").await.unwrap();

        assert_eq!(token.link_token, "link-production-token");
    }

    #[tokio::test]
    async fn connecting_a_bank_saves_it_with_its_accounts() {
        let Banks { service, store, .. } = configured().await;

        let connection = service
            .connect_plaid_bank(&link(" public-sandbox-1 "))
            .await
            .unwrap();

        assert_eq!(connection.external_id, "item-1");
        assert_eq!(
            connection.provider,
            BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox
            }
        );
        assert_eq!(connection.status, BankConnectionStatus::Connected);
        assert_eq!(connection.institution_id.as_deref(), Some("ins_109508"));
        assert_eq!(
            connection.institution_name.as_deref(),
            Some("First Platypus Bank")
        );

        let kinds: Vec<_> = connection
            .accounts
            .iter()
            .map(|account| (account.external_id.as_str(), account.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("checking", BankAccountKind::Checking),
                ("card", BankAccountKind::CreditCard),
                ("crypto", BankAccountKind::Other),
                ("mortgage", BankAccountKind::Loan)
            ]
        );
        assert!(connection.accounts.iter().all(|account| {
            account.connection_id == connection.id && account.account_id.is_none()
        }));
        assert!(store.list_accounts().await.unwrap().is_empty());

        let stored = store.find_bank_connection(&connection.id).await.unwrap();
        assert_eq!(stored, Some(connection));
    }

    fn new_account(bank_account: &BankAccount) -> BankAccountChoice {
        BankAccountChoice {
            bank_account_id: bank_account.id.clone(),
            target: BankAccountTarget::New(NewAccountFromBank {
                account_type: AccountType::Checking,
            }),
        }
    }

    async fn connected() -> (Banks, BankConnection) {
        let banks = configured().await;
        let connection = banks
            .service
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        (banks, connection)
    }

    #[tokio::test]
    async fn chosen_accounts_become_linked_kauri_accounts_and_the_rest_are_skipped() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let checking = &connection.accounts[0];

        let added = service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();

        assert_eq!(added.len(), 1);
        assert_eq!(added[0].name, "Account checking");
        assert_eq!(added[0].account_type, AccountType::Checking);
        let link = added[0].link.as_ref().unwrap();
        assert_eq!(link.connection_id, connection.id);
        assert_eq!(store.list_accounts().await.unwrap(), added);

        let stored = store
            .find_bank_connection(&connection.id)
            .await
            .unwrap()
            .unwrap();
        let linked: Vec<_> = stored
            .accounts
            .iter()
            .map(|account| account.account_id.as_deref())
            .collect();
        assert_eq!(linked, [Some(added[0].id.as_str()), None, None, None]);
    }

    #[tokio::test]
    async fn loans_and_investments_cant_become_accounts() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let mortgage = &connection.accounts[3];

        let error = service
            .add_accounts(&connection.id, &[new_account(mortgage)])
            .await
            .unwrap_err();

        assert!(error.message.contains("loan or investment"));
        assert!(store.list_accounts().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_account_can_only_be_added_once() {
        let (Banks { service, .. }, connection) = connected().await;
        let checking = &connection.accounts[0];

        let twice_in_one_go = service
            .add_accounts(
                &connection.id,
                &[new_account(checking), new_account(checking)],
            )
            .await
            .unwrap_err();
        service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();
        let again = service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap_err();

        assert!(twice_in_one_go.message.contains("already added"));
        assert!(again.message.contains("already added"));
    }

    #[tokio::test]
    async fn linked_accounts_take_the_bank_name_even_when_another_account_has_it() {
        let (Banks { service, store, .. }, connection) = connected().await;
        store
            .insert_account(&Account {
                id: "mine".into(),
                name: "Account checking".into(),
                account_type: AccountType::Cash,
                link: None,
            })
            .await
            .unwrap();

        let added = service
            .add_accounts(&connection.id, &[new_account(&connection.accounts[0])])
            .await
            .unwrap();

        assert_eq!(added[0].name, "Account checking");
        assert_eq!(store.list_accounts().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn adding_needs_a_connected_bank_and_one_of_its_accounts() {
        let (Banks { service, .. }, connection) = connected().await;
        let mut elsewhere = connection.accounts[0].clone();
        elsewhere.id = "elsewhere".into();

        let unknown_bank = service
            .add_accounts("missing", &[new_account(&connection.accounts[0])])
            .await
            .unwrap_err();
        let unknown_account = service
            .add_accounts(&connection.id, &[new_account(&elsewhere)])
            .await
            .unwrap_err();

        assert!(unknown_bank.message.contains("no longer connected"));
        assert!(unknown_account.message.contains("no longer at this bank"));
    }

    #[tokio::test]
    async fn disconnecting_keeps_the_accounts_as_unlinked_accounts() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let choices: Vec<_> = connection.accounts[..3].iter().map(new_account).collect();
        service
            .add_accounts(&connection.id, &choices)
            .await
            .unwrap();

        service.disconnect_bank(&connection.id).await.unwrap();

        let accounts = store.list_accounts().await.unwrap();
        assert_eq!(accounts.len(), 3);
        assert!(accounts.iter().all(|account| account.link.is_none()));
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
            .connect_plaid_bank(&link("public-sandbox-1"))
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
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap_err();
        let blank_token = configured
            .service
            .connect_plaid_bank(&link("  "))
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
            .connect_plaid_bank(&link("public-sandbox-1"))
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
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        let duplicate = service.connect_plaid_bank(&link("public-sandbox-2")).await;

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
            .connect_plaid_bank(&link("public-sandbox-1"))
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
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_provider);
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
            .connect_plaid_bank(&link("public-sandbox-1"))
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
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        api.remove_finds_no_item.store(true, Ordering::SeqCst);

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_provider);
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
            .connect_plaid_bank(&link("public-sandbox-1"))
            .await
            .unwrap();
        keys.clear_credentials().await.unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(!result.removed_from_provider);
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
            .connect_plaid_bank(&link("public-sandbox-1"))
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

        assert!(!result.removed_from_provider);
        assert!(api.removed_access_tokens.lock().unwrap().is_empty());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }
}
