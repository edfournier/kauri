use std::collections::HashMap;

use async_trait::async_trait;
use sqlx::{FromRow, SqliteConnection};

use super::bank_sync::SqliteBankSync;
use super::{parsed, SqliteStore};
use crate::store::{BankConnectionStore, BankLinkUpdate, BankSyncTransaction, BankSyncUpdate, ImportedTransaction};
use crate::{
    AppError, AppResult, BankAccount, BankAccountKind, BankConnection, BankConnectionStatus, BankProvider,
    BankProviderKind, PlaidEnvironment,
};

const LIST_CONNECTIONS_SQL: &str =
    "SELECT id, provider, external_id, plaid_environment, institution_id, institution_name, status, created_at,
            last_synced_at
     FROM bank_connections
     ORDER BY created_at, rowid";

const LIST_ACCOUNTS_SQL: &str =
    "SELECT id, connection_id, account_id, external_id, name, official_name, mask, kind, iso_currency_code,
            import_from
     FROM bank_accounts
     ORDER BY rowid";

const GET_CONNECTION_SQL: &str =
    "SELECT id, provider, external_id, plaid_environment, institution_id, institution_name, status, created_at,
            last_synced_at
     FROM bank_connections
     WHERE id = ?1";

const GET_ACCOUNTS_SQL: &str =
    "SELECT id, connection_id, account_id, external_id, name, official_name, mask, kind, iso_currency_code,
            import_from
     FROM bank_accounts
     WHERE connection_id = ?1
     ORDER BY rowid";

const INSERT_CONNECTION_SQL: &str = "INSERT INTO bank_connections
     (id, provider, external_id, plaid_environment, institution_id, institution_name, status, created_at,
      last_synced_at)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

const INSERT_ACCOUNT_SQL: &str = "INSERT INTO bank_accounts
     (id, connection_id, account_id, external_id, name, official_name, mask, kind, iso_currency_code,
      import_from)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";

const UPDATE_IMPORTED_SQL: &str = "UPDATE transactions
     SET bank_account_id = ?1, external_id = ?2, date = ?3, description = ?4, merchant = ?5,
         amount_cents = ?6, status = ?7, source = ?8
     WHERE id = ?9 AND account_id = ?10";

const UNLINK_SQL: &str =
    "UPDATE transactions SET bank_account_id = NULL, external_id = NULL, matched = 0 WHERE id = ?1";

const RELEASE_SQL: &str = "UPDATE transactions SET bank_account_id = NULL, external_id = NULL WHERE id = ?1";

const LINK_SQL: &str = "UPDATE transactions
     SET bank_account_id = ?1, external_id = ?2, matched = 1
     WHERE id = ?3 AND account_id = ?4";

const INSERT_IMPORTED_SQL: &str = "INSERT INTO transactions
     (id, account_id, bank_account_id, external_id, date, description, merchant, amount_cents, status, source)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";

const FINISH_SYNC_SQL: &str = "UPDATE bank_connections
     SET sync_cursor = ?1, last_synced_at = ?2, status = ?3
     WHERE id = ?4 AND sync_cursor IS ?5";

#[derive(FromRow)]
struct ConnectionRow {
    id: String,
    provider: String,
    external_id: String,
    plaid_environment: Option<String>,
    institution_id: Option<String>,
    institution_name: Option<String>,
    status: String,
    created_at: String,
    last_synced_at: Option<String>,
}

#[derive(FromRow)]
struct AccountRow {
    id: String,
    connection_id: String,
    account_id: Option<String>,
    external_id: String,
    name: String,
    official_name: Option<String>,
    mask: Option<String>,
    kind: String,
    iso_currency_code: Option<String>,
    import_from: Option<String>,
}

fn provider(name: &str, plaid_environment: Option<&str>) -> AppResult<BankProvider> {
    match parsed(name, BankProviderKind::parse, "provider")? {
        BankProviderKind::Plaid => {
            let environment = plaid_environment.unwrap_or_default();
            Ok(BankProvider::Plaid {
                environment: parsed(environment, PlaidEnvironment::parse, "plaid_environment")?,
            })
        }
    }
}

fn plaid_environment(provider: BankProvider) -> Option<&'static str> {
    match provider {
        BankProvider::Plaid { environment } => Some(environment.as_str()),
    }
}

