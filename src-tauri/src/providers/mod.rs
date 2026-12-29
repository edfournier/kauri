pub mod plaid;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::error::{AppError, AppResult};
use crate::models::{BankAccountKind, BankConnection, BankProvider, BankProviderKind, TransactionStatus};
use crate::secrets::Secret;

/// A sign-in the user finishes on the provider's own page, at `url`.
#[derive(Debug)]
pub struct StartedBankLink {
    pub provider: BankProvider,
    pub token: Secret,
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

impl StartedBankLink {
    pub fn has_expired(&self) -> bool {
        self.expires_at <= Utc::now()
    }
}

#[derive(Debug)]
pub enum BankLinkOutcome {
    Waiting,
    Canceled,
    Failed(String),
    Finished(FinishedBankLink),
}

#[derive(Debug)]
pub struct FinishedBankLink {
    pub provider: BankProvider,
    pub token: Secret,
    pub institution_id: Option<String>,
    pub institution_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedBank {
    pub provider: BankProvider,
    pub external_id: String,
    pub institution_id: Option<String>,
    pub institution_name: Option<String>,
    pub accounts: Vec<ReportedBankAccount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedBankAccount {
    pub external_id: String,
    pub name: String,
    pub official_name: Option<String>,
    pub mask: Option<String>,
    pub kind: BankAccountKind,
    pub iso_currency_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankTransaction {
    pub external_id: String,
    pub bank_account_external_id: String,
    pub date: String,
    pub description: String,
    pub merchant: Option<String>,
    pub amount_cents: i64,
    pub status: TransactionStatus,
    pub pending_external_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedBankTransaction {
    pub external_id: String,
    pub bank_account_external_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankChanges {
    pub added: Vec<BankTransaction>,
    pub modified: Vec<BankTransaction>,
    pub removed: Vec<RemovedBankTransaction>,
    pub cursor: String,
}

#[derive(Debug)]
pub enum BankSyncError {
    SignInNeeded,
    Failed(AppError),
}

impl From<AppError> for BankSyncError {
    fn from(error: AppError) -> Self {
        Self::Failed(error)
    }
}

#[async_trait]
pub trait BankProviderAdapter: Send + Sync {
    fn kind(&self) -> BankProviderKind;
    async fn start_link(&self, client_user_id: &str) -> AppResult<StartedBankLink>;
    async fn check_link(&self, link: &StartedBankLink) -> AppResult<BankLinkOutcome>;
    async fn complete_link(&self, connection_id: &str, link: &FinishedBankLink) -> AppResult<LinkedBank>;
    async fn discard(&self, connection_id: &str, bank: &LinkedBank);
    async fn fetch_changes(
        &self,
        connection: &BankConnection,
        cursor: Option<&str>,
    ) -> Result<BankChanges, BankSyncError>;
    async fn remove(&self, connection: &BankConnection) -> AppResult<bool>;
}
