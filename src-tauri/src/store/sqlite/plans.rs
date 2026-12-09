use std::collections::BTreeMap;

use async_trait::async_trait;

use super::SqliteStore;
use crate::store::PlanStore;
use crate::{AppResult, MonthlyPlan};

#[async_trait]
impl PlanStore for SqliteStore {
    async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan> {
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
            category_cents,
        })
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
    use crate::{BudgetCategory, CategoryKind};

    async fn store_with_rent() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let rent = BudgetCategory {
            id: "rent".into(),
            name: "Rent".into(),
            kind: CategoryKind::Expense,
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

        store.delete_category("rent").await.unwrap();

        let plan = store.get_monthly_plan("2026-12").await.unwrap();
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
        assert!(store
            .get_monthly_plan("2027-01")
            .await
            .unwrap()
            .category_cents
            .is_empty());
    }
}
