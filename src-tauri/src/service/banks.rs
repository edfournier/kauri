use std::sync::Arc;

use futures_util::future::join_all;
use uuid::Uuid;

use super::bank_sign_ins::{BankSignIn, BankSignInPurpose, BankSignIns};
use super::dates::{days_before, now_timestamp, today};
use super::optional_text;
use super::sync::{load_snapshot, plan_sync, SyncCounts};
use crate::error::{AppError, AppResult};
use crate::models::{
    Account, BankAccount, BankAccountChanges, BankAccountKind, BankAccountTarget, BankConnection, BankConnectionStatus,
    BankDisconnection, BankProviderKind, BankSignInStatus, BankSyncFailure, BankSyncResult,
};
use crate::providers::{
    BankChanges, BankProviderAdapter, BankRepairOutcome, BankSignInOutcome, BankSyncError, FinishedBankSignIn,
    LinkedBank, ReportedBankAccount, StartedBankSignIn,
};
use crate::store::{
    AccountRename, AccountStore, BankAccountLinks, BankConnectionStore, BankLinkUpdate, TransactionStore,
};

const NEW_LINK_HISTORY_DAYS: u64 = 90;
const LINK_OVERLAP_DAYS: u64 = 7;
const SYNC_ATTEMPTS: usize = 2;

pub struct BankService {
    providers: Vec<Arc<dyn BankProviderAdapter>>,
    connections: Arc<dyn BankConnectionStore>,
    accounts: Arc<dyn AccountStore>,
    transactions: Arc<dyn TransactionStore>,
    sign_ins: BankSignIns,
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

fn new_bank_account(connection_id: &str, account: &ReportedBankAccount) -> BankAccount {
    BankAccount {
        id: Uuid::new_v4().to_string(),
        connection_id: connection_id.to_string(),
        account_id: None,
        external_id: account.external_id.clone(),
        name: account.name.clone(),
        official_name: account.official_name.clone(),
        mask: account.mask.clone(),
        kind: account.kind,
        iso_currency_code: account.iso_currency_code.clone(),
        import_from: None,
    }
}

fn new_connection(id: &str, linked: &LinkedBank) -> BankConnection {
    BankConnection {
        id: id.to_string(),
        provider: linked.provider,
        external_id: linked.external_id.clone(),
        institution_id: optional_text(linked.institution_id.as_deref()),
        institution_name: optional_text(linked.institution_name.as_deref()),
        status: BankConnectionStatus::Connected,
        created_at: now_timestamp(),
        last_synced_at: None,
        accounts: Vec::new(),
    }
}

fn can_become_account(kind: BankAccountKind) -> bool {
    !matches!(kind, BankAccountKind::Loan | BankAccountKind::Investment)
}

impl BankService {
    pub fn new(
        providers: Vec<Arc<dyn BankProviderAdapter>>,
        connections: Arc<dyn BankConnectionStore>,
        accounts: Arc<dyn AccountStore>,
        transactions: Arc<dyn TransactionStore>,
    ) -> Self {
        Self {
            providers,
            connections,
            accounts,
            transactions,
            sign_ins: BankSignIns::default(),
        }
    }

    pub async fn list_connections(&self) -> AppResult<Vec<BankConnection>> {
        self.connections.list_bank_connections().await
    }

    fn provider(&self, kind: BankProviderKind) -> AppResult<&dyn BankProviderAdapter> {
        self.providers
            .iter()
            .find(|provider| provider.kind() == kind)
            .map(Arc::as_ref)
            .ok_or_else(|| AppError::internal(format!("no {} provider is set up", kind.as_str())))
    }

    pub async fn start_sign_in(&self, kind: BankProviderKind, client_user_id: &str) -> AppResult<String> {
        let sign_in = self.provider(kind)?.start_sign_in(client_user_id).await?;
        self.keep_sign_in(sign_in, BankSignInPurpose::NewBank)
    }

    pub async fn start_repair(&self, connection_id: &str, client_user_id: &str) -> AppResult<String> {
        let connection = self.connected_bank(connection_id).await?;

        let sign_in = self
            .provider(connection.provider.kind())?
            .start_repair(&connection, client_user_id)
            .await?;
        self.keep_sign_in(
            sign_in,
            BankSignInPurpose::Repair {
                connection_id: connection.id,
            },
        )
    }

    async fn connected_bank(&self, id: &str) -> AppResult<BankConnection> {
        self.connections
            .find_bank_connection(id)
            .await?
            .ok_or_else(|| AppError::new("That bank is no longer connected."))
    }

