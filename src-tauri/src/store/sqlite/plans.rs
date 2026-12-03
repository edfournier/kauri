use std::collections::BTreeMap;

use async_trait::async_trait;

use super::SqliteStore;
use crate::store::PlanStore;
use crate::{AppResult, MonthlyPlan};

#[async_trait]
impl PlanStore for SqliteStore {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::CategoryStore;
    use crate::BudgetCategory;

    async fn store_with_rent() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let rent = BudgetCategory {
            id: "rent".into(),
            name: "Rent".into(),
        };
        store.insert_category(&rent).await.unwrap();
        store
    }

    #[tokio::test]
    async fn deleting_a_category_removes_its_plans() {
        let store = store_with_rent().await;
        store
            .set_category_plan("2026-12", "rent", 150_000)
            .await
            .unwrap();
        store.set_income_plan("2026-12", 400_000).await.unwrap();

        store.delete_category("rent").await.unwrap();

        let plan = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(plan.income_cents, 400_000);
        assert!(plan.category_cents.is_empty());
    }

    #[tokio::test]
    async fn stores_and_overwrites_plans_per_month() {
        let store = store_with_rent().await;
        store
            .set_category_plan("2026-11", "rent", 100)
            .await
            .unwrap();
        store
            .set_category_plan("2026-11", "rent", 200)
            .await
            .unwrap();
        store
            .set_category_plan("2026-12", "rent", 300)
            .await
            .unwrap();

        let november = store.get_monthly_plan("2026-11").await.unwrap();
        assert_eq!(november.category_cents.get("rent"), Some(&200));
        let december = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents.get("rent"), Some(&300));
        assert_eq!(
            store
                .get_monthly_plan("2027-01")
                .await
                .unwrap()
                .income_cents,
            0
        );
    }
}
