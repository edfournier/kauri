mod keyring;

pub use keyring::KeyringSecretStore;

use std::borrow::Cow;
use std::fmt;

use async_trait::async_trait;

use crate::error::AppResult;
use crate::models::SettingId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SecretKey {
    Setting(SettingId),
    PlaidAccessToken { connection_id: String },
}

impl SecretKey {
    pub fn plaid_access_token(connection_id: impl Into<String>) -> Self {
        Self::PlaidAccessToken {
            connection_id: connection_id.into(),
        }
    }

    pub fn name(&self) -> Cow<'static, str> {
        match self {
            Self::Setting(id) => Cow::Owned(format!("setting:{}", id.name())),
            Self::PlaidAccessToken { connection_id } => Cow::Owned(format!("plaid-access-token:{connection_id}")),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret([redacted])")
    }
}

#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn get(&self, key: &SecretKey) -> AppResult<Option<Secret>>;
    async fn set(&self, key: &SecretKey, secret: &Secret) -> AppResult<()>;
    async fn delete(&self, key: &SecretKey) -> AppResult<bool>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_debug_is_redacted() {
        let secret = Secret::new("sandbox-secret");

        assert_eq!(format!("{secret:?}"), "Secret([redacted])");
    }

    #[test]
    fn access_tokens_are_named_per_connection() {
        let first = SecretKey::plaid_access_token("connection-1");
        let second = SecretKey::plaid_access_token("connection-2");

        assert_eq!(first.name(), "plaid-access-token:connection-1");
        assert_ne!(first.name(), second.name());
    }

    #[test]
    fn settings_are_named_after_their_id() {
        let key = SecretKey::Setting(SettingId::PlaidSandboxSecret);

        assert_eq!(key.name(), "setting:plaid.sandbox_secret");
    }
}
