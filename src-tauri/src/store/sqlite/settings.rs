use async_trait::async_trait;

use super::SqliteStore;
use crate::store::{SettingKey, SettingsStore};
use crate::AppResult;

#[async_trait]
impl SettingsStore for SqliteStore {
    async fn get_setting(&self, key: SettingKey) -> AppResult<Option<String>> {
        let value = sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?1")
            .bind(key.name())
            .fetch_optional(&self.pool)
            .await?;
        Ok(value)
    }

    async fn set_setting(&self, key: SettingKey, value: &str) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(key.name())
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_setting(&self, key: SettingKey) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM settings WHERE key = ?1")
            .bind(key.name())
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_setting_reads_as_none() {
        let store = SqliteStore::open_in_memory().await.unwrap();

        assert!(store
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn set_overwrites_and_delete_reports_existence() {
        let store = SqliteStore::open_in_memory().await.unwrap();

        store
            .set_setting(SettingKey::PlaidEnvironment, "sandbox")
            .await
            .unwrap();
        store
            .set_setting(SettingKey::PlaidEnvironment, "production")
            .await
            .unwrap();
        let value = store
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap();
        assert_eq!(value.as_deref(), Some("production"));

        assert!(store
            .delete_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap());
        assert!(!store
            .delete_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap());
    }
}