    fn keep_sign_in(&self, sign_in: StartedBankSignIn, purpose: BankSignInPurpose) -> AppResult<String> {
        if !sign_in.url.starts_with("https://") {
            return Err(AppError::internal("the bank provider's sign-in page isn't secure"));
        }
        Ok(self.sign_ins.insert(sign_in, purpose))
    }

    pub fn sign_in_url(&self, id: &str) -> AppResult<String> {
        self.sign_ins
            .find(id)
            .filter(|sign_in| sign_in.ended.get().is_none() && !sign_in.started.has_expired())
            .map(|sign_in| sign_in.started.url.clone())
            .ok_or_else(|| AppError::new("That sign-in is over. Start it again."))
    }

    pub async fn check_sign_in(&self, id: &str) -> AppResult<BankSignInStatus> {
        let Some(sign_in) = self.sign_ins.find(id) else {
            return Ok(BankSignInStatus::Expired);
        };

        let _checking = sign_in.checking.lock().await;
        if let Some(status) = sign_in.ended.get() {
            return Ok(status.clone());
        }

        let status = match self.sign_in_status(&sign_in).await {
            Ok(BankSignInStatus::Waiting) | Err(_) if sign_in.started.has_expired() => BankSignInStatus::Expired,
            status => status?,
        };

        if status == BankSignInStatus::Waiting {
            return Ok(status);
        }
        Ok(sign_in.ended.get_or_init(|| status).clone())
    }

    pub async fn cancel_sign_in(&self, id: &str) -> BankSignInStatus {
        let Some(sign_in) = self.sign_ins.find(id) else {
            return BankSignInStatus::Canceled;
        };

        let _checking = sign_in.checking.lock().await;
        if let Some(status) = sign_in.ended.get() {
            return status.clone();
        }

        let status = match self.sign_in_status(&sign_in).await {
            Ok(BankSignInStatus::Waiting) | Err(_) => BankSignInStatus::Canceled,
            Ok(status) => status,
        };
        sign_in.ended.get_or_init(|| status).clone()
    }

    async fn sign_in_status(&self, sign_in: &BankSignIn) -> AppResult<BankSignInStatus> {
        match &sign_in.purpose {
            BankSignInPurpose::NewBank => self.new_bank_status(&sign_in.started).await,
            BankSignInPurpose::Repair { connection_id } => self.repair_status(&sign_in.started, connection_id).await,
        }
    }

    async fn repair_status(&self, sign_in: &StartedBankSignIn, connection_id: &str) -> AppResult<BankSignInStatus> {
        let disconnected = || BankSignInStatus::Failed {
            message: "That bank is no longer connected.".to_string(),
        };

        let Some(connection) = self.connections.find_bank_connection(connection_id).await? else {
            return Ok(disconnected());
        };

        let provider = self.provider(sign_in.provider.kind())?;
        match provider.check_repair(&connection, sign_in).await? {
            BankRepairOutcome::Waiting => return Ok(BankSignInStatus::Waiting),
            BankRepairOutcome::Canceled => return Ok(BankSignInStatus::Canceled),
            BankRepairOutcome::Failed(message) => return Ok(BankSignInStatus::Failed { message }),
            BankRepairOutcome::Repaired => {}
        }

        self.connections
            .set_bank_connection_status(connection_id, BankConnectionStatus::Connected)
            .await?;

        let repaired = self.connections.find_bank_connection(connection_id).await?;
        Ok(repaired.map_or_else(disconnected, |connection| BankSignInStatus::Repaired { connection }))
    }

    async fn new_bank_status(&self, sign_in: &StartedBankSignIn) -> AppResult<BankSignInStatus> {
        let provider = self.provider(sign_in.provider.kind())?;

        Ok(match provider.check_sign_in(sign_in).await? {
            BankSignInOutcome::Waiting => BankSignInStatus::Waiting,
            BankSignInOutcome::Canceled => BankSignInStatus::Canceled,
            BankSignInOutcome::Failed(message) => BankSignInStatus::Failed { message },
            BankSignInOutcome::Finished(sign_in) => match self.connect_bank(&sign_in).await {
                Ok(connection) => BankSignInStatus::Connected { connection },
                Err(error) => BankSignInStatus::Failed { message: error.message },
            },
        })
    }

