use std::collections::HashMap;

use async_trait::async_trait;

use super::{Secret, SecretKey, SecretStore};
use crate::error::{AppError, AppResult};

pub struct EnvSecretStore {
    values: HashMap<SecretKey, String>,
}

impl EnvSecretStore {
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let values = SecretKey::ALL
            .into_iter()
            .filter_map(|key| {
                let value = lookup(env_var(key))?;
                (!value.trim().is_empty()).then_some((key, value))
            })
            .collect();

        Self { values }
    }
}

fn env_var(key: SecretKey) -> &'static str {
    match key {
        SecretKey::PlaidClientId => "KAURI_PLAID_CLIENT_ID",
        SecretKey::PlaidSecret => "KAURI_PLAID_SECRET",
    }
}

fn read_only() -> AppError {
    AppError::new("This setting is configured on the server and can't be changed here.")
}

#[async_trait]
impl SecretStore for EnvSecretStore {
    async fn get(&self, key: SecretKey) -> AppResult<Option<Secret>> {
        Ok(self.values.get(&key).map(Secret::new))
    }

    async fn set(&self, _key: SecretKey, _secret: &Secret) -> AppResult<()> {
        Err(read_only())
    }

    async fn delete(&self, _key: SecretKey) -> AppResult<bool> {
        Err(read_only())
    }

    fn is_writable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(vars: &[(&str, &str)]) -> EnvSecretStore {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();

        EnvSecretStore::from_lookup(|name| vars.get(name).cloned())
    }

    #[tokio::test]
    async fn reads_configured_variables() {
        let store = store(&[
            ("KAURI_PLAID_CLIENT_ID", "client-id"),
            ("KAURI_PLAID_SECRET", "sandbox-secret"),
        ]);

        let client_id = store.get(SecretKey::PlaidClientId).await.unwrap().unwrap();
        let secret = store.get(SecretKey::PlaidSecret).await.unwrap().unwrap();

        assert_eq!(client_id.expose(), "client-id");
        assert_eq!(secret.expose(), "sandbox-secret");
    }

    #[tokio::test]
    async fn missing_or_blank_variables_read_as_none() {
        let store = store(&[("KAURI_PLAID_SECRET", "  ")]);

        assert!(store.get(SecretKey::PlaidClientId).await.unwrap().is_none());
        assert!(store.get(SecretKey::PlaidSecret).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn writes_are_rejected() {
        let store = store(&[("KAURI_PLAID_SECRET", "sandbox-secret")]);

        assert!(!store.is_writable());
        assert!(store
            .set(SecretKey::PlaidSecret, &Secret::new("other"))
            .await
            .is_err());
        assert!(store.delete(SecretKey::PlaidSecret).await.is_err());

        let secret = store.get(SecretKey::PlaidSecret).await.unwrap().unwrap();
        assert_eq!(secret.expose(), "sandbox-secret");
    }
}