fn connection(row: ConnectionRow, accounts: Vec<BankAccount>) -> AppResult<BankConnection> {
    Ok(BankConnection {
        id: row.id,
        provider: provider(&row.provider, row.plaid_environment.as_deref())?,
        external_id: row.external_id,
        institution_id: row.institution_id,
        institution_name: row.institution_name,
        status: parsed(&row.status, BankConnectionStatus::parse, "status")?,
        created_at: row.created_at,
        last_synced_at: row.last_synced_at,
        accounts,
    })
}

fn account(row: AccountRow) -> AppResult<BankAccount> {
    Ok(BankAccount {
        id: row.id,
        connection_id: row.connection_id,
        account_id: row.account_id,
        external_id: row.external_id,
        name: row.name,
        official_name: row.official_name,
        mask: row.mask,
        kind: parsed(&row.kind, BankAccountKind::parse, "kind")?,
        iso_currency_code: row.iso_currency_code,
        import_from: row.import_from,
    })
}

fn bind_imported<'q>(
    query: sqlx::query::Query<'q, sqlx::Sqlite, sqlx::sqlite::SqliteArguments>,
    imported: &'q ImportedTransaction,
) -> sqlx::query::Query<'q, sqlx::Sqlite, sqlx::sqlite::SqliteArguments> {
    query
        .bind(&imported.bank_account_id)
        .bind(&imported.external_id)
        .bind(&imported.date)
        .bind(&imported.description)
        .bind(&imported.merchant)
        .bind(imported.amount_cents)
        .bind(imported.status.as_str())
        .bind(imported.source.as_str())
}

pub(super) async fn find_connection(db: &mut SqliteConnection, id: &str) -> AppResult<Option<BankConnection>> {
    let Some(row) = sqlx::query_as::<_, ConnectionRow>(GET_CONNECTION_SQL)
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
    else {
        return Ok(None);
    };

    let accounts = sqlx::query_as::<_, AccountRow>(GET_ACCOUNTS_SQL)
        .bind(id)
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .map(account)
        .collect::<AppResult<Vec<_>>>()?;

    connection(row, accounts).map(Some)
}

