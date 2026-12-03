mod sqlite;

pub use sqlite::SqliteStore;

use std::future::Future;

use crate::error::AppResult;
use crate::models::{BudgetCategory, FinanceTransaction, MonthlyPlan, TransactionQuery};

pub trait Store: Send + Sync + 'static {
    fn list_categories(&self) -> impl Future<Output = AppResult<Vec<BudgetCategory>>> + Send;

    fn find_category(
        &self,
        id: &str,
    ) -> impl Future<Output = AppResult<Option<BudgetCategory>>> + Send;

    fn find_category_by_name(
        &self,
        name: &str,
    ) -> impl Future<Output = AppResult<Option<BudgetCategory>>> + Send;

    fn insert_category(
        &self,
        category: &BudgetCategory,
    ) -> impl Future<Output = AppResult<()>> + Send;

    fn rename_category(&self, id: &str, name: &str) -> impl Future<Output = AppResult<()>> + Send;

    fn delete_category(&self, id: &str) -> impl Future<Output = AppResult<bool>> + Send;

    fn get_monthly_plan(&self, month: &str) -> impl Future<Output = AppResult<MonthlyPlan>> + Send;

    fn set_income_plan(
        &self,
        month: &str,
        amount_cents: i64,
    ) -> impl Future<Output = AppResult<()>> + Send;

    fn set_category_plan(
        &self,
        month: &str,
        category_id: &str,
        amount_cents: i64,
    ) -> impl Future<Output = AppResult<()>> + Send;

    fn list_transactions(
        &self,
        query: &TransactionQuery,
    ) -> impl Future<Output = AppResult<Vec<FinanceTransaction>>> + Send;

    fn list_transactions_for_year(
        &self,
        year: i32,
    ) -> impl Future<Output = AppResult<Vec<FinanceTransaction>>> + Send;

    fn insert_transaction(
        &self,
        transaction: &FinanceTransaction,
    ) -> impl Future<Output = AppResult<()>> + Send;

    fn set_transaction_category(
        &self,
        id: &str,
        category_id: Option<&str>,
    ) -> impl Future<Output = AppResult<Option<FinanceTransaction>>> + Send;
}
