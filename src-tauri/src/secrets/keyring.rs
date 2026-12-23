use std::sync::Arc;

use async_trait::async_trait;
use keyring_core::{CredentialStore, Entry, Error as KeyringError};

use super::{Secret, SecretKey, SecretStore};
use crate::error::{AppError, AppResult};

pub struct KeyringSecretStore {
    store: Option<Arc<CredentialStore>>,
    service: String,
}

impl KeyringSecretStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            store: platform_store(),
            service: service.into(),
        }
    }

    pub fn with_store(store: Arc<CredentialStore>, service: impl Into<String>) -> Self {
        Self {
            store: Some(store),
            service: service.into(),
        }
    }

    fn entry(&self, key: &SecretKey) -> AppResult<Entry> {
        let Some(store) = &self.store else {
            return Err(AppError::new(
                "Secure credential storage isn't supported on this platform yet.",
            ));
        };

        Entry::new_in_store(store, &self.service, &key.name()).map_err(keyring_error)
    }
}

#[async_trait]
impl SecretStore for KeyringSecretStore {
    async fn get(&self, key: &SecretKey) -> AppResult<Option<Secret>> {
        let entry = self.entry(key)?;

        match blocking(move || entry.get_password()).await? {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(keyring_error(error)),
        }
    }

    async fn set(&self, key: &SecretKey, secret: &Secret) -> AppResult<()> {
        let entry = self.entry(key)?;
        let value = secret.expose().to_string();

        blocking(move || entry.set_password(&value))
            .await?
            .map_err(keyring_error)
    }

    async fn delete(&self, key: &SecretKey) -> AppResult<bool> {
        let entry = self.entry(key)?;

        match blocking(move || entry.delete_credential()).await? {
            Ok(()) => Ok(true),
            Err(KeyringError::NoEntry) => Ok(false),
            Err(error) => Err(keyring_error(error)),
        }
    }
}

#[cfg(windows)]
fn platform_store() -> Option<Arc<CredentialStore>> {
    available(windows_native_keyring_store::Store::new())
}

#[cfg(target_os = "macos")]
fn platform_store() -> Option<Arc<CredentialStore>> {
    available(apple_native_keyring_store::keychain::Store::new())
}

#[cfg(target_os = "linux")]
fn platform_store() -> Option<Arc<CredentialStore>> {
    available(zbus_secret_service_keyring_store::Store::new())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn platform_store() -> Option<Arc<CredentialStore>> {
    None
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn available<S: keyring_core::api::CredentialStoreApi + Send + Sync + 'static>(
    store: keyring_core::Result<Arc<S>>,
) -> Option<Arc<CredentialStore>> {
    match store {
        Ok(store) => Some(store),
        Err(error) => {
            eprintln!("credential store unavailable: {error}");
            None
        }
    }
}

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> AppResult<T> {
    tokio::task::spawn_blocking(task).await.map_err(AppError::internal)
}

fn keyring_error(error: KeyringError) -> AppError {
    eprintln!("credential store error: {error}");
    AppError::new("Couldn't access the system credential store.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SettingId;

    fn mock_store() -> KeyringSecretStore {
        KeyringSecretStore::with_store(keyring_core::mock::Store::new().unwrap(), "com.kauri.test")
    }

    #[tokio::test]
    async fn missing_secret_reads_as_none() {
        let store = mock_store();

        assert!(store
            .get(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn access_tokens_are_stored_per_connection() {
        let store = mock_store();
        let first = SecretKey::plaid_access_token("connection-1");
        let second = SecretKey::plaid_access_token("connection-2");

        store.set(&first, &Secret::new("access-sandbox-1")).await.unwrap();

        assert_eq!(store.get(&first).await.unwrap().unwrap().expose(), "access-sandbox-1");
        assert!(store.get(&second).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn set_then_get_round_trips() {
        let store = mock_store();

        store
            .set(
                &SecretKey::Setting(SettingId::PlaidSandboxSecret),
                &Secret::new("sandbox-secret"),
            )
            .await
            .unwrap();
        let secret = store
            .get(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(secret.expose(), "sandbox-secret");
    }

    #[tokio::test]
    async fn set_overwrites_existing_secret() {
        let store = mock_store();

        store
            .set(&SecretKey::Setting(SettingId::PlaidSandboxSecret), &Secret::new("old"))
            .await
            .unwrap();
        store
            .set(&SecretKey::Setting(SettingId::PlaidSandboxSecret), &Secret::new("new"))
            .await
            .unwrap();
        let secret = store
            .get(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(secret.expose(), "new");
    }

    #[tokio::test]
    async fn delete_reports_whether_secret_existed() {
        let store = mock_store();

        assert!(!store
            .delete(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap());

        store
            .set(
                &SecretKey::Setting(SettingId::PlaidSandboxSecret),
                &Secret::new("value"),
            )
            .await
            .unwrap();

        assert!(store
            .delete(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap());
        assert!(store
            .get(&SecretKey::Setting(SettingId::PlaidSandboxSecret))
            .await
            .unwrap()
            .is_none());
    }
}
