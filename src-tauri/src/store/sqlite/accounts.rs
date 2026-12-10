use async_trait::async_trait;

use super::{parsed, SqliteStore};
use crate::store::AccountStore;
use crate::{Account, AccountLink, AccountType, AppResult};

macro_rules! select_accounts {
    () => {
        "SELECT a.id, a.name, a.account_type, b.connection_id, c.institution_name, b.mask
         FROM accounts a
         LEFT JOIN bank_accounts b ON b.account_id = a.id
         LEFT JOIN bank_connections c ON c.id = b.connection_id"
    };
}

const LIST_SQL: &str = concat!(select_accounts!(), " ORDER BY a.name");
const GET_SQL: &str = concat!(select_accounts!(), " WHERE a.id = ?1");
const LIST_BY_NAME_SQL: &str = concat!(select_accounts!(), " WHERE a.name = ?1 ORDER BY a.id");

type AccountRow = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn account(row: AccountRow) -> AppResult<Account> {
    let (id, name, account_type, connection_id, institution_name, mask) = row;

    Ok(Account {
        id,
        name,
        account_type: parsed(&account_type, AccountType::parse, "account type")?,
        link: connection_id.map(|connection_id| AccountLink {
            connection_id,
            institution_name,
            mask,
        }),
    })
}

#[async_trait]
impl AccountStore for SqliteStore {
    async fn list_accounts(&self) -> AppResult<Vec<Account>> {
        let rows = sqlx::query_as::<_, AccountRow>(LIST_SQL)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(account).collect()
    }

    async fn find_account(&self, id: &str) -> AppResult<Option<Account>> {
        let row = sqlx::query_as::<_, AccountRow>(GET_SQL)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.map(account).transpose()
    }

    async fn find_accounts_by_name(&self, name: &str) -> AppResult<Vec<Account>> {
        let rows = sqlx::query_as::<_, AccountRow>(LIST_BY_NAME_SQL)
            .bind(name)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(account).collect()
    }

    async fn insert_account(&self, account: &Account) -> AppResult<()> {
        sqlx::query("INSERT INTO accounts (id, name, account_type) VALUES (?1, ?2, ?3)")
            .bind(&account.id)
            .bind(&account.name)
            .bind(account.account_type.as_str())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_account(&self, account: &Account) -> AppResult<bool> {
        let result = sqlx::query("UPDATE accounts SET name = ?1, account_type = ?2 WHERE id = ?3")
            .bind(&account.name)
            .bind(account.account_type.as_str())
            .bind(&account.id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn delete_account(&self, id: &str) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_account(id: &str, name: &str) -> Account {
        Account {
            id: id.into(),
            name: name.into(),
            account_type: AccountType::Checking,
            link: None,
        }
    }

    #[tokio::test]
    async fn lists_accounts_by_name_and_finds_every_match_ignoring_case() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store
            .insert_account(&new_account("2", "Wallet"))
            .await
            .unwrap();
        store
            .insert_account(&new_account("1", "Chequing"))
            .await
            .unwrap();

        let names: Vec<_> = store
            .list_accounts()
            .await
            .unwrap()
            .into_iter()
            .map(|account| account.name)
            .collect();
        assert_eq!(names, ["Chequing", "Wallet"]);
        store
            .insert_account(&new_account("3", "wallet"))
            .await
            .unwrap();
        let ids: Vec<_> = store
            .find_accounts_by_name("WALLET")
            .await
            .unwrap()
            .into_iter()
            .map(|account| account.id)
            .collect();
        assert_eq!(ids, ["2", "3"]);
        assert!(store.find_account("missing").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn updates_and_deletes_accounts() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store
            .insert_account(&new_account("1", "Wallet"))
            .await
            .unwrap();

        let mut card = new_account("1", "Visa");
        card.account_type = AccountType::CreditCard;
        assert!(store.update_account(&card).await.unwrap());
        assert_eq!(store.find_account("1").await.unwrap().unwrap(), card);
        assert!(!store
            .update_account(&new_account("missing", "Other"))
            .await
            .unwrap());

        assert!(store.delete_account("1").await.unwrap());
        assert!(!store.delete_account("1").await.unwrap());
    }
}
