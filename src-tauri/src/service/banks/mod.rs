mod plaid;

use std::sync::Arc;

use uuid::Uuid;

use self::plaid::PlaidBanks;
use super::plaid::PlaidCredentialSource;
use crate::error::{AppError, AppResult};
use crate::models::{
    Account, BankAccount, BankAccountChanges, BankAccountKind, BankAccountTarget, BankConnection, BankDisconnection,
    BankProvider, PlaidLinkSuccess, PlaidLinkToken,
};
use crate::plaid::PlaidApi;
use crate::secrets::SecretStore;
use crate::store::{AccountRename, AccountStore, BankAccountLinks, BankConnectionStore, BankLinkUpdate};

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

fn bank_account<'a>(connection: &'a BankConnection, id: &str) -> AppResult<&'a BankAccount> {
    connection
        .accounts
        .iter()
        .find(|account| account.id == id)
        .ok_or_else(|| AppError::new("That account is no longer at this bank."))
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

        if let Err(error) = self.connections.insert_bank_connection(&new_bank.connection).await {
            self.plaid.forget(new_bank).await;
            return Err(error);
        }
        Ok(new_bank.connection)
    }

    pub async fn update_accounts(&self, connection_id: &str, changes: &BankAccountChanges) -> AppResult<Vec<Account>> {
        let Some(connection) = self.connections.find_bank_connection(connection_id).await? else {
            return Err(AppError::new("That bank is no longer connected."));
        };

        let mut update = BankLinkUpdate::default();

        for bank_account_id in &changes.unlink {
            let bank_account = bank_account(&connection, bank_account_id)?;
            if bank_account.account_id.is_none() {
                return Err(AppError::new(format!("{} isn't added.", bank_account.name)));
            }
            if update
                .links
                .iter()
                .any(|links| links.bank_account_id == bank_account.id)
            {
                return Err(AppError::new(format!(
                    "{} is already being removed.",
                    bank_account.name
                )));
            }
            if changes
                .add
                .iter()
                .any(|choice| choice.bank_account_id == bank_account.id)
            {
                return Err(AppError::new(format!(
                    "{} can't be removed and added in the same change.",
                    bank_account.name
                )));
            }

            update.links.push(BankAccountLinks {
                bank_account_id: bank_account.id.clone(),
                expected_account_id: bank_account.account_id.clone(),
                account_id: None,
            });
        }

        let mut added_ids: Vec<String> = Vec::new();
        for choice in &changes.add {
            let bank_account = bank_account(&connection, &choice.bank_account_id)?;
            if !can_become_account(bank_account.kind) {
                return Err(AppError::new("Kauri doesn't track loan or investment accounts."));
            }
            let already_added = bank_account.account_id.is_some()
                || update
                    .links
                    .iter()
                    .any(|links| links.bank_account_id == bank_account.id);
            if already_added {
                return Err(AppError::new(format!("{} is already added.", bank_account.name)));
            }

            let name = bank_account_name(&bank_account.name);
            let account_id = match &choice.target {
                BankAccountTarget::New(details) => {
                    let account = Account {
                        id: Uuid::new_v4().to_string(),
                        name,
                        account_type: details.account_type,
                        link: None,
                    };
                    let id = account.id.clone();
                    update.new_accounts.push(account);
                    id
                }
                BankAccountTarget::Existing(details) => {
                    let Some(existing) = self.accounts.find_account(&details.account_id).await? else {
                        return Err(AppError::new("That account no longer exists."));
                    };
                    if existing.link.is_some() || added_ids.contains(&existing.id) {
                        return Err(AppError::new(format!(
                            "{} is already linked to a bank account.",
                            existing.name
                        )));
                    }
                    let id = existing.id.clone();
                    update.renamed_accounts.push(AccountRename {
                        id: existing.id.clone(),
                        name,
                    });
                    id
                }
            };

            added_ids.push(account_id.clone());
            update.links.push(BankAccountLinks {
                bank_account_id: bank_account.id.clone(),
                expected_account_id: None,
                account_id: Some(account_id),
            });
        }

        self.connections.update_bank_links(&update).await?;

        let mut added = Vec::with_capacity(added_ids.len());
        for id in &added_ids {
            if let Some(account) = self.accounts.find_account(id).await? {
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
            BankProvider::Plaid { environment } => self.plaid.disconnect(&connection.id, environment).await?,
        };

        self.connections.delete_bank_connection(&connection.id).await?;

        Ok(BankDisconnection { removed_from_provider })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::{
        AccountType, BankAccount, BankAccountChoice, BankConnectionStatus, ExistingAccountForBank, FinanceTransaction,
        NewAccountFromBank, PlaidCredentialsInput, PlaidEnvironment, TransactionSource, TransactionStatus,
    };
    use crate::plaid::PlaidProduct;
    use crate::secrets::KeyringSecretStore;
    use crate::secrets::SecretKey;
    use crate::service::plaid::fake::{keyring, managed_source, FakePlaidApi};
    use crate::service::PlaidService;
    use crate::store::{AccountStore, SqliteStore, TransactionStore};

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
        let managed_error = unconfigured_server.create_plaid_link_token("user-1").await.unwrap_err();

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
            &[("KAURI_PLAID_CLIENT_ID", "client"), ("KAURI_PLAID_SECRET", "secret")],
            Some(PlaidEnvironment::Production),
        )
        .await;

        let token = service.create_plaid_link_token("user-1").await.unwrap();

        assert_eq!(token.link_token, "link-production-token");
    }

    #[tokio::test]
    async fn connecting_a_bank_saves_it_with_its_accounts() {
        let Banks { service, store, .. } = configured().await;

        let connection = service.connect_plaid_bank(&link(" public-sandbox-1 ")).await.unwrap();

        assert_eq!(connection.external_id, "item-1");
        assert_eq!(
            connection.provider,
            BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox
            }
        );
        assert_eq!(connection.status, BankConnectionStatus::Connected);
        assert_eq!(connection.institution_id.as_deref(), Some("ins_109508"));
        assert_eq!(connection.institution_name.as_deref(), Some("First Platypus Bank"));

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
        assert!(connection
            .accounts
            .iter()
            .all(|account| { account.connection_id == connection.id && account.account_id.is_none() }));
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

    impl BankService {
        async fn add_accounts(&self, connection_id: &str, choices: &[BankAccountChoice]) -> AppResult<Vec<Account>> {
            let changes = BankAccountChanges {
                add: choices.to_vec(),
                unlink: Vec::new(),
            };
            self.update_accounts(connection_id, &changes).await
        }

        async fn unlink_accounts(&self, connection_id: &str, bank_account_ids: &[&str]) -> AppResult<Vec<Account>> {
            let changes = BankAccountChanges {
                add: Vec::new(),
                unlink: bank_account_ids.iter().map(|id| id.to_string()).collect(),
            };
            self.update_accounts(connection_id, &changes).await
        }
    }

    fn existing_account(bank_account: &BankAccount, account_id: &str) -> BankAccountChoice {
        BankAccountChoice {
            bank_account_id: bank_account.id.clone(),
            target: BankAccountTarget::Existing(ExistingAccountForBank {
                account_id: account_id.into(),
            }),
        }
    }

    async fn manual_account(store: &SqliteStore, id: &str) {
        store
            .insert_account(&Account {
                id: id.into(),
                name: format!("Manual {id}"),
                account_type: AccountType::Cash,
                link: None,
            })
            .await
            .unwrap();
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

        let stored = store.find_bank_connection(&connection.id).await.unwrap().unwrap();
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
            .add_accounts(&connection.id, &[new_account(checking), new_account(checking)])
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
    async fn an_existing_account_takes_the_bank_name_and_keeps_its_type_and_transactions() {
        let (Banks { service, store, .. }, connection) = connected().await;
        manual_account(&store, "mine").await;
        let transaction = FinanceTransaction {
            id: "coffee".into(),
            date: "2026-11-02".into(),
            description: "Coffee".into(),
            merchant: None,
            amount_cents: -450,
            status: TransactionStatus::Posted,
            category_id: None,
            category_hint: None,
            account_id: "mine".into(),
            source: TransactionSource::Manual,
        };
        store.insert_transaction(&transaction).await.unwrap();

        let added = service
            .add_accounts(&connection.id, &[existing_account(&connection.accounts[0], "mine")])
            .await
            .unwrap();

        assert_eq!(added.len(), 1);
        assert_eq!(added[0].id, "mine");
        assert_eq!(added[0].name, "Account checking");
        assert_eq!(added[0].account_type, AccountType::Cash);
        assert_eq!(added[0].link.as_ref().unwrap().connection_id, connection.id);
        assert_eq!(store.list_accounts().await.unwrap(), added);
        let kept = store.find_transaction("coffee").await.unwrap().unwrap();
        assert_eq!(kept.account_id, "mine");
    }

    #[tokio::test]
    async fn only_unlinked_accounts_can_be_linked_and_only_once() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let [checking, card, ..] = &connection.accounts[..] else {
            panic!("expected bank accounts");
        };
        manual_account(&store, "mine").await;

        let twice_in_one_go = service
            .add_accounts(
                &connection.id,
                &[existing_account(checking, "mine"), existing_account(card, "mine")],
            )
            .await
            .unwrap_err();
        service
            .add_accounts(&connection.id, &[existing_account(checking, "mine")])
            .await
            .unwrap();
        let already_linked = service
            .add_accounts(&connection.id, &[existing_account(card, "mine")])
            .await
            .unwrap_err();
        let missing = service
            .add_accounts(&connection.id, &[existing_account(card, "missing")])
            .await
            .unwrap_err();

        assert!(twice_in_one_go.message.contains("already linked"));
        assert!(already_linked.message.contains("already linked"));
        assert!(missing.message.contains("no longer exists"));
        assert_eq!(store.list_accounts().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn new_and_existing_accounts_can_be_added_together() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let [checking, card, ..] = &connection.accounts[..] else {
            panic!("expected bank accounts");
        };
        manual_account(&store, "mine").await;

        let added = service
            .add_accounts(&connection.id, &[existing_account(checking, "mine"), new_account(card)])
            .await
            .unwrap();

        assert_eq!(added.len(), 2);
        assert_eq!(store.list_accounts().await.unwrap().len(), 2);
        assert!(added.iter().all(|account| account.link.is_some()));
    }

    #[tokio::test]
    async fn unlinking_keeps_the_account_and_its_transactions_as_unlinked() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let checking = &connection.accounts[0];
        let added = service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();

        service.unlink_accounts(&connection.id, &[&checking.id]).await.unwrap();

        let kept = store.find_account(&added[0].id).await.unwrap().unwrap();
        assert_eq!(kept.link, None);
        assert_eq!(kept.name, added[0].name);
        let stored = store.find_bank_connection(&connection.id).await.unwrap().unwrap();
        assert_eq!(stored.accounts[0].account_id, None);

        service
            .add_accounts(&connection.id, &[existing_account(checking, &kept.id)])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn an_unlinked_account_can_move_to_another_bank_account() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let [checking, card, ..] = &connection.accounts[..] else {
            panic!("expected bank accounts");
        };
        let added = service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();
        let account_id = &added[0].id;

        let moved_while_linked = service
            .update_accounts(
                &connection.id,
                &BankAccountChanges {
                    add: vec![existing_account(card, account_id)],
                    unlink: vec![checking.id.clone()],
                },
            )
            .await
            .unwrap_err();
        service.unlink_accounts(&connection.id, &[&checking.id]).await.unwrap();
        let moved = service
            .add_accounts(&connection.id, &[existing_account(card, account_id)])
            .await
            .unwrap();
        service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();

        assert!(moved_while_linked.message.contains("already linked"));
        assert_eq!(moved[0].id, *account_id);
        assert_eq!(moved[0].name, "Account card");
        let stored = store.find_bank_connection(&connection.id).await.unwrap().unwrap();
        assert_eq!(stored.accounts[1].account_id.as_deref(), Some(account_id.as_str()));
        assert!(stored.accounts[0].account_id.is_some());
    }

    #[tokio::test]
    async fn a_bank_account_is_removed_or_added_once_per_change() {
        let (Banks { service, .. }, connection) = connected().await;
        let checking = &connection.accounts[0];
        service
            .add_accounts(&connection.id, &[new_account(checking)])
            .await
            .unwrap();

        let removed_twice = service
            .unlink_accounts(&connection.id, &[&checking.id, &checking.id])
            .await
            .unwrap_err();
        let removed_and_added = service
            .update_accounts(
                &connection.id,
                &BankAccountChanges {
                    add: vec![new_account(checking)],
                    unlink: vec![checking.id.clone()],
                },
            )
            .await
            .unwrap_err();

        assert!(removed_twice.message.contains("already being removed"));
        assert!(removed_and_added
            .message
            .contains("removed and added in the same change"));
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
        service.add_accounts(&connection.id, &choices).await.unwrap();

        service.disconnect_bank(&connection.id).await.unwrap();

        let accounts = store.list_accounts().await.unwrap();
        assert_eq!(accounts.len(), 3);
        assert!(accounts.iter().all(|account| account.link.is_none()));
    }

    #[tokio::test]
    async fn access_token_goes_to_the_secret_store_under_the_connection() {
        let Banks {
            service, api, secrets, ..
        } = configured().await;

        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();

        let token = secrets
            .get(&SecretKey::plaid_access_token(&connection.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(token.expose(), "access-sandbox-1");
        assert_eq!(*api.exchanged_public_tokens.lock().unwrap(), ["public-sandbox-1"]);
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
        let blank_token = configured.service.connect_plaid_bank(&link("  ")).await.unwrap_err();

        assert!(missing_keys.message.contains("Add your Plaid keys"));
        assert!(blank_token.message.contains("Try connecting again"));
        assert!(configured.api.exchanged_public_tokens.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn failed_account_fetch_removes_the_plaid_item_and_saves_nothing() {
        let Banks {
            service, api, store, ..
        } = configured().await;
        api.accounts_fail.store(true, Ordering::SeqCst);

        assert!(service.connect_plaid_bank(&link("public-sandbox-1")).await.is_err());

        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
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
        let first = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();

        let duplicate = service.connect_plaid_bank(&link("public-sandbox-2")).await;

        assert!(duplicate.is_err());
        assert!(secrets
            .get(&SecretKey::plaid_access_token(&first.id))
            .await
            .unwrap()
            .is_some());
        assert_eq!(store.list_bank_connections().await.unwrap(), [first]);
        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
    }

    #[tokio::test]
    async fn lists_connected_banks_with_their_accounts() {
        let Banks { service, .. } = configured().await;
        assert!(service.list_connections().await.unwrap().is_empty());

        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();

        assert_eq!(service.list_connections().await.unwrap(), [connection]);
    }

    async fn token_for(secrets: &KeyringSecretStore, connection: &BankConnection) -> Option<String> {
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
        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_provider);
        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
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
        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();
        api.remove_unreachable.store(true, Ordering::SeqCst);

        assert!(service.disconnect_bank(&connection.id).await.is_err());

        assert!(token_for(&secrets, &connection).await.is_some());
        assert_eq!(store.list_bank_connections().await.unwrap(), [connection]);
    }

    #[tokio::test]
    async fn bank_already_gone_at_plaid_is_removed_locally() {
        let Banks {
            service, api, store, ..
        } = configured().await;
        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();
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
        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();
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
        let connection = service.connect_plaid_bank(&link("public-sandbox-1")).await.unwrap();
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