async fn insert_accounts(db: &mut SqliteConnection, accounts: &[BankAccount]) -> AppResult<()> {
    for account in accounts {
        sqlx::query(INSERT_ACCOUNT_SQL)
            .bind(&account.id)
            .bind(&account.connection_id)
            .bind(&account.account_id)
            .bind(&account.external_id)
            .bind(&account.name)
            .bind(&account.official_name)
            .bind(&account.mask)
            .bind(account.kind.as_str())
            .bind(&account.iso_currency_code)
            .bind(&account.import_from)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

pub(super) async fn sync_cursor(db: &mut SqliteConnection, connection_id: &str) -> AppResult<Option<String>> {
    let cursor = sqlx::query_scalar::<_, Option<String>>("SELECT sync_cursor FROM bank_connections WHERE id = ?1")
        .bind(connection_id)
        .fetch_optional(&mut *db)
        .await?;
    Ok(cursor.flatten())
}

pub(super) async fn apply_sync(db: &mut SqliteConnection, update: &BankSyncUpdate) -> AppResult<()> {
    for id in &update.deletes {
        sqlx::query("DELETE FROM transactions WHERE id = ?1")
            .bind(id)
            .execute(&mut *db)
            .await?;
    }

    for id in &update.unlinks {
        sqlx::query(UNLINK_SQL).bind(id).execute(&mut *db).await?;
    }

    for imported in update.updates.iter().chain(&update.links) {
        sqlx::query(RELEASE_SQL).bind(&imported.id).execute(&mut *db).await?;
    }

    for imported in &update.links {
        sqlx::query(LINK_SQL)
            .bind(&imported.bank_account_id)
            .bind(&imported.external_id)
            .bind(&imported.id)
            .bind(&imported.account_id)
            .execute(&mut *db)
            .await?;
    }

    for imported in &update.updates {
        bind_imported(sqlx::query(UPDATE_IMPORTED_SQL), imported)
            .bind(&imported.id)
            .bind(&imported.account_id)
            .execute(&mut *db)
            .await?;
    }

    for imported in &update.inserts {
        let query = sqlx::query(INSERT_IMPORTED_SQL)
            .bind(&imported.id)
            .bind(&imported.account_id);
        bind_imported(query, imported).execute(&mut *db).await?;
    }

    let finished = sqlx::query(FINISH_SYNC_SQL)
        .bind(&update.cursor)
        .bind(&update.synced_at)
        .bind(update.status.as_str())
        .bind(&update.connection_id)
        .bind(&update.expected_cursor)
        .execute(&mut *db)
        .await?;
    if finished.rows_affected() == 0 {
        return Err(AppError::new("This bank changed while it was syncing. Sync again."));
    }

    Ok(())
}

#[async_trait]
impl BankConnectionStore for SqliteStore {
    async fn list_bank_connections(&self) -> AppResult<Vec<BankConnection>> {
        let connection_rows = sqlx::query_as::<_, ConnectionRow>(LIST_CONNECTIONS_SQL)
            .fetch_all(&self.pool)
            .await?;

        let account_rows = sqlx::query_as::<_, AccountRow>(LIST_ACCOUNTS_SQL)
            .fetch_all(&self.pool)
            .await?;

        let mut accounts_by_connection: HashMap<String, Vec<BankAccount>> = HashMap::new();
        for row in account_rows {
            let account = account(row)?;
            accounts_by_connection
                .entry(account.connection_id.clone())
                .or_default()
                .push(account);
        }

        connection_rows
            .into_iter()
            .map(|row| {
                let accounts = accounts_by_connection.remove(&row.id).unwrap_or_default();
                connection(row, accounts)
            })
            .collect()
    }

    async fn find_bank_connection(&self, id: &str) -> AppResult<Option<BankConnection>> {
        find_connection(&mut *self.pool.acquire().await?, id).await
    }

    async fn insert_bank_connection(&self, connection: &BankConnection) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;

        sqlx::query(INSERT_CONNECTION_SQL)
            .bind(&connection.id)
            .bind(connection.provider.kind().as_str())
            .bind(&connection.external_id)
            .bind(plaid_environment(connection.provider))
            .bind(&connection.institution_id)
            .bind(&connection.institution_name)
            .bind(connection.status.as_str())
            .bind(&connection.created_at)
            .bind(&connection.last_synced_at)
            .execute(&mut *transaction)
            .await?;

        insert_accounts(&mut transaction, &connection.accounts).await?;

        transaction.commit().await?;
        Ok(())
    }

    async fn insert_bank_accounts(&self, accounts: &[BankAccount]) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;
        insert_accounts(&mut transaction, accounts).await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn update_bank_links(&self, update: &BankLinkUpdate) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;

        for account in &update.new_accounts {
            sqlx::query("INSERT INTO accounts (id, name, account_type) VALUES (?1, ?2, ?3)")
                .bind(&account.id)
                .bind(&account.name)
                .bind(account.account_type.as_str())
                .execute(&mut *transaction)
                .await?;
        }

        for rename in &update.renamed_accounts {
            let renamed = sqlx::query("UPDATE accounts SET name = ?1 WHERE id = ?2")
                .bind(&rename.name)
                .bind(&rename.id)
                .execute(&mut *transaction)
                .await?;
            if renamed.rows_affected() == 0 {
                return Err(AppError::internal(format!("account {} is missing", rename.id)));
            }
        }

        for links in &update.links {
            let written = sqlx::query(
                "UPDATE bank_accounts SET account_id = ?1, import_from = ?2 WHERE id = ?3 AND account_id IS ?4",
            )
            .bind(&links.account_id)
            .bind(&links.import_from)
            .bind(&links.bank_account_id)
            .bind(&links.expected_account_id)
            .execute(&mut *transaction)
            .await?;
            if written.rows_affected() == 0 {
                return Err(AppError::new(
                    "These accounts changed while you were editing them. Close this and press \"Manage\" to try again.",
                ));
            }
        }

        if let Some(connection_id) = &update.clear_sync_cursor {
            sqlx::query("UPDATE bank_connections SET sync_cursor = NULL WHERE id = ?1")
                .bind(connection_id)
                .execute(&mut *transaction)
                .await?;
        }

        transaction.commit().await?;
        Ok(())
    }

    async fn find_sync_cursor(&self, connection_id: &str) -> AppResult<Option<String>> {
        sync_cursor(&mut *self.pool.acquire().await?, connection_id).await
    }

    async fn begin_bank_sync(&self) -> AppResult<Box<dyn BankSyncTransaction>> {
        Ok(Box::new(SqliteBankSync::begin(&self.pool).await?))
    }

    async fn set_bank_connection_status(&self, id: &str, status: BankConnectionStatus) -> AppResult<()> {
        sqlx::query("UPDATE bank_connections SET status = ?1 WHERE id = ?2")
            .bind(status.as_str())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_bank_connection(&self, id: &str) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM bank_connections WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRename, AccountStore, BankAccountLinks, TransactionStore};
    use crate::{Account, AccountLink, AccountType, TransactionOwnership, TransactionSource, TransactionStatus};

    fn bank_account(id: &str, connection_id: &str, kind: BankAccountKind) -> BankAccount {
        BankAccount {
            id: id.into(),
            connection_id: connection_id.into(),
            account_id: None,
            external_id: format!("plaid-{id}"),
            name: format!("Account {id}"),
            official_name: None,
            mask: Some("0000".into()),
            kind,
            iso_currency_code: Some("USD".into()),
            import_from: None,
        }
    }

    fn bank_connection(id: &str, external_id: &str, accounts: Vec<BankAccount>) -> BankConnection {
        BankConnection {
            id: id.into(),
            provider: BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox,
            },
            external_id: external_id.into(),
            institution_id: Some("ins_109508".into()),
            institution_name: Some("First Platypus Bank".into()),
            status: BankConnectionStatus::Connected,
            created_at: format!("2026-12-06T12:00:0{}Z", id.len() % 10),
            last_synced_at: None,
            accounts,
        }
    }

    fn checking_bank() -> BankConnection {
        bank_connection(
            "bank-1",
            "item-1",
            vec![bank_account("checking", "bank-1", BankAccountKind::Checking)],
        )
    }

    fn checking_account(id: &str, name: &str) -> Account {
        Account {
            id: id.into(),
            name: name.into(),
            account_type: AccountType::Checking,
            link: None,
        }
    }

    fn linked(bank_account_id: &str, account_id: &str) -> BankAccountLinks {
        BankAccountLinks {
            bank_account_id: bank_account_id.into(),
            expected_account_id: None,
            account_id: Some(account_id.into()),
            import_from: Some("2026-11-01".into()),
        }
    }

    fn unlinked(bank_account_id: &str, expected: &str) -> BankAccountLinks {
        BankAccountLinks {
            bank_account_id: bank_account_id.into(),
            expected_account_id: Some(expected.into()),
            account_id: None,
            import_from: None,
        }
    }

    fn link_new(bank_account_id: &str, account_id: &str, name: &str) -> BankLinkUpdate {
        BankLinkUpdate {
            new_accounts: vec![checking_account(account_id, name)],
            links: vec![linked(bank_account_id, account_id)],
            ..BankLinkUpdate::default()
        }
    }

    fn card_bank(id: &str, external_id: &str) -> BankConnection {
        bank_connection(
            id,
            external_id,
            vec![bank_account(&format!("{id}-card"), id, BankAccountKind::CreditCard)],
        )
    }

    fn two_account_bank() -> BankConnection {
        bank_connection(
            "bank-1",
            "item-1",
            vec![
                bank_account("checking", "bank-1", BankAccountKind::Checking),
                bank_account("card", "bank-1", BankAccountKind::CreditCard),
            ],
        )
    }

    async fn count(store: &SqliteStore, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&store.pool).await.unwrap()
    }

    const BANK_ACCOUNTS: &str = "SELECT COUNT(*) FROM bank_accounts";
    const KAURI_ACCOUNTS: &str = "SELECT COUNT(*) FROM accounts";

    #[tokio::test]
    async fn inserts_and_lists_connections_with_their_own_accounts() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let checking = bank_connection(
            "bank-1",
            "item-1",
            vec![
                bank_account("checking", "bank-1", BankAccountKind::Checking),
                bank_account("card", "bank-1", BankAccountKind::CreditCard),
            ],
        );
        let loans = bank_connection(
            "bank-22",
            "item-2",
            vec![bank_account("mortgage", "bank-22", BankAccountKind::Loan)],
        );

        store.insert_bank_connection(&checking).await.unwrap();
        store.insert_bank_connection(&loans).await.unwrap();

        assert_eq!(store.list_bank_connections().await.unwrap(), vec![checking, loans]);
        assert_eq!(count(&store, KAURI_ACCOUNTS).await, 0);
    }

    #[tokio::test]
    async fn finds_connections_by_id() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let connection = checking_bank();
        store.insert_bank_connection(&connection).await.unwrap();

        let found = store.find_bank_connection("bank-1").await.unwrap();

        assert_eq!(found, Some(connection));
        assert!(store.find_bank_connection("missing").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn linking_creates_kauri_accounts_that_show_their_bank() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();

        store
            .update_bank_links(&link_new("checking", "mine", "Checking"))
            .await
            .unwrap();

        let account = store.find_account("mine").await.unwrap().unwrap();
        assert_eq!(
            account.link,
            Some(AccountLink {
                connection_id: "bank-1".into(),
                institution_name: Some("First Platypus Bank".into()),
                mask: Some("0000".into()),
            })
        );

        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(connection.accounts[0].account_id.as_deref(), Some("mine"));
    }

    #[tokio::test]
    async fn linking_an_existing_account_updates_it() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .insert_account(&checking_account("mine", "My checking"))
            .await
            .unwrap();

        store
            .update_bank_links(&BankLinkUpdate {
                renamed_accounts: vec![AccountRename {
                    id: "mine".into(),
                    name: "Account checking".into(),
                }],
                links: vec![linked("checking", "mine")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();

        let account = store.find_account("mine").await.unwrap().unwrap();
        assert_eq!(account.name, "Account checking");
        assert_eq!(account.account_type, AccountType::Checking);
        assert_eq!(account.link.unwrap().connection_id, "bank-1");
    }

    #[tokio::test]
    async fn unlinking_keeps_the_kauri_account() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "mine", "Checking"))
            .await
            .unwrap();

        store
            .update_bank_links(&BankLinkUpdate {
                links: vec![unlinked("checking", "mine")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();

        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(connection.accounts[0].account_id, None);
        let kept = store.find_account("mine").await.unwrap().unwrap();
        assert_eq!(kept.link, None);
    }

    #[tokio::test]
    async fn a_failed_write_rolls_back_the_whole_update() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&two_account_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "first", "Checking"))
            .await
            .unwrap();

        let linked_twice = store
            .update_bank_links(&BankLinkUpdate {
                new_accounts: vec![checking_account("card", "Card")],
                links: vec![linked("card", "first")],
                ..BankLinkUpdate::default()
            })
            .await;
        let missing_account = store
            .update_bank_links(&BankLinkUpdate {
                renamed_accounts: vec![AccountRename {
                    id: "missing".into(),
                    name: "Card".into(),
                }],
                ..BankLinkUpdate::default()
            })
            .await;
        let missing_bank_account = store
            .update_bank_links(&BankLinkUpdate {
                new_accounts: vec![checking_account("card", "Card")],
                links: vec![linked("missing", "card")],
                ..BankLinkUpdate::default()
            })
            .await;

        assert!(linked_twice.is_err());
        assert!(missing_account.is_err());
        assert!(missing_bank_account.is_err());
        assert_eq!(count(&store, KAURI_ACCOUNTS).await, 1);
        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(connection.accounts[0].account_id.as_deref(), Some("first"));
        assert_eq!(connection.accounts[1].account_id, None);
    }

    #[tokio::test]
    async fn a_link_that_changed_since_it_was_read_is_not_overwritten() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "first", "Checking"))
            .await
            .unwrap();

        let stale_link = store
            .update_bank_links(&link_new("checking", "second", "Checking"))
            .await
            .unwrap_err();
        let stale_unlink = store
            .update_bank_links(&BankLinkUpdate {
                links: vec![unlinked("checking", "other")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap_err();

        assert!(stale_link.message.contains("changed while you were editing"));
        assert!(stale_unlink.message.contains("changed while you were editing"));
        assert!(store.find_account("second").await.unwrap().is_none());
        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(connection.accounts[0].account_id.as_deref(), Some("first"));
    }

    #[tokio::test]
    async fn deleting_a_connection_keeps_its_kauri_accounts() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "mine", "Checking"))
            .await
            .unwrap();

        assert!(store.delete_bank_connection("bank-1").await.unwrap());
        assert!(!store.delete_bank_connection("bank-1").await.unwrap());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(count(&store, BANK_ACCOUNTS).await, 0);

        let kept = store.find_account("mine").await.unwrap().unwrap();
        assert_eq!(kept.link, None);
    }

    #[tokio::test]
    async fn deleting_a_kauri_account_keeps_its_bank_account_unlinked() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "mine", "Checking"))
            .await
            .unwrap();

        assert!(store.delete_account("mine").await.unwrap());

        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(connection.accounts.len(), 1);
        assert_eq!(connection.accounts[0].account_id, None);
    }

    #[tokio::test]
    async fn a_failed_insert_leaves_nothing_behind() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let original = checking_bank();
        let same_item = bank_connection(
            "bank-2",
            "item-1",
            vec![bank_account("savings", "bank-2", BankAccountKind::Checking)],
        );
        store.insert_bank_connection(&original).await.unwrap();

        assert!(store.insert_bank_connection(&same_item).await.is_err());
        assert_eq!(store.list_bank_connections().await.unwrap(), vec![original]);
        assert_eq!(count(&store, BANK_ACCOUNTS).await, 1);
    }

    #[tokio::test]
    async fn duplicate_accounts_roll_back_the_whole_connection() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut duplicate = bank_account("card", "bank-1", BankAccountKind::CreditCard);
        duplicate.external_id = "plaid-checking".into();
        let connection = bank_connection(
            "bank-1",
            "item-1",
            vec![bank_account("checking", "bank-1", BankAccountKind::Checking), duplicate],
        );

        assert!(store.insert_bank_connection(&connection).await.is_err());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(count(&store, BANK_ACCOUNTS).await, 0);
    }

    fn imported(id: &str, external_id: &str, status: TransactionStatus) -> ImportedTransaction {
        ImportedTransaction {
            id: id.into(),
            account_id: "mine".into(),
            bank_account_id: "checking".into(),
            external_id: external_id.into(),
            date: "2026-12-05".into(),
            description: "Coffee".into(),
            merchant: Some("Cafe".into()),
            amount_cents: -450,
            status,
            source: TransactionSource::Plaid,
        }
    }

    async fn imported_ids(store: &SqliteStore) -> Vec<(String, String)> {
        store
            .list_imported_transactions("bank-1")
            .await
            .unwrap()
            .into_iter()
            .map(|stored| (stored.transaction.external_id, stored.transaction.id))
            .collect()
    }

    fn sync(expected_cursor: Option<&str>, cursor: &str) -> BankSyncUpdate {
        BankSyncUpdate {
            connection_id: "bank-1".into(),
            expected_cursor: expected_cursor.map(String::from),
            cursor: cursor.into(),
            synced_at: "2026-12-06T12:00:00Z".into(),
            status: BankConnectionStatus::Connected,
            inserts: Vec::new(),
            updates: Vec::new(),
            links: Vec::new(),
            unlinks: Vec::new(),
            deletes: Vec::new(),
        }
    }

    async fn linked_checking() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store.insert_bank_connection(&checking_bank()).await.unwrap();
        store
            .update_bank_links(&link_new("checking", "mine", "Checking"))
            .await
            .unwrap();
        store
    }

    #[tokio::test]
    async fn linking_sets_where_imports_start_and_unlinking_clears_it() {
        let store = linked_checking().await;
        let linked = store.find_bank_connection("bank-1").await.unwrap().unwrap();

        store
            .update_bank_links(&BankLinkUpdate {
                links: vec![unlinked("checking", "mine")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();
        let unlinked = store.find_bank_connection("bank-1").await.unwrap().unwrap();

        assert_eq!(linked.accounts[0].import_from.as_deref(), Some("2026-11-01"));
        assert_eq!(unlinked.accounts[0].import_from, None);
    }

    #[tokio::test]
    async fn a_sync_writes_its_transactions_and_moves_the_cursor() {
        let store = linked_checking().await;

        let mut first = sync(None, "cursor-1");
        first.inserts = vec![imported("t1", "pending-1", TransactionStatus::Pending)];
        store.apply_bank_sync(&first).await.unwrap();

        let inserted = store.find_transaction("t1").await.unwrap().unwrap();
        let connection = store.find_bank_connection("bank-1").await.unwrap().unwrap();
        assert_eq!(
            imported_ids(&store).await,
            [("pending-1".to_string(), "t1".to_string())]
        );
        assert_eq!(inserted.source, TransactionSource::Plaid);
        assert_eq!(inserted.status, TransactionStatus::Pending);
        assert_eq!(inserted.category_id, None);
        assert_eq!(
            store.find_sync_cursor("bank-1").await.unwrap().as_deref(),
            Some("cursor-1")
        );
        assert_eq!(connection.last_synced_at.as_deref(), Some("2026-12-06T12:00:00Z"));

        let mut second = sync(Some("cursor-1"), "cursor-2");
        second.updates = vec![imported("t1", "posted-1", TransactionStatus::Posted)];
        store.apply_bank_sync(&second).await.unwrap();

        let updated = store.find_transaction("t1").await.unwrap().unwrap();
        assert_eq!(updated.status, TransactionStatus::Posted);
        assert_eq!(imported_ids(&store).await, [("posted-1".to_string(), "t1".to_string())]);

        let mut third = sync(Some("cursor-2"), "cursor-3");
        third.deletes = vec!["t1".into()];
        store.apply_bank_sync(&third).await.unwrap();

        assert!(store.find_transaction("t1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_sync_from_a_stale_cursor_writes_nothing() {
        let store = linked_checking().await;
        store.apply_bank_sync(&sync(None, "cursor-1")).await.unwrap();

        let mut stale = sync(None, "cursor-2");
        stale.inserts = vec![imported("t1", "external-1", TransactionStatus::Posted)];
        let error = store.apply_bank_sync(&stale).await.unwrap_err();

        assert!(error.message.contains("changed while it was syncing"));
        assert!(store.find_transaction("t1").await.unwrap().is_none());
        assert_eq!(
            store.find_sync_cursor("bank-1").await.unwrap().as_deref(),
            Some("cursor-1")
        );
    }

    #[tokio::test]
    async fn a_successful_sync_marks_the_bank_connected() {
        let store = linked_checking().await;
        store
            .set_bank_connection_status("bank-1", BankConnectionStatus::ReconnectRequired)
            .await
            .unwrap();
        let needs_sign_in = store.find_bank_connection("bank-1").await.unwrap().unwrap().status;

        store.apply_bank_sync(&sync(None, "cursor-1")).await.unwrap();
        let synced = store.find_bank_connection("bank-1").await.unwrap().unwrap().status;

        assert_eq!(needs_sign_in, BankConnectionStatus::ReconnectRequired);
        assert_eq!(synced, BankConnectionStatus::Connected);
    }

    #[tokio::test]
    async fn linking_can_restart_the_bank_sync() {
        let store = linked_checking().await;
        store.apply_bank_sync(&sync(None, "cursor-1")).await.unwrap();
        store
            .insert_bank_connection(&card_bank("bank-2", "item-2"))
            .await
            .unwrap();

        store
            .update_bank_links(&BankLinkUpdate {
                new_accounts: vec![checking_account("card", "Card")],
                links: vec![linked("bank-2-card", "card")],
                clear_sync_cursor: Some("bank-1".into()),
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();

        assert_eq!(store.find_sync_cursor("bank-1").await.unwrap(), None);
    }

    #[tokio::test]
    async fn matched_rows_keep_their_details_and_source_and_can_be_unlinked() {
        let store = linked_checking().await;
        store
            .insert_transaction(&crate::FinanceTransaction {
                id: "typed".into(),
                date: "2026-12-04".into(),
                description: "Latte".into(),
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
            })
            .await
            .unwrap();

        let mut first = sync(None, "cursor-1");
        first.links = vec![imported("typed", "external-2", TransactionStatus::Pending)];
        store.apply_bank_sync(&first).await.unwrap();

        let typed = store.find_transaction("typed").await.unwrap().unwrap();
        assert_eq!(
            (typed.description.as_str(), typed.date.as_str()),
            ("Latte", "2026-12-04")
        );
        assert_eq!(
            (typed.status, typed.source),
            (TransactionStatus::Posted, TransactionSource::Manual)
        );
        assert_eq!(
            imported_ids(&store).await,
            [("external-2".to_string(), "typed".to_string())]
        );

        let mut second = sync(Some("cursor-1"), "cursor-2");
        second.unlinks = vec!["typed".into()];
        store.apply_bank_sync(&second).await.unwrap();

        assert!(imported_ids(&store).await.is_empty());
        assert!(store.find_transaction("typed").await.unwrap().is_some());
    }

    #[tokio::test]
    async fn a_bank_id_can_move_from_one_row_to_another_in_one_sync() {
        let store = linked_checking().await;
        store
            .insert_transaction(&crate::FinanceTransaction {
                id: "typed".into(),
                date: "2026-12-04".into(),
                description: "Latte".into(),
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
            })
            .await
            .unwrap();
        let mut first = sync(None, "cursor-1");
        first.inserts = vec![imported("t1", "pending-1", TransactionStatus::Pending)];
        store.apply_bank_sync(&first).await.unwrap();

        let mut second = sync(Some("cursor-1"), "cursor-2");
        second.updates = vec![imported("t1", "posted-1", TransactionStatus::Posted)];
        second.links = vec![imported("typed", "pending-1", TransactionStatus::Pending)];
        store.apply_bank_sync(&second).await.unwrap();

        let mut ids = imported_ids(&store).await;
        ids.sort();
        assert_eq!(
            ids,
            [
                ("pending-1".to_string(), "typed".to_string()),
                ("posted-1".to_string(), "t1".to_string())
            ]
        );
    }
    fn entered(id: &str, source: TransactionSource) -> crate::FinanceTransaction {
        crate::FinanceTransaction {
            id: id.into(),
            date: "2026-12-04".into(),
            description: "Latte".into(),
            merchant: None,
            amount_cents: -450,
            status: TransactionStatus::Posted,
            category_id: None,
            category_hint: None,
            account_id: "mine".into(),
            source,
            transfer: false,
            transfer_counterpart: None,
            ownership: TransactionOwnership::Manual,
        }
    }

    async fn with_every_ownership() -> SqliteStore {
        let store = linked_checking().await;
        for (id, source) in [
            ("typed", TransactionSource::Manual),
            ("demo", TransactionSource::Demo),
            ("left", TransactionSource::Plaid),
            ("matched", TransactionSource::Manual),
            ("rematched", TransactionSource::Plaid),
        ] {
            store.insert_transaction(&entered(id, source)).await.unwrap();
        }

        let mut first = sync(None, "cursor-1");
        first.inserts = vec![imported("imported", "external-1", TransactionStatus::Posted)];
        first.links = vec![
            imported("matched", "external-2", TransactionStatus::Posted),
            imported("rematched", "external-3", TransactionStatus::Posted),
        ];
        store.apply_bank_sync(&first).await.unwrap();
        store
    }

    async fn ownerships(store: &SqliteStore) -> Vec<(String, TransactionOwnership)> {
        let mut ownerships: Vec<_> = store
            .all_transactions()
            .await
            .unwrap()
            .into_iter()
            .map(|transaction| (transaction.id, transaction.ownership))
            .collect();
        ownerships.sort_by(|(id, _), (other, _)| id.cmp(other));
        ownerships
    }

    fn expected(ownerships: [(&str, TransactionOwnership); 6]) -> Vec<(String, TransactionOwnership)> {
        ownerships.map(|(id, ownership)| (id.to_string(), ownership)).to_vec()
    }

    #[tokio::test]
    async fn ownership_follows_the_bank_link() {
        use TransactionOwnership::{History, Imported, Manual, Matched};

        let store = with_every_ownership().await;
        let while_linked = expected([
            ("demo", Manual),
            ("imported", Imported),
            ("left", History),
            ("matched", Matched),
            ("rematched", Matched),
            ("typed", Manual),
        ]);
        let once_unlinked = expected([
            ("demo", Manual),
            ("imported", History),
            ("left", History),
            ("matched", Manual),
            ("rematched", History),
            ("typed", Manual),
        ]);
        assert_eq!(ownerships(&store).await, while_linked);

        store
            .update_bank_links(&BankLinkUpdate {
                links: vec![unlinked("checking", "mine")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();
        assert_eq!(ownerships(&store).await, once_unlinked);

        store
            .update_bank_links(&BankLinkUpdate {
                links: vec![linked("checking", "mine")],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();
        assert_eq!(ownerships(&store).await, while_linked);

        store.delete_bank_connection("bank-1").await.unwrap();
        assert_eq!(ownerships(&store).await, once_unlinked);
    }

    #[tokio::test]
    async fn only_transactions_the_user_owns_can_be_changed_or_matched() {
        let store = with_every_ownership().await;
        let mut sync = store.begin_bank_sync().await.unwrap();
        let candidates = sync.list_match_candidates("mine", "2026-12-01").await.unwrap();
        drop(sync);

        for transaction in store.all_transactions().await.unwrap() {
            let user_owned = !transaction.ownership.is_bank_owned();
            let id = &transaction.id;

            assert_eq!(
                candidates.iter().any(|candidate| candidate.id == *id),
                user_owned,
                "{id}"
            );
            assert_eq!(
                store.update_transaction(&transaction, true).await.unwrap(),
                user_owned,
                "{id}"
            );
            assert_eq!(store.delete_transaction(id).await.unwrap(), user_owned, "{id}");
        }
    }
}
