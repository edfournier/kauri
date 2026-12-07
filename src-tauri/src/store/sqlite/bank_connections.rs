use std::collections::HashMap;

use async_trait::async_trait;

use super::{parsed, SqliteStore};
use crate::store::BankConnectionStore;
use crate::{
    AppResult, BankAccount, BankAccountType, BankConnection, BankConnectionStatus, PlaidEnvironment,
};

macro_rules! connection_columns {
    () => {
        "id, plaid_item_id, plaid_environment, institution_id, institution_name, status, created_at, last_synced_at"
    };
}

macro_rules! account_columns {
    () => {
        "id, connection_id, plaid_account_id, name, official_name, mask, account_type, subtype, current_balance_cents, available_balance_cents, limit_cents, iso_currency_code"
    };
}

const LIST_CONNECTIONS_SQL: &str = concat!(
    "SELECT ",
    connection_columns!(),
    " FROM bank_connections ORDER BY created_at, rowid"
);

const LIST_ACCOUNTS_SQL: &str = concat!(
    "SELECT ",
    account_columns!(),
    " FROM bank_accounts ORDER BY rowid"
);

const GET_CONNECTION_SQL: &str = concat!(
    "SELECT ",
    connection_columns!(),
    " FROM bank_connections WHERE id = ?1"
);

const GET_ACCOUNTS_SQL: &str = concat!(
    "SELECT ",
    account_columns!(),
    " FROM bank_accounts WHERE connection_id = ?1 ORDER BY rowid"
);

const INSERT_CONNECTION_SQL: &str = concat!(
    "INSERT INTO bank_connections (",
    connection_columns!(),
    ") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"
);

const INSERT_ACCOUNT_SQL: &str = concat!(
    "INSERT INTO bank_accounts (",
    account_columns!(),
    ") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
);

type ConnectionRow = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    Option<String>,
);

type AccountRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<String>,
);

fn connection(row: ConnectionRow, accounts: Vec<BankAccount>) -> AppResult<BankConnection> {
    let (
        id,
        plaid_item_id,
        environment,
        institution_id,
        institution_name,
        status,
        created_at,
        last_synced_at,
    ) = row;

    Ok(BankConnection {
        id,
        plaid_item_id,
        environment: parsed(&environment, PlaidEnvironment::parse, "plaid_environment")?,
        institution_id,
        institution_name,
        status: parsed(&status, BankConnectionStatus::parse, "status")?,
        created_at,
        last_synced_at,
        accounts,
    })
}

