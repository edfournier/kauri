mod env;
mod keyring;

pub use env::EnvSecretStore;
pub use keyring::KeyringSecretStore;

use std::fmt;

use async_trait::async_trait;

use crate::error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretKey {
    PlaidClientId,
    PlaidSecret,
}

impl SecretKey {
    pub const ALL: [SecretKey; 2] = [Self::PlaidClientId, Self::PlaidSecret];

    pub fn name(self) -> &'static str {
        match self {
            Self::PlaidClientId => "plaid-client-id",
            Self::PlaidSecret => "plaid-secret",
        }
    }
}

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
    async fn get(&self, key: SecretKey) -> AppResult<Option<Secret>>;

    async fn set(&self, key: SecretKey, secret: &Secret) -> AppResult<()>;

    async fn delete(&self, key: SecretKey) -> AppResult<bool>;

    fn is_writable(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_debug_is_redacted() {
        let secret = Secret::new("sandbox-secret");

        assert_eq!(format!("{secret:?}"), "Secret([redacted])");
    }
}
