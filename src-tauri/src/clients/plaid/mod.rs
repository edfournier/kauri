mod http;
mod types;

pub use http::HttpPlaidClient;
pub use types::{
    LinkToken, LinkTokenRequest, PersonalFinanceCategory, PlaidAccount, PlaidBalances, PlaidProduct, PlaidTransaction,
    PublicTokenExchange, RemovedTransaction, TransactionsSyncPage, TransactionsUpdateStatus,
};

use std::fmt;

use async_trait::async_trait;
use serde::Deserialize;

use crate::models::PlaidEnvironment;
use crate::secrets::Secret;

#[derive(Debug)]
pub struct PlaidCredentials {
    pub client_id: String,
    pub secret: Secret,
    pub environment: PlaidEnvironment,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaidApiError {
    pub error_type: String,
    pub error_code: String,
    pub error_message: String,
    #[serde(default)]
    pub display_message: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
}

#[derive(Debug)]
pub enum PlaidError {
    Api(PlaidApiError),
    Transport(String),
    UnexpectedResponse(String),
}

pub type PlaidResult<T> = Result<T, PlaidError>;

impl PlaidError {
    pub fn is_invalid_api_keys(&self) -> bool {
        self.has_code("INVALID_API_KEYS")
    }

    pub fn is_login_required(&self) -> bool {
        self.has_code("ITEM_LOGIN_REQUIRED")
    }

    pub fn is_sync_mutation(&self) -> bool {
        self.has_code("TRANSACTIONS_SYNC_MUTATION_DURING_PAGINATION")
    }

    fn has_code(&self, code: &str) -> bool {
        matches!(self, Self::Api(error) if error.error_code == code)
    }

    pub fn is_item_gone(&self) -> bool {
        matches!(
            self,
            Self::Api(error)
                if matches!(error.error_code.as_str(), "ITEM_NOT_FOUND" | "INVALID_ACCESS_TOKEN")
        )
    }
}

impl fmt::Display for PlaidError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api(error) => write!(
                formatter,
                "Plaid {} {}: {} (request {})",
                error.error_type,
                error.error_code,
                error.error_message,
                error.request_id.as_deref().unwrap_or("unknown")
            ),
            Self::Transport(message) => write!(formatter, "Plaid request failed: {message}"),
            Self::UnexpectedResponse(message) => {
                write!(formatter, "unexpected Plaid response: {message}")
            }
        }
    }
}

impl std::error::Error for PlaidError {}

#[async_trait]
pub trait PlaidApi: Send + Sync {
    async fn verify_credentials(&self, credentials: &PlaidCredentials, country_codes: &[String]) -> PlaidResult<()>;
    async fn create_link_token(
        &self,
        credentials: &PlaidCredentials,
        request: &LinkTokenRequest,
    ) -> PlaidResult<LinkToken>;
    async fn exchange_public_token(
        &self,
        credentials: &PlaidCredentials,
        public_token: &str,
    ) -> PlaidResult<PublicTokenExchange>;
    async fn get_accounts(
        &self,
        credentials: &PlaidCredentials,
        access_token: &Secret,
    ) -> PlaidResult<Vec<PlaidAccount>>;
    async fn sync_transactions(
        &self,
        credentials: &PlaidCredentials,
        access_token: &Secret,
        cursor: Option<&str>,
    ) -> PlaidResult<TransactionsSyncPage>;
    async fn remove_item(&self, credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<()>;
}