fn account(row: AccountRow) -> AppResult<BankAccount> {
    let (
        id,
        connection_id,
        plaid_account_id,
        name,
        official_name,
        mask,
        account_type,
        subtype,
        current_balance_cents,
        available_balance_cents,
        limit_cents,
        iso_currency_code,
    ) = row;

    Ok(BankAccount {
        id,
        connection_id,
        plaid_account_id,
        name,
        official_name,
        mask,
        account_type: parsed(&account_type, BankAccountType::parse, "account_type")?,
        subtype,
        current_balance_cents,
        available_balance_cents,
        limit_cents,
        iso_currency_code,
    })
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
                let accounts = accounts_by_connection.remove(&row.0).unwrap_or_default();
                connection(row, accounts)
            })
            .collect()
    }

    async fn find_bank_connection(&self, id: &str) -> AppResult<Option<BankConnection>> {
        let Some(row) = sqlx::query_as::<_, ConnectionRow>(GET_CONNECTION_SQL)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(None);
        };

        let accounts = sqlx::query_as::<_, AccountRow>(GET_ACCOUNTS_SQL)
            .bind(id)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(account)
            .collect::<AppResult<Vec<_>>>()?;

        connection(row, accounts).map(Some)
    }

    async fn insert_bank_connection(&self, connection: &BankConnection) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;

        sqlx::query(INSERT_CONNECTION_SQL)
            .bind(&connection.id)
            .bind(&connection.plaid_item_id)
            .bind(connection.environment.as_str())
            .bind(&connection.institution_id)
            .bind(&connection.institution_name)
            .bind(connection.status.as_str())
            .bind(&connection.created_at)
            .bind(&connection.last_synced_at)
            .execute(&mut *transaction)
            .await?;

        for account in &connection.accounts {
            sqlx::query(INSERT_ACCOUNT_SQL)
                .bind(&account.id)
                .bind(&connection.id)
                .bind(&account.plaid_account_id)
                .bind(&account.name)
                .bind(&account.official_name)
                .bind(&account.mask)
                .bind(account.account_type.as_str())
                .bind(&account.subtype)
                .bind(account.current_balance_cents)
                .bind(account.available_balance_cents)
                .bind(account.limit_cents)
                .bind(&account.iso_currency_code)
                .execute(&mut *transaction)
                .await?;
        }

        transaction.commit().await?;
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

    fn bank_account(id: &str, connection_id: &str, account_type: BankAccountType) -> BankAccount {
        BankAccount {
            id: id.into(),
            connection_id: connection_id.into(),
            plaid_account_id: format!("plaid-{id}"),
            name: format!("Account {id}"),
            official_name: None,
            mask: Some("0000".into()),
            account_type,
            subtype: None,
            current_balance_cents: Some(12_345),
            available_balance_cents: None,
            limit_cents: None,
            iso_currency_code: Some("USD".into()),
        }
    }

    fn bank_connection(
        id: &str,
        plaid_item_id: &str,
        accounts: Vec<BankAccount>,
    ) -> BankConnection {
        BankConnection {
            id: id.into(),
            plaid_item_id: plaid_item_id.into(),
            environment: PlaidEnvironment::Sandbox,
            institution_id: Some("ins_109508".into()),
            institution_name: Some("First Platypus Bank".into()),
            status: BankConnectionStatus::Connected,
            created_at: format!("2026-12-06T12:00:0{}Z", id.len() % 10),
            last_synced_at: None,
            accounts,
        }
    }

    async fn account_count(store: &SqliteStore) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM bank_accounts")
            .fetch_one(&store.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn inserts_and_lists_connections_with_their_own_accounts() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let checking = bank_connection(
            "bank-1",
            "item-1",
            vec![
                bank_account("checking", "bank-1", BankAccountType::Depository),
                bank_account("card", "bank-1", BankAccountType::Credit),
            ],
        );
        let loans = bank_connection(
            "bank-22",
            "item-2",
            vec![bank_account("mortgage", "bank-22", BankAccountType::Loan)],
        );

        store.insert_bank_connection(&checking).await.unwrap();
        store.insert_bank_connection(&loans).await.unwrap();

        assert_eq!(
            store.list_bank_connections().await.unwrap(),
            vec![checking, loans]
        );
    }

    #[tokio::test]
    async fn finds_connections_by_id() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let connection = bank_connection(
            "bank-1",
            "item-1",
            vec![bank_account(
                "checking",
                "bank-1",
                BankAccountType::Depository,
            )],
        );
        store.insert_bank_connection(&connection).await.unwrap();

        let found = store.find_bank_connection("bank-1").await.unwrap();

        assert_eq!(found, Some(connection));
        assert!(store
            .find_bank_connection("missing")
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn deleting_a_connection_removes_its_accounts() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let connection = bank_connection(
            "bank-1",
            "item-1",
            vec![bank_account(
                "checking",
                "bank-1",
                BankAccountType::Depository,
            )],
        );
        store.insert_bank_connection(&connection).await.unwrap();

        assert!(store.delete_bank_connection("bank-1").await.unwrap());
        assert!(!store.delete_bank_connection("bank-1").await.unwrap());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(account_count(&store).await, 0);
    }

    #[tokio::test]
    async fn a_failed_insert_leaves_nothing_behind() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let original = bank_connection(
            "bank-1",
            "item-1",
            vec![bank_account(
                "checking",
                "bank-1",
                BankAccountType::Depository,
            )],
        );
        let same_item = bank_connection(
            "bank-2",
            "item-1",
            vec![bank_account(
                "savings",
                "bank-2",
                BankAccountType::Depository,
            )],
        );
        store.insert_bank_connection(&original).await.unwrap();

        assert!(store.insert_bank_connection(&same_item).await.is_err());
        assert_eq!(store.list_bank_connections().await.unwrap(), vec![original]);
        assert_eq!(account_count(&store).await, 1);
    }

    #[tokio::test]
    async fn duplicate_accounts_roll_back_the_whole_connection() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut duplicate = bank_account("card", "bank-1", BankAccountType::Credit);
        duplicate.plaid_account_id = "plaid-checking".into();
        let connection = bank_connection(
            "bank-1",
            "item-1",
            vec![
                bank_account("checking", "bank-1", BankAccountType::Depository),
                duplicate,
            ],
        );

        assert!(store.insert_bank_connection(&connection).await.is_err());
        assert!(store.list_bank_connections().await.unwrap().is_empty());
        assert_eq!(account_count(&store).await, 0);
    }
}
