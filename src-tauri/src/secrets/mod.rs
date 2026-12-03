mod keyring;

pub use keyring::SecretStore;

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKey {
    PlaidSecret,
}

impl SecretKey {
    pub fn name(self) -> &'static str {
        match self {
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
