mod sqlite;

pub use sqlite::SqliteStore;

use async_trait::async_trait;

use crate::error::AppResult;
use crate::models::{
    BankConnection, BudgetCategory, CategoryKind, FinanceTransaction, MonthlyPlan, TransactionQuery,
};

#[async_trait]
pub trait BankConnectionStore: Send + Sync {
    async fn list_bank_connections(&self) -> AppResult<Vec<BankConnection>>;
    async fn find_bank_connection(&self, id: &str) -> AppResult<Option<BankConnection>>;
    async fn insert_bank_connection(&self, connection: &BankConnection) -> AppResult<()>;
    async fn delete_bank_connection(&self, id: &str) -> AppResult<bool>;
}

#[async_trait]
pub trait CategoryStore: Send + Sync {
    async fn list_categories(&self) -> AppResult<Vec<BudgetCategory>>;
    async fn find_category(&self, id: &str) -> AppResult<Option<BudgetCategory>>;
    async fn find_category_by_name(
        &self,
        kind: CategoryKind,
        name: &str,
    ) -> AppResult<Option<BudgetCategory>>;
    async fn insert_category(&self, category: &BudgetCategory) -> AppResult<()>;
    async fn rename_category(&self, id: &str, name: &str) -> AppResult<()>;
    async fn delete_category(&self, id: &str) -> AppResult<bool>;
}

#[async_trait]
pub trait PlanStore: Send + Sync {
    async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan>;
    async fn set_category_plan(
        &self,
        month: &str,
        category_id: &str,
        amount_cents: i64,
    ) -> AppResult<()>;
}

#[async_trait]
pub trait TransactionStore: Send + Sync {
    async fn list_transactions(
        &self,
        query: &TransactionQuery,
    ) -> AppResult<Vec<FinanceTransaction>>;
    async fn list_transactions_for_year(&self, year: i32) -> AppResult<Vec<FinanceTransaction>>;
    async fn find_transaction(&self, id: &str) -> AppResult<Option<FinanceTransaction>>;
    async fn insert_transaction(&self, transaction: &FinanceTransaction) -> AppResult<()>;
    async fn set_transaction_category(
        &self,
        id: &str,
        category_id: Option<&str>,
    ) -> AppResult<Option<FinanceTransaction>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingKey {
    PlaidEnvironment,
}

impl SettingKey {
    pub fn name(self) -> &'static str {
        match self {
            Self::PlaidEnvironment => "plaid.environment",
        }
    }
}

#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn get_setting(&self, key: SettingKey) -> AppResult<Option<String>>;
    async fn set_setting(&self, key: SettingKey, value: &str) -> AppResult<()>;
    async fn delete_setting(&self, key: SettingKey) -> AppResult<bool>;
}
