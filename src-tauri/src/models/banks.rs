use serde::{Deserialize, Serialize};
use specta::Type;

use super::{text_enum, PlaidEnvironment};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BankConnectionStatus {
    Connected,
    ReconnectRequired,
}

text_enum!(BankConnectionStatus {
    Connected => "connected",
    ReconnectRequired => "reconnect_required",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum BankAccountType {
    Depository,
    Credit,
    Loan,
    Investment,
    Other,
}

text_enum!(BankAccountType {
    Depository => "depository",
    Credit => "credit",
    Loan => "loan",
    Investment => "investment",
    Other => "other",
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankConnection {
    pub id: String,
    pub plaid_item_id: String,
    pub environment: PlaidEnvironment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub institution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub institution_name: Option<String>,
    pub status: BankConnectionStatus,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<String>,
    pub accounts: Vec<BankAccount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankAccount {
    pub id: String,
    pub connection_id: String,
    pub plaid_account_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    pub account_type: BankAccountType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_balance_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_balance_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iso_currency_code: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankDisconnection {
    pub removed_from_plaid: bool,
}