    async fn connect_bank(&self, sign_in: &FinishedBankSignIn) -> AppResult<BankConnection> {
        let provider = self.provider(sign_in.provider.kind())?;

        let id = Uuid::new_v4().to_string();
        let linked = provider.complete_sign_in(&id, sign_in).await?;
        let connection = new_connection(&id, &linked);

        if let Err(error) = self.connections.insert_bank_connection(&connection).await {
            provider.discard(&id, &linked).await;
            return Err(error);
        }

        Ok(self.load_accounts(&id).await.unwrap_or(connection))
    }

    pub async fn load_accounts(&self, connection_id: &str) -> AppResult<BankConnection> {
        let connection = self.connected_bank(connection_id).await?;
        if !connection.accounts.is_empty() {
            return Ok(connection);
        }

        let reported = self
            .provider(connection.provider.kind())?
            .fetch_accounts(&connection)
            .await?;
        let accounts = reported
            .iter()
            .map(|account| new_bank_account(&connection.id, account))
            .collect::<Vec<_>>();

        self.connections.insert_bank_accounts(&accounts).await?;
        Ok(BankConnection { accounts, ..connection })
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
        let connections = self.connections.list_bank_connections().await?;
        let synced = join_all(connections.iter().map(|connection| self.sync_bank(&connection.id))).await;

        let mut result = BankSyncResult::default();
        for (connection, synced) in connections.iter().zip(synced) {
            if !matches!(synced, Ok(None)) {
                result.banks += 1;
            }
            match synced {
                Ok(None) => {}
                Ok(Some(counts)) => {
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

    async fn sync_bank(&self, connection_id: &str) -> AppResult<Option<SyncCounts>> {
        for _ in 0..SYNC_ATTEMPTS {
            let Some(connection) = self.connections.find_bank_connection(connection_id).await? else {
                return Ok(None);
            };
            let cursor = self.connections.find_sync_cursor(connection_id).await?;

            let changes = match self.fetch_changes(&connection, cursor.as_deref()).await {
                Ok(changes) => changes,
                Err(error) => {
                    if self.connections.find_bank_connection(connection_id).await?.is_none() {
                        return Ok(None);
                    }
                    return Err(error);
                }
            };

            let mut sync = self.connections.begin_bank_sync().await?;
            let Some(connection) = sync.find_bank_connection(connection_id).await? else {
                return Ok(None);
            };
            if sync.find_sync_cursor(connection_id).await? != cursor {
                continue;
            }

            let snapshot = load_snapshot(&connection, sync.as_mut()).await?;
            let planned = plan_sync(&connection, &snapshot, changes, cursor, now_timestamp())?;
            sync.apply_bank_sync(&planned.update).await?;
            sync.commit().await?;
            return Ok(Some(planned.counts));
        }

        Err(AppError::new("This bank changed while it was syncing. Sync again."))
    }

    async fn fetch_changes(&self, connection: &BankConnection, cursor: Option<&str>) -> AppResult<BankChanges> {
        let fetched = self
            .provider(connection.provider.kind())?
            .fetch_changes(connection, cursor)
            .await;
        match fetched {
            Ok(changes) => Ok(changes),
            Err(BankSyncError::SignInNeeded) => {
                self.connections
                    .set_bank_connection_status(&connection.id, BankConnectionStatus::ReconnectRequired)
                    .await?;
                Err(AppError::new("The bank needs you to sign in again."))
            }
            Err(BankSyncError::Failed(error)) => Err(error),
        }
    }

    pub async fn disconnect_bank(&self, id: &str) -> AppResult<BankDisconnection> {
        let Some(connection) = self.connections.find_bank_connection(id).await? else {
            return Err(AppError::new("That bank is no longer connected."));
        };

        let removed_from_provider = self.provider(connection.provider.kind())?.remove(&connection).await?;

        self.connections.delete_bank_connection(&connection.id).await?;

        Ok(BankDisconnection { removed_from_provider })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::BankProvider;
    use crate::models::{
        AccountType, BankAccount, BankAccountChoice, BankConnectionStatus, ExistingAccountForBank, FinanceTransaction,
        NewAccountFromBank, PlaidEnvironment, SettingId, TransactionOwnership, TransactionSource, TransactionStatus,
    };
    use crate::models::{TransactionClassification, TransactionDetails};
    use crate::providers::plaid::fake::{
        added_item, api_error, clear, item_error, keyring, link_session, no_plaid_keys, plaid_keys, plaid_settings,
        plaid_transaction, sync_page, FakePlaidApi,
    };
    use crate::providers::plaid::{PlaidCredentialSource, PlaidError, PlaidProvider};
    use crate::secrets::{KeyringSecretStore, SecretStore};
    use crate::secrets::{Secret, SecretKey};
    use crate::service::dates::days_after;
    use crate::service::SettingsService;
    use crate::service::TransactionService;
    use crate::settings::SettingStorage;
    use crate::store::{AccountStore, SqliteStore, TransactionStore};

    struct Banks {
        service: BankService,
        keys: SettingsService,
        api: Arc<FakePlaidApi>,
        secrets: Arc<KeyringSecretStore>,
        store: Arc<SqliteStore>,
    }

    async fn banks() -> Banks {
        let api = Arc::new(FakePlaidApi::default());
        let secrets = keyring();
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let storage = Arc::new(SettingStorage::new(store.clone(), secrets.clone()));
        let source = Arc::new(PlaidCredentialSource::new(storage.clone()));

        Banks {
            service: BankService::new(
                vec![Arc::new(PlaidProvider::new(
                    source.clone(),
                    api.clone(),
                    secrets.clone(),
                ))],
                store.clone(),
                store.clone(),
                store.clone(),
            ),
            keys: plaid_settings(storage, api.clone()),
            api,
            secrets,
            store,
        }
    }

    async fn configured() -> Banks {
        let banks = banks().await;
        banks
            .keys
            .update_settings(&plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();
        banks
    }

    fn finished_sign_in(public_token: &str) -> FinishedBankSignIn {
        FinishedBankSignIn {
            provider: BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox,
            },
            token: Secret::new(public_token),
            institution_id: Some("ins_109508".into()),
            institution_name: Some("  First Platypus Bank ".into()),
        }
    }

    async fn started() -> (Banks, String) {
        let banks = configured().await;
        let id = banks
            .service
            .start_sign_in(BankProviderKind::Plaid, "local")
            .await
            .unwrap();
        (banks, id)
    }

    fn finish_sign_in(api: &FakePlaidApi) {
        api.set_link_sessions(|| vec![link_session(true, Some(added_item("public-sandbox-1")))]);
    }

    #[tokio::test]
    async fn starts_a_sign_in_with_the_chosen_provider_for_the_given_user() {
        let Banks { service, api, .. } = configured().await;

        let id = service.start_sign_in(BankProviderKind::Plaid, "local").await.unwrap();

        assert_eq!(
            service.sign_in_url(&id).unwrap(),
            "https://secure.plaid.test/link-sandbox-token"
        );
        assert!(service.sign_in_url("missing").is_err());
        assert_eq!(api.link_requests.lock().unwrap()[0].1.client_user_id, "local");
    }

    #[tokio::test]
    async fn a_sign_in_waits_for_the_user_then_connects_the_bank() {
        let (
            Banks {
                service, api, store, ..
            },
            id,
        ) = started().await;

        assert_eq!(service.check_sign_in(&id).await.unwrap(), BankSignInStatus::Waiting);

        finish_sign_in(&api);
        let BankSignInStatus::Connected { connection } = service.check_sign_in(&id).await.unwrap() else {
            panic!("expected a connected bank");
        };

        assert_eq!(connection.institution_name.as_deref(), Some("First Platypus Bank"));
        assert_eq!(
            store.list_bank_connections().await.unwrap(),
            std::slice::from_ref(&connection)
        );
        assert!(service.sign_in_url(&id).is_err());

        let connected = BankSignInStatus::Connected { connection };
        assert_eq!(service.check_sign_in(&id).await.unwrap(), connected);
        assert_eq!(service.cancel_sign_in(&id).await, connected);
        assert_eq!(api.exchanged_public_tokens.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn overlapping_checks_connect_the_bank_once() {
        let (
            Banks {
                service, api, store, ..
            },
            id,
        ) = started().await;
        finish_sign_in(&api);

        let (first, second, canceled) = tokio::join!(
            service.check_sign_in(&id),
            service.check_sign_in(&id),
            service.cancel_sign_in(&id)
        );

        let first = first.unwrap();
        assert!(matches!(first, BankSignInStatus::Connected { .. }));
        assert_eq!(second.unwrap(), first);
        assert_eq!(canceled, first);
        assert_eq!(api.exchanged_public_tokens.lock().unwrap().len(), 1);
        assert_eq!(store.list_bank_connections().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_sign_in_ends_when_the_user_leaves_or_it_expires() {
        let (Banks { service, api, .. }, left) = started().await;
        api.set_link_sessions(|| vec![link_session(true, None)]);
        assert_eq!(service.check_sign_in(&left).await.unwrap(), BankSignInStatus::Canceled);

        api.set_link_sessions(Vec::new);
        api.link_lifetime_seconds.store(-1, Ordering::SeqCst);
        let expired = service.start_sign_in(BankProviderKind::Plaid, "local").await.unwrap();
        assert!(service.sign_in_url(&expired).is_err());
        assert_eq!(
            service.check_sign_in(&expired).await.unwrap(),
            BankSignInStatus::Expired
        );

        let unreachable = service.start_sign_in(BankProviderKind::Plaid, "local").await.unwrap();
        api.link_check_fails.store(true, Ordering::SeqCst);
        assert_eq!(
            service.check_sign_in(&unreachable).await.unwrap(),
            BankSignInStatus::Expired
        );
        assert_eq!(
            service.check_sign_in("missing").await.unwrap(),
            BankSignInStatus::Expired
        );
    }

    #[tokio::test]
    async fn a_failed_check_keeps_the_sign_in_going() {
        let (Banks { service, api, .. }, id) = started().await;

        api.link_check_fails.store(true, Ordering::SeqCst);
        assert!(service.check_sign_in(&id).await.is_err());

        api.link_check_fails.store(false, Ordering::SeqCst);
        finish_sign_in(&api);
        assert!(matches!(
            service.check_sign_in(&id).await.unwrap(),
            BankSignInStatus::Connected { .. }
        ));
    }

    #[tokio::test]
    async fn a_bank_whose_accounts_do_not_load_stays_connected_and_loads_them_later() {
        let (
            Banks {
                service,
                api,
                secrets,
                store,
                ..
            },
            id,
        ) = started().await;
        finish_sign_in(&api);
        api.accounts_fail.store(true, Ordering::SeqCst);

        let BankSignInStatus::Connected { connection } = service.check_sign_in(&id).await.unwrap() else {
            panic!("expected a connected bank");
        };

        assert!(connection.accounts.is_empty());
        assert!(api.removed_access_tokens.lock().unwrap().is_empty());
        assert_eq!(
            token_for(&secrets, &connection).await.as_deref(),
            Some("access-sandbox-1")
        );

        api.accounts_fail.store(false, Ordering::SeqCst);
        let loaded = service.load_accounts(&connection.id).await.unwrap();

        assert_eq!(loaded.accounts.len(), 4);
        assert_eq!(store.list_bank_connections().await.unwrap(), [loaded]);
    }

    #[tokio::test]
    async fn canceling_drops_the_sign_in_unless_the_user_already_finished() {
        let (Banks { service, api, .. }, waiting) = started().await;
        assert_eq!(service.cancel_sign_in(&waiting).await, BankSignInStatus::Canceled);
        assert!(service.sign_in_url(&waiting).is_err());

        finish_sign_in(&api);
        assert_eq!(
            service.check_sign_in(&waiting).await.unwrap(),
            BankSignInStatus::Canceled
        );
        assert!(api.exchanged_public_tokens.lock().unwrap().is_empty());

        let offline = service.start_sign_in(BankProviderKind::Plaid, "local").await.unwrap();
        api.link_check_fails.store(true, Ordering::SeqCst);
        assert_eq!(service.cancel_sign_in(&offline).await, BankSignInStatus::Canceled);
        assert!(service.sign_in_url(&offline).is_err());

        api.link_check_fails.store(false, Ordering::SeqCst);
        let finished = service.start_sign_in(BankProviderKind::Plaid, "local").await.unwrap();
        finish_sign_in(&api);
        assert!(matches!(
            service.cancel_sign_in(&finished).await,
            BankSignInStatus::Connected { .. }
        ));
    }

    async fn expired_bank() -> (Banks, BankConnection, String) {
        let (banks, _, _) = synced_checking().await;
        banks.service.sync_banks().await.unwrap();
        banks
            .api
            .queue_sync("access-sandbox-1", Err(api_error("ITEM_LOGIN_REQUIRED")));
        banks.service.sync_banks().await.unwrap();
        *banks.api.item_error.lock().unwrap() = Some(item_error("ITEM_LOGIN_REQUIRED"));

        let expired = banks.service.list_connections().await.unwrap().remove(0);
        assert_eq!(expired.status, BankConnectionStatus::ReconnectRequired);

        let id = banks.service.start_repair(&expired.id, "local").await.unwrap();
        (banks, expired, id)
    }

    #[tokio::test]
    async fn signing_in_again_repairs_the_same_connection_and_syncs_from_its_cursor() {
        let (Banks { service, api, .. }, expired, id) = expired_bank().await;
        assert!(service.sign_in_url(&id).is_ok());
        assert_eq!(service.check_sign_in(&id).await.unwrap(), BankSignInStatus::Waiting);

        finish_sign_in(&api);
        *api.item_error.lock().unwrap() = None;
        let exchanged = api.exchanged_public_tokens.lock().unwrap().len();

        let BankSignInStatus::Repaired { connection } = service.check_sign_in(&id).await.unwrap() else {
            panic!("expected a repaired bank");
        };

        let expected = BankConnection {
            status: BankConnectionStatus::Connected,
            ..expired
        };
        assert_eq!(connection, expected);
        assert_eq!(service.list_connections().await.unwrap(), [expected]);
        assert_eq!(api.exchanged_public_tokens.lock().unwrap().len(), exchanged);

        let cursors = api.sync_cursors("access-sandbox-1");
        service.sync_banks().await.unwrap();
        let resumed = api.sync_cursors("access-sandbox-1");
        assert_eq!(resumed.last(), cursors.last());
        assert!(resumed.last().unwrap().is_some());
    }

    #[tokio::test]
    async fn an_unfinished_repair_leaves_the_bank_needing_sign_in() {
        let (Banks { service, api, .. }, expired, left) = expired_bank().await;

        api.set_link_sessions(|| vec![link_session(true, None)]);
        assert_eq!(service.check_sign_in(&left).await.unwrap(), BankSignInStatus::Canceled);

        finish_sign_in(&api);
        let still_broken = service.start_repair(&expired.id, "local").await.unwrap();
        assert!(matches!(
            service.check_sign_in(&still_broken).await.unwrap(),
            BankSignInStatus::Failed { .. }
        ));

        api.set_link_sessions(Vec::new);
        let canceled = service.start_repair(&expired.id, "local").await.unwrap();
        assert_eq!(service.cancel_sign_in(&canceled).await, BankSignInStatus::Canceled);

        assert_eq!(service.list_connections().await.unwrap(), [expired]);
    }

    #[tokio::test]
    async fn a_bank_disconnected_during_its_repair_ends_the_sign_in() {
        let (Banks { service, api, .. }, expired, id) = expired_bank().await;
        service.disconnect_bank(&expired.id).await.unwrap();
        finish_sign_in(&api);

        assert!(matches!(
            service.check_sign_in(&id).await.unwrap(),
            BankSignInStatus::Failed { message } if message.contains("no longer connected")
        ));
        assert!(service.list_connections().await.unwrap().is_empty());
        assert!(service.start_repair(&expired.id, "local").await.is_err());
    }

    #[tokio::test]
    async fn connecting_a_bank_saves_it_with_its_accounts() {
        let Banks { service, store, .. } = configured().await;

        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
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
            .connect_bank(&finished_sign_in("public-sandbox-1"))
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
            transfer: false,
            transfer_counterpart: None,
            ownership: TransactionOwnership::Manual,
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
    async fn failed_save_removes_the_plaid_item_and_keeps_other_tokens() {
        let Banks {
            service,
            api,
            secrets,
            store,
            ..
        } = configured().await;
        let first = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();
        api.reuses_item.store(true, Ordering::SeqCst);

        let duplicate = service.connect_bank(&finished_sign_in("public-sandbox-2")).await;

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

        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();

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
        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();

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
        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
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
            service, api, store, ..
        } = configured().await;
        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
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
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();
        keys.update_settings(&no_plaid_keys()).await.unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(!result.removed_from_provider);
        assert!(api.removed_access_tokens.lock().unwrap().is_empty());
        assert!(token_for(&secrets, &connection).await.is_none());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn bank_from_another_environment_is_removed_with_that_environments_secret() {
        let Banks { service, keys, api, .. } = configured().await;
        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();
        keys.update_settings(&plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();

        let result = service.disconnect_bank(&connection.id).await.unwrap();

        assert!(result.removed_from_provider);
        assert_eq!(*api.removed_access_tokens.lock().unwrap(), ["access-sandbox-1"]);
    }

    #[tokio::test]
    async fn bank_from_an_environment_without_its_secret_is_removed_locally_only() {
        let Banks {
            service,
            keys,
            api,
            store,
            ..
        } = configured().await;
        let connection = service
            .connect_bank(&finished_sign_in("public-sandbox-1"))
            .await
            .unwrap();
        keys.update_settings(&plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();
        keys.update_settings(&[clear(SettingId::PlaidSandboxSecret)])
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
        let mut transactions = store.all_transactions().await.unwrap();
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
            transfer: false,
            transfer_counterpart: None,
            ownership: TransactionOwnership::Manual,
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
        let second = service
            .connect_bank(&finished_sign_in("public-sandbox-2"))
            .await
            .unwrap();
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
        api.queue_sync("access-sandbox-1", Err(PlaidError::Transport("timed out".into())));

        let failed = service.sync_banks().await.unwrap();
        service.sync_banks().await.unwrap();

        assert!(failed.failures[0].message.contains("Couldn't reach Plaid"));
        assert_eq!(api.sync_cursors("access-sandbox-1"), [None, None]);
    }

    #[tokio::test]
    async fn syncing_needs_keys_for_the_bank_environment() {
        let (Banks { service, keys, api, .. }, _, _) = synced_checking().await;
        keys.update_settings(&no_plaid_keys()).await.unwrap();

        let result = service.sync_banks().await.unwrap();

        assert!(result.failures[0].message.contains("Plaid Sandbox credentials"));
        assert!(api.sync_cursors("access-sandbox-1").is_empty());
    }

    #[tokio::test]
    async fn imported_transactions_can_be_categorized_but_not_edited_or_deleted() {
        let (
            Banks {
                service, api, store, ..
            },
            _,
            account_id,
        ) = synced_checking().await;
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &recent_date(), 450)],
                &[],
                "cursor-1",
                false,
            )),
        );
        service.sync_banks().await.unwrap();
        let transactions = TransactionService::new(store.clone(), store.clone(), store.clone());
        let imported = account_transactions(&store, &account_id).await.remove(0);
        assert_eq!(imported.ownership, TransactionOwnership::Imported);

        let details = TransactionDetails {
            date: imported.date.clone(),
            description: "Renamed".into(),
            merchant: None,
            amount_cents: imported.amount_cents,
            status: imported.status,
            classification: TransactionClassification::Uncategorized,
            category_hint: None,
            account_id: account_id.clone(),
        };
        let edit = transactions.update_transaction(&imported.id, details).await;
        let delete = transactions.delete_transaction(&imported.id).await;
        let marked = transactions
            .classify_transaction(&imported.id, &TransactionClassification::Transfer)
            .await;

        assert!(edit
            .unwrap_err()
            .message
            .contains("Your bank provides this transaction"));
        assert!(delete
            .unwrap_err()
            .message
            .contains("Your bank provides this transaction"));
        assert!(marked.unwrap().transfer);
        assert!(!store.delete_transaction(&imported.id).await.unwrap());
        assert_eq!(
            store.find_transaction(&imported.id).await.unwrap().unwrap().description,
            imported.description
        );
    }

    #[tokio::test]
    async fn an_unlinked_accounts_imported_transactions_can_be_edited_and_deleted() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            account_id,
        ) = synced_checking().await;
        let date = recent_date();
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![
                    plaid_transaction("t1", "checking", &date, 450),
                    plaid_transaction("t2", "checking", &date, 900),
                ],
                &[],
                "cursor-1",
                false,
            )),
        );
        service.sync_banks().await.unwrap();
        service
            .unlink_accounts(&connection.id, &[&connection.accounts[0].id])
            .await
            .unwrap();
        let transactions = TransactionService::new(store.clone(), store.clone(), store.clone());
        let mut imported = account_transactions(&store, &account_id).await;
        imported.sort_by_key(|transaction| transaction.amount_cents);
        let (first, second) = (imported.remove(0), imported.remove(0));
        assert_eq!(first.ownership, TransactionOwnership::History);

        let details = TransactionDetails {
            date: first.date.clone(),
            description: "Renamed".into(),
            merchant: None,
            amount_cents: first.amount_cents,
            status: first.status,
            classification: TransactionClassification::Uncategorized,
            category_hint: None,
            account_id: account_id.clone(),
        };
        let edited = transactions.update_transaction(&first.id, details).await.unwrap();
        transactions.delete_transaction(&second.id).await.unwrap();

        assert_eq!(edited.description, "Renamed");
        assert_eq!(edited.ownership, TransactionOwnership::History);
        assert!(store.find_transaction(&second.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn moving_an_unlinked_transaction_into_the_account_its_bank_now_feeds_drops_its_bank_link() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            old_account_id,
        ) = synced_checking().await;
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &recent_date(), 450)],
                &[],
                "cursor-1",
                false,
            )),
        );
        service.sync_banks().await.unwrap();
        service
            .unlink_accounts(&connection.id, &[&connection.accounts[0].id])
            .await
            .unwrap();
        let added = service
            .add_accounts(&connection.id, &[new_account(&connection.accounts[0])])
            .await
            .unwrap();
        let transactions = TransactionService::new(store.clone(), store.clone(), store.clone());
        let old = account_transactions(&store, &old_account_id).await.remove(0);

