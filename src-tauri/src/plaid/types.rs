use serde::{Deserialize, Deserializer, Serialize};

use crate::secrets::Secret;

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
    pub products: Vec<PlaidProduct>,
    pub transactions_days_requested: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinkToken {
    pub link_token: String,
    pub expiration: String,
}

#[derive(Debug)]
pub struct PublicTokenExchange {
    pub access_token: Secret,
    pub item_id: String,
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
    #[serde(rename = "available", default, deserialize_with = "optional_cents")]
    pub available_cents: Option<i64>,
    #[serde(rename = "current", default, deserialize_with = "optional_cents")]
    pub current_cents: Option<i64>,
    #[serde(rename = "limit", default, deserialize_with = "optional_cents")]
    pub limit_cents: Option<i64>,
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

fn optional_cents<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i64>, D::Error> {
    Option::<f64>::deserialize(deserializer).map(|dollars| dollars.map(dollars_to_cents))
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
        let status: TransactionsUpdateStatus =
            serde_json::from_str("\"TRANSACTIONS_UPDATE_STATUS_UNKNOWN\"").unwrap();
        let future: TransactionsUpdateStatus = serde_json::from_str("\"SOMETHING_NEW\"").unwrap();

        assert_eq!(status, TransactionsUpdateStatus::Unknown);
        assert_eq!(future, TransactionsUpdateStatus::Unknown);
    }
}
