mod budget;
mod transactions;

use std::collections::BTreeMap;
use std::path::Path;

use async_trait::async_trait;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;

use crate::{
    AppResult, BudgetCategory, FinanceTransaction, MonthlyPlan, Store, TransactionKind,
    TransactionQuery, TransactionSource,
};
use budget::{category, CategoryRow};
use transactions::{transaction, TransactionRow, GET_SQL, LIST_MONTH_SQL, LIST_YEAR_SQL};

pub struct SqliteStore {
    pool: SqlitePool,
}

impl SqliteStore {
    pub async fn open(path: &Path) -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        Self::connect(SqlitePoolOptions::new(), options).await
    }

    #[cfg(test)]
    pub async fn open_in_memory() -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .in_memory(true)
            .foreign_keys(true);
        let pool_options = SqlitePoolOptions::new()
            .max_connections(1)
            .min_connections(1)
            .idle_timeout(None)
            .max_lifetime(None);
        Self::connect(pool_options, options).await
    }

    async fn connect(
        pool_options: SqlitePoolOptions,
        options: SqliteConnectOptions,
    ) -> AppResult<Self> {
        let pool = pool_options.connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }
}

#[async_trait]
impl Store for SqliteStore {
    async fn list_categories(&self) -> AppResult<Vec<BudgetCategory>> {
        let rows =
            sqlx::query_as::<_, CategoryRow>("SELECT id, name FROM categories ORDER BY rowid")
                .fetch_all(&self.pool)
                .await?;
        Ok(rows.into_iter().map(category).collect())
    }

    async fn find_category(&self, id: &str) -> AppResult<Option<BudgetCategory>> {
        let row = sqlx::query_as::<_, CategoryRow>("SELECT id, name FROM categories WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(category))
    }

    async fn find_category_by_name(&self, name: &str) -> AppResult<Option<BudgetCategory>> {
        let row =
            sqlx::query_as::<_, CategoryRow>("SELECT id, name FROM categories WHERE name = ?1")
                .bind(name)
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.map(category))
    }

    async fn insert_category(&self, category: &BudgetCategory) -> AppResult<()> {
        sqlx::query("INSERT INTO categories (id, name) VALUES (?1, ?2)")
            .bind(&category.id)
            .bind(&category.name)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn rename_category(&self, id: &str, name: &str) -> AppResult<()> {
        sqlx::query("UPDATE categories SET name = ?1 WHERE id = ?2")
            .bind(name)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_category(&self, id: &str) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM categories WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan> {
        let income_cents = sqlx::query_scalar::<_, i64>(
            "SELECT amount_cents FROM monthly_income_plans WHERE month = ?1",
        )
        .bind(month)
        .fetch_optional(&self.pool)
        .await?
        .unwrap_or(0);

        let category_cents = sqlx::query_as::<_, (String, i64)>(
            "SELECT category_id, amount_cents FROM category_plans WHERE month = ?1",
        )
        .bind(month)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .collect::<BTreeMap<_, _>>();

        Ok(MonthlyPlan {
            month: month.to_string(),
            income_cents,
            category_cents,
        })
    }

    async fn set_income_plan(&self, month: &str, amount_cents: i64) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO monthly_income_plans (month, amount_cents) VALUES (?1, ?2)
             ON CONFLICT (month) DO UPDATE SET amount_cents = excluded.amount_cents",
        )
        .bind(month)
        .bind(amount_cents)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn set_category_plan(
        &self,
        month: &str,
        category_id: &str,
        amount_cents: i64,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO category_plans (month, category_id, amount_cents) VALUES (?1, ?2, ?3)
             ON CONFLICT (month, category_id) DO UPDATE SET amount_cents = excluded.amount_cents",
        )
        .bind(month)
        .bind(category_id)
        .bind(amount_cents)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn list_transactions(
        &self,
        query: &TransactionQuery,
    ) -> AppResult<Vec<FinanceTransaction>> {
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_MONTH_SQL)
            .bind(&query.month)
            .bind(query.kind.map(TransactionKind::as_str))
            .bind(query.source.map(TransactionSource::as_str))
            .bind(query.category_id.as_deref())
            .bind(query.query.trim())
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }

    async fn list_transactions_for_year(&self, year: i32) -> AppResult<Vec<FinanceTransaction>> {
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_YEAR_SQL)
            .bind(format!("{year}-"))
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }

    async fn insert_transaction(&self, transaction: &FinanceTransaction) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO transactions
                (id, date, description, merchant, amount_cents, kind, status, category_id, category_hint, account_label, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&transaction.id)
        .bind(&transaction.date)
        .bind(&transaction.description)
        .bind(&transaction.merchant)
        .bind(transaction.amount_cents)
        .bind(transaction.kind.as_str())
        .bind(transaction.status.as_str())
        .bind(&transaction.category_id)
        .bind(&transaction.category_hint)
        .bind(&transaction.account_label)
        .bind(transaction.source.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn set_transaction_category(
        &self,
        id: &str,
        category_id: Option<&str>,
    ) -> AppResult<Option<FinanceTransaction>> {
        let updated = sqlx::query("UPDATE transactions SET category_id = ?1 WHERE id = ?2")
            .bind(category_id)
            .bind(id)
            .execute(&self.pool)
            .await?;

        if updated.rows_affected() == 0 {
            return Ok(None);
        }

        let row = sqlx::query_as::<_, TransactionRow>(GET_SQL)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.map(transaction).transpose()
    }
}
