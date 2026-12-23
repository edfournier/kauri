use async_trait::async_trait;
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::bank_connections::{apply_sync, find_connection, sync_cursor};
use super::transactions::{imported_transactions, match_candidates};
#[cfg(test)]
use super::SqliteStore;
#[cfg(test)]
use crate::store::BankConnectionStore;
use crate::store::{BankSyncTransaction, BankSyncUpdate, ImportedTransaction, MatchCandidate};
use crate::{AppResult, BankConnection};

pub(super) struct SqliteBankSync {
    transaction: Transaction<'static, Sqlite>,
}

impl SqliteBankSync {
    pub(super) async fn begin(pool: &SqlitePool) -> AppResult<Self> {
        let transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
        Ok(Self { transaction })
    }
}

#[async_trait]
impl BankSyncTransaction for SqliteBankSync {
    async fn find_bank_connection(&mut self, id: &str) -> AppResult<Option<BankConnection>> {
        find_connection(&mut self.transaction, id).await
    }

    async fn find_sync_cursor(&mut self, connection_id: &str) -> AppResult<Option<String>> {
        sync_cursor(&mut self.transaction, connection_id).await
    }

    async fn list_imported_transactions(&mut self, connection_id: &str) -> AppResult<Vec<ImportedTransaction>> {
        imported_transactions(&mut self.transaction, connection_id).await
    }

    async fn list_match_candidates(
        &mut self,
        account_id: &str,
        bank_account_id: &str,
        from: &str,
    ) -> AppResult<Vec<MatchCandidate>> {
        match_candidates(&mut self.transaction, account_id, bank_account_id, from).await
    }

    async fn apply_bank_sync(&mut self, update: &BankSyncUpdate) -> AppResult<()> {
        apply_sync(&mut self.transaction, update).await
    }

    async fn commit(self: Box<Self>) -> AppResult<()> {
        self.transaction.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
impl SqliteStore {
    pub(crate) async fn apply_bank_sync(&self, update: &BankSyncUpdate) -> AppResult<()> {
        let mut sync = self.begin_bank_sync().await?;
        sync.apply_bank_sync(update).await?;
        sync.commit().await
    }

    pub(crate) async fn set_sync_cursor(&self, connection_id: &str, cursor: &str) -> AppResult<()> {
        sqlx::query("UPDATE bank_connections SET sync_cursor = ?1 WHERE id = ?2")
            .bind(cursor)
            .bind(connection_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub(crate) async fn list_imported_transactions(&self, connection_id: &str) -> AppResult<Vec<ImportedTransaction>> {
        self.begin_bank_sync()
            .await?
            .list_imported_transactions(connection_id)
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use uuid::Uuid;

    use super::*;
    use crate::store::AccountStore;
    use crate::{Account, AccountType};

    struct TempDatabase(std::path::PathBuf);

    impl Drop for TempDatabase {
        fn drop(&mut self) {
            for suffix in ["", "-wal", "-shm"] {
                let mut path = self.0.clone().into_os_string();
                path.push(suffix);
                let _ = std::fs::remove_file(path);
            }
        }
    }

    #[tokio::test]
    async fn other_writes_wait_until_a_bank_sync_commits() {
        let database = TempDatabase(std::env::temp_dir().join(format!("kauri-{}.db", Uuid::new_v4())));
        let store = Arc::new(SqliteStore::open(&database.0).await.unwrap());
        let sync = store.begin_bank_sync().await.unwrap();

        let writer = store.clone();
        let write = tokio::spawn(async move {
            let account = Account {
                id: "wallet".into(),
                name: "Wallet".into(),
                account_type: AccountType::Cash,
                link: None,
            };
            writer.insert_account(&account).await.unwrap();
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!write.is_finished());
        assert!(store.list_accounts().await.unwrap().is_empty());

        sync.commit().await.unwrap();
        write.await.unwrap();
        assert_eq!(store.list_accounts().await.unwrap().len(), 1);
    }
}
