mod sqlite;

pub use sqlite::SqliteStore;

use async_trait::async_trait;

use crate::error::AppResult;
use crate::models::{
    Account, BankAccount, BankConnection, BankConnectionStatus, BudgetCategory, CategoryKind, FinanceTransaction,
    MonthlyPlan, SettingId, TransactionOwnership, TransactionQuery, TransactionSource, TransactionStatus,
};

#[async_trait]
pub trait AccountStore: Send + Sync {
    async fn list_accounts(&self) -> AppResult<Vec<Account>>;
    async fn find_account(&self, id: &str) -> AppResult<Option<Account>>;
    async fn find_accounts_by_name(&self, name: &str) -> AppResult<Vec<Account>>;
    async fn insert_account(&self, account: &Account) -> AppResult<()>;
    async fn update_account(&self, account: &Account) -> AppResult<bool>;
    async fn delete_account(&self, id: &str) -> AppResult<bool>;
}

#[async_trait]
pub trait BankConnectionStore: Send + Sync {
    async fn list_bank_connections(&self) -> AppResult<Vec<BankConnection>>;
    async fn find_bank_connection(&self, id: &str) -> AppResult<Option<BankConnection>>;
    async fn insert_bank_connection(&self, connection: &BankConnection) -> AppResult<()>;
    async fn insert_bank_accounts(&self, accounts: &[BankAccount]) -> AppResult<()>;
    async fn update_bank_links(&self, update: &BankLinkUpdate) -> AppResult<()>;
    async fn find_sync_cursor(&self, connection_id: &str) -> AppResult<Option<String>>;
    async fn begin_bank_sync(&self) -> AppResult<Box<dyn BankSyncTransaction>>;
    async fn set_bank_connection_status(&self, id: &str, status: BankConnectionStatus) -> AppResult<()>;
    async fn delete_bank_connection(&self, id: &str) -> AppResult<bool>;
}

#[async_trait]
pub trait BankSyncTransaction: Send {
    async fn find_bank_connection(&mut self, id: &str) -> AppResult<Option<BankConnection>>;
    async fn find_sync_cursor(&mut self, connection_id: &str) -> AppResult<Option<String>>;
    async fn list_imported_transactions(&mut self, connection_id: &str) -> AppResult<Vec<StoredImport>>;
    async fn list_match_candidates(&mut self, account_id: &str, from: &str) -> AppResult<Vec<MatchCandidate>>;
    async fn apply_bank_sync(&mut self, update: &BankSyncUpdate) -> AppResult<()>;
    async fn commit(self: Box<Self>) -> AppResult<()>;
}

#[derive(Debug, Clone, Default)]
pub struct BankLinkUpdate {
    pub new_accounts: Vec<Account>,
    pub renamed_accounts: Vec<AccountRename>,
    pub links: Vec<BankAccountLinks>,
    pub clear_sync_cursor: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AccountRename {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct BankAccountLinks {
    pub bank_account_id: String,
    pub expected_account_id: Option<String>,
    pub account_id: Option<String>,
    pub import_from: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BankSyncUpdate {
    pub connection_id: String,
    pub expected_cursor: Option<String>,
    pub cursor: String,
    pub synced_at: String,
    pub status: BankConnectionStatus,
    pub inserts: Vec<ImportedTransaction>,
    pub updates: Vec<ImportedTransaction>,
    pub links: Vec<ImportedTransaction>,
    pub unlinks: Vec<String>,
    pub deletes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchCandidate {
    pub id: String,
    pub date: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedTransaction {
    pub id: String,
    pub account_id: String,
    pub bank_account_id: String,
    pub external_id: String,
    pub date: String,
    pub description: String,
    pub merchant: Option<String>,
    pub amount_cents: i64,
    pub status: TransactionStatus,
    pub source: TransactionSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredImport {
    pub transaction: ImportedTransaction,
    pub ownership: TransactionOwnership,
}

#[async_trait]
pub trait CategoryStore: Send + Sync {
    async fn list_categories(&self) -> AppResult<Vec<BudgetCategory>>;
    async fn find_category(&self, id: &str) -> AppResult<Option<BudgetCategory>>;
    async fn find_category_by_name(&self, kind: CategoryKind, name: &str) -> AppResult<Option<BudgetCategory>>;
    async fn insert_category(&self, category: &BudgetCategory) -> AppResult<()>;
    async fn rename_category(&self, id: &str, name: &str) -> AppResult<()>;
    async fn delete_category(&self, id: &str) -> AppResult<bool>;
}

#[async_trait]
pub trait PlanStore: Send + Sync {
    async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan>;
    async fn set_category_plan(&self, month: &str, category_id: &str, amount_cents: i64) -> AppResult<()>;
    async fn set_category_plans(&self, plan: &MonthlyPlan) -> AppResult<()>;
    async fn latest_planned_month(&self, before: &str) -> AppResult<Option<String>>;
}

#[async_trait]
pub trait TransactionStore: Send + Sync {
    async fn list_transactions(&self, query: &TransactionQuery) -> AppResult<Vec<FinanceTransaction>>;
    async fn find_transaction(&self, id: &str) -> AppResult<Option<FinanceTransaction>>;
    async fn newest_transaction_date(&self, account_id: &str, on_or_before: &str) -> AppResult<Option<String>>;
    async fn insert_transaction(&self, transaction: &FinanceTransaction) -> AppResult<()>;
    async fn set_transaction_classification(
        &self,
        id: &str,
        category_id: Option<&str>,
        transfer: bool,
    ) -> AppResult<Option<FinanceTransaction>>;
    async fn list_transfer_candidates(&self, account_id: &str, amount_cents: i64)
        -> AppResult<Vec<FinanceTransaction>>;
    async fn link_transfer(&self, id: &str, counterpart_id: &str) -> AppResult<bool>;
    async fn unlink_transfer(&self, id: &str) -> AppResult<bool>;
    async fn update_transaction(&self, transaction: &FinanceTransaction, keep_link: bool) -> AppResult<bool>;
    async fn delete_transaction(&self, id: &str) -> AppResult<bool>;
}

pub struct SettingWrite<'a> {
    pub id: SettingId,
    pub value: Option<&'a str>,
}

#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn get_setting(&self, id: SettingId) -> AppResult<Option<String>>;
    async fn write_settings(&self, writes: &[SettingWrite<'_>]) -> AppResult<()>;
}
