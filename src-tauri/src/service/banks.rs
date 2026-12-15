use std::sync::Arc;

use futures_util::future::join_all;
use tokio::sync::Mutex;
use uuid::Uuid;

use super::dates::{days_before, now_timestamp, today};
use super::plaid::{PlaidBanks, PlaidCredentialSource};
use super::sync::{load_snapshot, plan_sync, BankSyncError, SyncCounts};
use crate::clients::plaid::PlaidApi;
use crate::error::{AppError, AppResult};
use crate::models::{
    Account, BankAccount, BankAccountChanges, BankAccountKind, BankAccountTarget, BankConnection, BankConnectionStatus,
    BankDisconnection, BankProvider, BankSyncFailure, BankSyncResult, PlaidLinkSuccess, PlaidLinkToken,
};
use crate::secrets::SecretStore;
use crate::store::{
    AccountRename, AccountStore, BankAccountLinks, BankConnectionStore, BankLinkUpdate, TransactionStore,
};

const NEW_LINK_HISTORY_DAYS: u64 = 90;
const LINK_OVERLAP_DAYS: u64 = 7;

pub struct BankService {
    plaid: PlaidBanks,
    connections: Arc<dyn BankConnectionStore>,
    accounts: Arc<dyn AccountStore>,
    transactions: Arc<dyn TransactionStore>,
    changes: Mutex<()>,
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
        transactions: Arc<dyn TransactionStore>,
        tokens: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            plaid: PlaidBanks::new(source, api, tokens),
            connections,
            accounts,
            transactions,
            changes: Mutex::new(()),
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
        let _changing = self.changes.lock().await;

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
                import_from: None,
            });
        }

        let today = today();
        let new_link_start = days_before(&today, NEW_LINK_HISTORY_DAYS)?;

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
            let (account_id, import_from) = match &choice.target {
                BankAccountTarget::New(details) => {
                    let account = Account {
                        id: Uuid::new_v4().to_string(),
                        name,
                        account_type: details.account_type,
                        link: None,
                    };
                    let id = account.id.clone();
                    update.new_accounts.push(account);
                    (id, new_link_start.clone())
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
                    let import_from = match self.transactions.newest_transaction_date(&existing.id, &today).await? {
                        Some(newest) => days_before(&newest, LINK_OVERLAP_DAYS)?,
                        None => new_link_start.clone(),
                    };
                    update.renamed_accounts.push(AccountRename {
                        id: existing.id.clone(),
                        name,
                    });
                    (existing.id, import_from)
                }
            };

            added_ids.push(account_id.clone());
            update.links.push(BankAccountLinks {
                bank_account_id: bank_account.id.clone(),
                expected_account_id: None,
                account_id: Some(account_id),
                import_from: Some(import_from),
            });
        }

        if !changes.add.is_empty() {
            update.clear_sync_cursor = Some(connection.id.clone());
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

    pub async fn sync_banks(&self) -> AppResult<BankSyncResult> {
        let _changing = self.changes.lock().await;

        let connections = self.connections.list_bank_connections().await?;
        let synced = join_all(connections.iter().map(|connection| self.sync_bank(connection))).await;

        let mut result = BankSyncResult {
            banks: connections.len() as u32,
            ..BankSyncResult::default()
        };
        for (connection, synced) in connections.iter().zip(synced) {
            match synced {
                Ok(counts) => {
                    result.added += counts.added;
                    result.updated += counts.updated;
                    result.matched += counts.matched;
                    result.removed += counts.removed;
                }
                Err(error) => result.failures.push(BankSyncFailure {
                    connection_id: connection.id.clone(),
                    institution_name: connection.institution_name.clone(),
                    message: error.message,
                }),
            }
        }
        Ok(result)
    }

    async fn sync_bank(&self, connection: &BankConnection) -> AppResult<SyncCounts> {
        let cursor = self.connections.find_sync_cursor(&connection.id).await?;

        let fetched = match connection.provider {
            BankProvider::Plaid { environment } => {
                self.plaid.sync(&connection.id, environment, cursor.as_deref()).await
            }
        };
        let changes = match fetched {
            Ok(changes) => changes,
            Err(BankSyncError::SignInNeeded) => {
                self.connections
                    .set_bank_connection_status(&connection.id, BankConnectionStatus::ReconnectRequired)
                    .await?;
                return Err(AppError::new("The bank needs you to sign in again."));
            }
            Err(BankSyncError::Failed(error)) => return Err(error),
        };

        let snapshot = load_snapshot(connection, self.transactions.as_ref()).await?;
        let planned = plan_sync(connection, &snapshot, changes, cursor, now_timestamp())?;
        self.connections.apply_bank_sync(&planned.update).await?;
        Ok(planned.counts)
    }

    pub async fn disconnect_bank(&self, id: &str) -> AppResult<BankDisconnection> {
        let _changing = self.changes.lock().await;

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
    use crate::clients::plaid::PlaidProduct;
    use crate::models::{
        AccountType, BankAccount, BankAccountChoice, BankConnectionStatus, ExistingAccountForBank, FinanceTransaction,
        NewAccountFromBank, PlaidCredentialsInput, PlaidEnvironment, TransactionSource, TransactionStatus,
    };
    use crate::secrets::KeyringSecretStore;
    use crate::secrets::SecretKey;
    use crate::service::dates::days_after;
    use crate::service::plaid::fake::{api_error, keyring, plaid_transaction, sync_page, FakePlaidApi};
    use crate::service::PlaidSettingsService;
    use crate::store::{AccountStore, SqliteStore, TransactionStore};

    struct Banks {
        service: BankService,
        keys: PlaidSettingsService,
        api: Arc<FakePlaidApi>,
        secrets: Arc<KeyringSecretStore>,
        store: Arc<SqliteStore>,
    }

    async fn banks() -> Banks {
        let api = Arc::new(FakePlaidApi::default());
        let secrets = keyring();
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let source = Arc::new(PlaidCredentialSource::new(secrets.clone(), store.clone()));

        Banks {
            service: BankService::new(
                source.clone(),
                api.clone(),
                store.clone(),
                store.clone(),
                store.clone(),
                secrets.clone(),
            ),
            keys: PlaidSettingsService::new(source, api.clone()),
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

        let error = service.create_plaid_link_token("local").await.unwrap_err();

        assert!(error.message.contains("Add your Plaid keys"));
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
        api.reuses_item.store(true, Ordering::SeqCst);

        let duplicate = service.connect_plaid_bank(&link("public-sandbox-2")).await;

        assert!(duplicate.is_err());
        assert!(secrets
            .get(&SecretKey::plaid_access_token(&first.id))
            .await
            .unwrap()
            .is_some());
        assert_eq!(store.list_bank_connections().await.unwrap(), [first]);
        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-2"]);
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

    fn recent_date() -> String {
        days_before(&today(), 2).unwrap()
    }

    async fn synced_checking() -> (Banks, BankConnection, String) {
        let (banks, connection) = connected().await;
        let added = banks
            .service
            .add_accounts(&connection.id, &[new_account(&connection.accounts[0])])
            .await
            .unwrap();
        (banks, connection, added[0].id.clone())
    }

    async fn account_transactions(store: &SqliteStore, account_id: &str) -> Vec<FinanceTransaction> {
        let year = today()[..4].parse().unwrap();
        let mut transactions = store.list_transactions_for_year(year).await.unwrap();
        transactions.extend(store.list_transactions_for_year(year - 1).await.unwrap());
        transactions.retain(|transaction| transaction.account_id == account_id);
        transactions
    }

    fn manual_transaction(id: &str, account_id: &str, date: &str) -> FinanceTransaction {
        FinanceTransaction {
            id: id.into(),
            date: date.into(),
            description: "Groceries".into(),
            merchant: None,
            amount_cents: -2_000,
            status: TransactionStatus::Posted,
            category_id: None,
            category_hint: None,
            account_id: account_id.into(),
            source: TransactionSource::Manual,
        }
    }

    #[tokio::test]
    async fn empty_accounts_import_90_days_and_others_start_a_week_before_their_newest_past_transaction() {
        let (Banks { service, store, .. }, connection) = connected().await;
        let next_month = days_after(&today(), 30).unwrap();
        manual_account(&store, "history").await;
        manual_account(&store, "future-only").await;
        for transaction in [
            manual_transaction("old", "history", "2025-06-01"),
            manual_transaction("newest", "history", "2025-07-15"),
            manual_transaction("planned", "history", &next_month),
            manual_transaction("bill", "future-only", &next_month),
        ] {
            store.insert_transaction(&transaction).await.unwrap();
        }

        service
            .add_accounts(
                &connection.id,
                &[
                    new_account(&connection.accounts[0]),
                    existing_account(&connection.accounts[1], "history"),
                    existing_account(&connection.accounts[2], "future-only"),
                ],
            )
            .await
            .unwrap();

        let saved = service.list_connections().await.unwrap().remove(0);
        let ninety_days_ago = days_before(&today(), 90).unwrap();
        let import_from: Vec<_> = saved
            .accounts
            .iter()
            .take(3)
            .map(|account| account.import_from.as_deref())
            .collect();
        assert_eq!(
            import_from,
            [
                Some(ninety_days_ago.as_str()),
                Some("2025-07-08"),
                Some(ninety_days_ago.as_str())
            ]
        );
    }

    #[tokio::test]
    async fn linking_an_account_later_starts_the_bank_sync_over() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            checking_id,
        ) = synced_checking().await;
        let date = recent_date();
        let page = || {
            Ok(sync_page(
                vec![
                    plaid_transaction("t1", "checking", &date, 450),
                    plaid_transaction("t2", "card", &date, 900),
                ],
                &[],
                "cursor-1",
                false,
            ))
        };
        api.queue_sync("access-sandbox-1", page());
        service.sync_banks().await.unwrap();

        let added = service
            .add_accounts(&connection.id, &[new_account(&connection.accounts[1])])
            .await
            .unwrap();
        api.queue_sync("access-sandbox-1", page());
        let backfill = service.sync_banks().await.unwrap();

        assert_eq!(api.sync_cursors("access-sandbox-1"), [None, None]);
        assert_eq!((backfill.added, backfill.updated), (1, 0));
        assert_eq!(account_transactions(&store, &checking_id).await.len(), 1);
        assert_eq!(account_transactions(&store, &added[0].id).await.len(), 1);
    }

    #[tokio::test]
    async fn unlinking_alone_keeps_the_cursor() {
        let (Banks { service, api, .. }, connection, _) = synced_checking().await;
        api.queue_sync("access-sandbox-1", Ok(sync_page(Vec::new(), &[], "cursor-1", false)));
        service.sync_banks().await.unwrap();

        service
            .unlink_accounts(&connection.id, &[&connection.accounts[0].id])
            .await
            .unwrap();
        service.sync_banks().await.unwrap();

        assert_eq!(api.sync_cursors("access-sandbox-1"), [None, Some("cursor-1".into())]);
    }

    #[tokio::test]
    async fn syncing_pages_through_changes_into_linked_accounts_and_keeps_the_cursor() {
        let (
            Banks {
                service, api, store, ..
            },
            _,
            account_id,
        ) = synced_checking().await;
        let date = recent_date();
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &date, 450)],
                &[],
                "cursor-1",
                true,
            )),
        );
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![
                    plaid_transaction("t2", "checking", &date, -1_000),
                    plaid_transaction("t3", "card", &date, 900),
                ],
                &[],
                "cursor-2",
                false,
            )),
        );

        let first = service.sync_banks().await.unwrap();
        let second = service.sync_banks().await.unwrap();

        assert_eq!(
            first,
            BankSyncResult {
                banks: 1,
                added: 2,
                ..BankSyncResult::default()
            }
        );
        assert_eq!(second.added, 0);
        assert_eq!(
            api.sync_cursors("access-sandbox-1"),
            [None, Some("cursor-1".into()), Some("cursor-2".into())]
        );

        let mut amounts: Vec<_> = account_transactions(&store, &account_id)
            .await
            .iter()
            .map(|transaction| transaction.amount_cents)
            .collect();
        amounts.sort();
        assert_eq!(amounts, [-450, 1_000]);

        let synced = service.list_connections().await.unwrap().remove(0);
        assert!(synced.last_synced_at.is_some());
    }

    #[tokio::test]
    async fn changes_during_paging_restart_the_sync_from_the_saved_cursor() {
        let (
            Banks {
                service, api, store, ..
            },
            _,
            account_id,
        ) = synced_checking().await;
        let date = recent_date();
        let token = "access-sandbox-1";
        api.queue_sync(
            token,
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &date, 450)],
                &[],
                "cursor-1",
                true,
            )),
        );
        api.queue_sync(token, Err(api_error("TRANSACTIONS_SYNC_MUTATION_DURING_PAGINATION")));
        api.queue_sync(
            token,
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &date, 450)],
                &[],
                "cursor-2",
                false,
            )),
        );

        let result = service.sync_banks().await.unwrap();

        assert_eq!(result.added, 1);
        assert!(result.failures.is_empty());
        assert_eq!(api.sync_cursors(token), [None, Some("cursor-1".into()), None]);
        assert_eq!(account_transactions(&store, &account_id).await.len(), 1);
    }

    #[tokio::test]
    async fn a_bank_that_needs_sign_in_is_marked_and_the_others_still_sync() {
        let (Banks { service, api, .. }, first, _) = synced_checking().await;
        let second = service.connect_plaid_bank(&link("public-sandbox-2")).await.unwrap();
        service
            .add_accounts(&second.id, &[new_account(&second.accounts[0])])
            .await
            .unwrap();
        api.queue_sync("access-sandbox-1", Err(api_error("ITEM_LOGIN_REQUIRED")));
        api.queue_sync(
            "access-sandbox-2",
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &recent_date(), 450)],
                &[],
                "cursor-1",
                false,
            )),
        );

        let result = service.sync_banks().await.unwrap();

        assert_eq!(result.banks, 2);
        assert_eq!(result.added, 1);
        assert_eq!(result.failures.len(), 1);
        assert_eq!(result.failures[0].connection_id, first.id);
        assert_eq!(
            result.failures[0].institution_name.as_deref(),
            Some("First Platypus Bank")
        );
        assert!(result.failures[0].message.contains("sign in again"));

        let statuses: Vec<_> = service
            .list_connections()
            .await
            .unwrap()
            .into_iter()
            .map(|connection| (connection.id, connection.status))
            .collect();
        assert!(statuses.contains(&(first.id.clone(), BankConnectionStatus::ReconnectRequired)));
        assert!(statuses.contains(&(second.id.clone(), BankConnectionStatus::Connected)));
    }

    #[tokio::test]
    async fn a_failed_sync_keeps_the_cursor_and_reports_the_bank() {
        let (Banks { service, api, .. }, _, _) = synced_checking().await;
        api.queue_sync(
            "access-sandbox-1",
            Err(crate::clients::plaid::PlaidError::Transport("timed out".into())),
        );

        let failed = service.sync_banks().await.unwrap();
        service.sync_banks().await.unwrap();

        assert!(failed.failures[0].message.contains("Couldn't reach Plaid"));
        assert_eq!(api.sync_cursors("access-sandbox-1"), [None, None]);
    }

    #[tokio::test]
    async fn syncing_needs_keys_for_the_bank_environment() {
        let (Banks { service, keys, api, .. }, _, _) = synced_checking().await;
        keys.clear_credentials().await.unwrap();

        let result = service.sync_banks().await.unwrap();

        assert!(result.failures[0].message.contains("Plaid Sandbox keys"));
        assert!(api.sync_cursors("access-sandbox-1").is_empty());
    }

    #[tokio::test]
    async fn syncing_without_banks_does_nothing() {
        let banks = configured().await;

        let result = banks.service.sync_banks().await.unwrap();

        assert_eq!(result, BankSyncResult::default());
    }
}
