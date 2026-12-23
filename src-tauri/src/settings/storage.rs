use std::sync::Arc;

use crate::error::AppResult;
use crate::models::SettingId;
use crate::secrets::{Secret, SecretKey, SecretStore};
use crate::store::{SettingWrite, SettingsStore};

pub struct SettingStorage {
    values: Arc<dyn SettingsStore>,
    secrets: Arc<dyn SecretStore>,
}

impl SettingStorage {
    pub fn new(values: Arc<dyn SettingsStore>, secrets: Arc<dyn SecretStore>) -> Self {
        Self { values, secrets }
    }

    pub async fn get(&self, id: SettingId) -> AppResult<Option<Secret>> {
        if id.is_secret() {
            return self.secrets.get(&SecretKey::Setting(id)).await;
        }

        Ok(self.values.get_setting(id).await?.map(Secret::new))
    }

    pub async fn write(&self, changes: &[(SettingId, Option<&Secret>)]) -> AppResult<()> {
        for (id, value) in changes.iter().filter(|(id, _)| id.is_secret()) {
            let key = SecretKey::Setting(*id);
            match value {
                Some(value) => self.secrets.set(&key, value).await?,
                None => {
                    self.secrets.delete(&key).await?;
                }
            }
        }

        let plain: Vec<SettingWrite> = changes
            .iter()
            .filter(|(id, _)| !id.is_secret())
            .map(|(id, value)| SettingWrite {
                id: *id,
                value: value.map(Secret::expose),
            })
            .collect();
        if !plain.is_empty() {
            self.values.write_settings(&plain).await?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::KeyringSecretStore;
    use crate::store::SqliteStore;

    async fn storage() -> (SettingStorage, Arc<SqliteStore>, Arc<KeyringSecretStore>) {
        let values = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let secrets = Arc::new(KeyringSecretStore::with_store(
            keyring_core::mock::Store::new().unwrap(),
            "com.kauri.test",
        ));
        (SettingStorage::new(values.clone(), secrets.clone()), values, secrets)
    }

    #[tokio::test]
    async fn a_mixed_write_splits_between_the_two_stores() {
        let (storage, values, secrets) = storage().await;
        let client = Secret::new("client");
        let secret = Secret::new("secret");

        storage
            .write(&[
                (SettingId::PlaidClientId, Some(&client)),
                (SettingId::PlaidSandboxSecret, Some(&secret)),
            ])
            .await
            .unwrap();

        let stored = values.get_setting(SettingId::PlaidClientId).await.unwrap();
        assert_eq!(stored.as_deref(), Some("client"));
        assert!(values
            .get_setting(SettingId::PlaidSandboxSecret)
            .await
            .unwrap()
            .is_none());

        let secret_key = SecretKey::Setting(SettingId::PlaidSandboxSecret);
        assert_eq!(secrets.get(&secret_key).await.unwrap().unwrap().expose(), "secret");
        let client_key = SecretKey::Setting(SettingId::PlaidClientId);
        assert!(secrets.get(&client_key).await.unwrap().is_none());

        assert_eq!(
            storage.get(SettingId::PlaidClientId).await.unwrap().unwrap().expose(),
            "client"
        );
        assert_eq!(
            storage
                .get(SettingId::PlaidSandboxSecret)
                .await
                .unwrap()
                .unwrap()
                .expose(),
            "secret"
        );
    }

    #[tokio::test]
    async fn clearing_removes_either_kind() {
        let (storage, ..) = storage().await;
        let client = Secret::new("client");
        let secret = Secret::new("secret");
        storage
            .write(&[
                (SettingId::PlaidClientId, Some(&client)),
                (SettingId::PlaidSandboxSecret, Some(&secret)),
            ])
            .await
            .unwrap();

        storage
            .write(&[
                (SettingId::PlaidClientId, None),
                (SettingId::PlaidSandboxSecret, None),
                (SettingId::PlaidProductionSecret, None),
            ])
            .await
            .unwrap();

        assert!(storage.get(SettingId::PlaidClientId).await.unwrap().is_none());
        assert!(storage.get(SettingId::PlaidSandboxSecret).await.unwrap().is_none());
    }
}