        let details = TransactionDetails {
            date: old.date.clone(),
            description: old.description.clone(),
            merchant: old.merchant.clone(),
            amount_cents: old.amount_cents,
            status: old.status,
            classification: TransactionClassification::Uncategorized,
            category_hint: None,
            account_id: added[0].id.clone(),
        };
        let moved = transactions.update_transaction(&old.id, details).await.unwrap();

        assert_eq!(moved.account_id, added[0].id);
        assert_eq!(moved.ownership, TransactionOwnership::History);
        transactions.delete_transaction(&old.id).await.unwrap();
    }

    fn queue_purchase(api: &FakePlaidApi, cents: i64) {
        api.queue_sync(
            "access-sandbox-1",
            Ok(sync_page(
                vec![plaid_transaction("t1", "checking", &recent_date(), cents)],
                &[],
                "cursor-1",
                false,
            )),
        );
    }

    #[tokio::test]
    async fn a_row_deleted_while_the_bank_fetches_is_not_matched_and_the_bank_transaction_is_kept() {
        let (
            Banks {
                service, api, store, ..
            },
            _,
            account_id,
        ) = synced_checking().await;
        let mut typed = manual_transaction("typed", &account_id, &recent_date());
        typed.amount_cents = -2_000;
        store.insert_transaction(&typed).await.unwrap();
        queue_purchase(&api, 2_000);
        let deleting = store.clone();
        api.run_during_sync(Box::pin(async move {
            assert!(deleting.delete_transaction("typed").await.unwrap());
        }));

        let result = service.sync_banks().await.unwrap();

        assert_eq!((result.added, result.matched), (1, 0));
        let rows = account_transactions(&store, &account_id).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].description, "Purchase t1");
    }

    #[tokio::test]
    async fn a_cursor_that_moves_while_the_bank_fetches_restarts_the_sync() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            account_id,
        ) = synced_checking().await;
        queue_purchase(&api, 2_000);
        let moving = store.clone();
        let connection_id = connection.id.clone();
        api.run_during_sync(Box::pin(async move {
            moving.set_sync_cursor(&connection_id, "moved").await.unwrap();
        }));

        let result = service.sync_banks().await.unwrap();

        assert!(result.failures.is_empty());
        assert_eq!(api.sync_cursors("access-sandbox-1"), [None, Some("moved".into())]);
        assert!(account_transactions(&store, &account_id).await.is_empty());
        assert_eq!(
            store.find_sync_cursor(&connection.id).await.unwrap().as_deref(),
            Some("moved")
        );
    }

    #[tokio::test]
    async fn a_bank_that_keeps_changing_while_it_syncs_is_reported_and_left_as_it_was() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            account_id,
        ) = synced_checking().await;
        queue_purchase(&api, 2_000);
        for cursor in ["moved-1", "moved-2"] {
            let moving = store.clone();
            let connection_id = connection.id.clone();
            api.run_during_sync(Box::pin(async move {
                moving.set_sync_cursor(&connection_id, cursor).await.unwrap();
            }));
        }

        let result = service.sync_banks().await.unwrap();

        assert_eq!(result.banks, 1);
        assert!(result.failures[0].message.contains("changed while it was syncing"));
        assert!(account_transactions(&store, &account_id).await.is_empty());
        assert_eq!(
            store.find_sync_cursor(&connection.id).await.unwrap().as_deref(),
            Some("moved-2")
        );
    }

    #[tokio::test]
    async fn a_bank_disconnected_while_it_fetches_is_left_out() {
        let (
            Banks {
                service, api, store, ..
            },
            connection,
            account_id,
        ) = synced_checking().await;
        queue_purchase(&api, 2_000);
        let disconnecting = store.clone();
        let connection_id = connection.id.clone();
        api.run_during_sync(Box::pin(async move {
            assert!(disconnecting.delete_bank_connection(&connection_id).await.unwrap());
        }));

        let result = service.sync_banks().await.unwrap();

        assert_eq!(result, BankSyncResult::default());
        assert!(account_transactions(&store, &account_id).await.is_empty());
    }

    #[tokio::test]
    async fn syncing_without_banks_does_nothing() {
        let banks = configured().await;

        let result = banks.service.sync_banks().await.unwrap();

        assert_eq!(result, BankSyncResult::default());
    }
}
