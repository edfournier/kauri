use async_trait::async_trait;

use super::SqliteStore;
use crate::models::SettingId;
use crate::store::{SettingWrite, SettingsStore};
use crate::AppResult;

#[async_trait]
impl SettingsStore for SqliteStore {
    async fn get_setting(&self, id: SettingId) -> AppResult<Option<String>> {
        let value = sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?1")
            .bind(id.name())
            .fetch_optional(&self.pool)
            .await?;
        Ok(value)
    }

    async fn write_settings(&self, writes: &[SettingWrite<'_>]) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;

        for write in writes {
            match write.value {
                Some(value) => {
                    sqlx::query(
                        "INSERT INTO settings (key, value) VALUES (?1, ?2)
                         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                    )
                    .bind(write.id.name())
                    .bind(value)
                    .execute(&mut *transaction)
                    .await?;
                }
                None => {
                    sqlx::query("DELETE FROM settings WHERE key = ?1")
                        .bind(write.id.name())
                        .execute(&mut *transaction)
                        .await?;
                }
            }
        }

        transaction.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(id: SettingId, value: &str) -> SettingWrite<'_> {
        SettingWrite { id, value: Some(value) }
    }

    #[tokio::test]
    async fn missing_setting_reads_as_none() {
        let store = SqliteStore::open_in_memory().await.unwrap();

        assert!(store.get_setting(SettingId::PlaidEnvironment).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_batch_sets_overwrites_and_deletes_together() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        store
            .write_settings(&[
                set(SettingId::PlaidEnvironment, "sandbox"),
                set(SettingId::PlaidClientId, "client"),
            ])
            .await
            .unwrap();

        store
            .write_settings(&[
                set(SettingId::PlaidEnvironment, "production"),
                SettingWrite {
                    id: SettingId::PlaidClientId,
                    value: None,
                },
            ])
            .await
            .unwrap();

        let environment = store.get_setting(SettingId::PlaidEnvironment).await.unwrap();
        assert_eq!(environment.as_deref(), Some("production"));
        assert!(store.get_setting(SettingId::PlaidClientId).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn an_empty_batch_changes_nothing() {
        let store = SqliteStore::open_in_memory().await.unwrap();

        store.write_settings(&[]).await.unwrap();

        assert!(store.get_setting(SettingId::PlaidEnvironment).await.unwrap().is_none());
    }
}
