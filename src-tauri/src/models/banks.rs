use serde::{Deserialize, Serialize};
use specta::Type;

use super::{text_enum, AccountType, PlaidEnvironment, PlaidLinkSuccess, PlaidLinkToken};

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
#[serde(rename_all = "camelCase")]
pub enum BankProviderKind {
    Plaid,
}

text_enum!(BankProviderKind {
    Plaid => "plaid",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BankProvider {
    Plaid { environment: PlaidEnvironment },
}

impl BankProvider {
    pub fn kind(self) -> BankProviderKind {
        match self {
            Self::Plaid { .. } => BankProviderKind::Plaid,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "provider", content = "link", rename_all = "camelCase")]
pub enum BankLinkStart {
    Plaid(PlaidLinkToken),
}

#[derive(Clone, Deserialize, Type)]
#[serde(tag = "provider", content = "link", rename_all = "camelCase")]
pub enum BankLinkResult {
    Plaid(PlaidLinkSuccess),
}

impl BankLinkResult {
    pub fn kind(&self) -> BankProviderKind {
        match self {
            Self::Plaid(_) => BankProviderKind::Plaid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BankAccountKind {
    Checking,
    Savings,
    CreditCard,
    Loan,
    Investment,
    Other,
}

text_enum!(BankAccountKind {
    Checking => "checking",
    Savings => "savings",
    CreditCard => "credit_card",
    Loan => "loan",
    Investment => "investment",
    Other => "other",
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankConnection {
    pub id: String,
    pub provider: BankProvider,
    pub external_id: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    pub external_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    pub kind: BankAccountKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iso_currency_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_from: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankDisconnection {
    pub removed_from_provider: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankSyncResult {
    pub banks: u32,
    pub added: u32,
    pub updated: u32,
    pub matched: u32,
    pub removed: u32,
    pub failures: Vec<BankSyncFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankSyncFailure {
    pub connection_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub institution_name: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountChanges {
    pub add: Vec<BankAccountChoice>,
    pub unlink: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountChoice {
    pub bank_account_id: String,
    pub target: BankAccountTarget,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BankAccountTarget {
    New(NewAccountFromBank),
    Existing(ExistingAccountForBank),
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NewAccountFromBank {
    pub account_type: AccountType,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExistingAccountForBank {
    pub account_id: String,
}
