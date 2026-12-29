use std::fmt;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};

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
    async fn get_link_sessions(
        &self,
        credentials: &PlaidCredentials,
        link_token: &Secret,
    ) -> PlaidResult<Vec<LinkSession>>;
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
    async fn get_item(&self, credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<PlaidItem>;
    async fn sync_transactions(
        &self,
        credentials: &PlaidCredentials,
        access_token: &Secret,
        cursor: Option<&str>,
    ) -> PlaidResult<TransactionsSyncPage>;
    async fn remove_item(&self, credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaidProduct {
    Transactions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTokenRequest {
    pub client_name: String,
    pub client_user_id: String,
    pub language: String,
    pub country_codes: Vec<String>,
    pub purpose: LinkPurpose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkPurpose {
    AddItem {
        products: Vec<PlaidProduct>,
        transactions_days_requested: u16,
    },
    RepairItem {
        access_token: Secret,
    },
}

#[derive(Debug)]
pub struct LinkToken {
    pub link_token: Secret,
    pub expiration: DateTime<Utc>,
    pub hosted_link_url: String,
}

#[derive(Debug)]
pub struct LinkSession {
    pub ended: bool,
    pub exited: bool,
    pub error: Option<String>,
    pub added_item: Option<LinkAddedItem>,
}

#[derive(Debug)]
pub struct LinkAddedItem {
    pub public_token: Secret,
    pub institution_id: Option<String>,
    pub institution_name: Option<String>,
}

#[derive(Debug)]
pub struct PublicTokenExchange {
    pub access_token: Secret,
    pub item_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaidItem {
    pub error: Option<PlaidApiError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaidAccount {
    pub account_id: String,
    pub name: String,
    #[serde(default)]
    pub official_name: Option<String>,
    #[serde(default)]
    pub mask: Option<String>,
    #[serde(rename = "type")]
    pub account_type: String,
    #[serde(default)]
    pub subtype: Option<String>,
    pub balances: PlaidBalances,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaidBalances {
    #[serde(default)]
    pub iso_currency_code: Option<String>,
    #[serde(default)]
    pub unofficial_currency_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaidTransaction {
    pub transaction_id: String,
    pub account_id: String,
    #[serde(rename = "amount", deserialize_with = "cents")]
    pub amount_cents: i64,
    #[serde(default)]
    pub iso_currency_code: Option<String>,
    #[serde(default)]
    pub unofficial_currency_code: Option<String>,
    pub date: String,
    #[serde(default)]
    pub authorized_date: Option<String>,
    pub name: String,
    #[serde(default)]
    pub merchant_name: Option<String>,
    pub pending: bool,
    #[serde(default)]
    pub pending_transaction_id: Option<String>,
    #[serde(default)]
    pub payment_channel: Option<String>,
    #[serde(default)]
    pub personal_finance_category: Option<PersonalFinanceCategory>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PersonalFinanceCategory {
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub detailed: Option<String>,
    #[serde(default)]
    pub confidence_level: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemovedTransaction {
    pub transaction_id: String,
    pub account_id: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionsUpdateStatus {
    NotReady,
    InitialUpdateComplete,
    HistoricalUpdateComplete,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TransactionsSyncPage {
    pub added: Vec<PlaidTransaction>,
    pub modified: Vec<PlaidTransaction>,
    pub removed: Vec<RemovedTransaction>,
    pub next_cursor: String,
    pub has_more: bool,
    #[serde(default)]
    pub accounts: Vec<PlaidAccount>,
    #[serde(default)]
    pub transactions_update_status: TransactionsUpdateStatus,
}

fn dollars_to_cents(dollars: f64) -> i64 {
    (dollars * 100.0).round() as i64
}

fn cents<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    f64::deserialize(deserializer).map(dollars_to_cents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_plaid_amounts_to_cents_without_float_drift() {
        for (dollars, cents) in [(0.1, 10), (19.99, 1999), (-4.35, -435), (1234.56, 123456)] {
            assert_eq!(dollars_to_cents(dollars), cents, "{dollars}");
        }
    }

    #[test]
    fn unknown_update_status_falls_back() {
        let status: TransactionsUpdateStatus = serde_json::from_str("\"TRANSACTIONS_UPDATE_STATUS_UNKNOWN\"").unwrap();
        let future: TransactionsUpdateStatus = serde_json::from_str("\"SOMETHING_NEW\"").unwrap();

        assert_eq!(status, TransactionsUpdateStatus::Unknown);
        assert_eq!(future, TransactionsUpdateStatus::Unknown);
    }
}
