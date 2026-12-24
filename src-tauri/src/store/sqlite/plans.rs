use std::collections::BTreeMap;

use async_trait::async_trait;
use sqlx::FromRow;

use super::SqliteStore;
use crate::store::PlanStore;
use crate::{AppResult, MonthlyPlan};

const UPSERT_PLAN_SQL: &str = "INSERT INTO category_plans (month, category_id, amount_cents) VALUES (?1, ?2, ?3)
     ON CONFLICT (month, category_id) DO UPDATE SET amount_cents = excluded.amount_cents";

#[derive(FromRow)]
struct CategoryPlanRow {
    category_id: String,
    amount_cents: i64,
}

#[async_trait]
impl PlanStore for SqliteStore {
    async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan> {
        let category_cents = sqlx::query_as::<_, CategoryPlanRow>(
            "SELECT category_id, amount_cents FROM category_plans WHERE month = ?1",
        )
        .bind(month)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| (row.category_id, row.amount_cents))
        .collect::<BTreeMap<_, _>>();

        Ok(MonthlyPlan {
            month: month.to_string(),
            category_cents,
        })
    }

    async fn set_category_plan(&self, month: &str, category_id: &str, amount_cents: i64) -> AppResult<()> {
        sqlx::query(UPSERT_PLAN_SQL)
            .bind(month)
            .bind(category_id)
            .bind(amount_cents)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn set_category_plans(&self, plan: &MonthlyPlan) -> AppResult<()> {
        let mut transaction = self.pool.begin().await?;

        for (category_id, amount_cents) in &plan.category_cents {
            sqlx::query(UPSERT_PLAN_SQL)
                .bind(&plan.month)
                .bind(category_id)
                .bind(amount_cents)
                .execute(&mut *transaction)
                .await?;
        }

        transaction.commit().await?;
        Ok(())
    }

    async fn latest_planned_month(&self, before: &str) -> AppResult<Option<String>> {
        let month = sqlx::query_scalar::<_, Option<String>>(
            "SELECT MAX(month) FROM category_plans WHERE month < ?1 AND amount_cents > 0",
        )
        .bind(before)
        .fetch_one(&self.pool)
        .await?;
        Ok(month)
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
        store.set_category_plan("2026-12", "rent", 150_000).await.unwrap();

        store.delete_category("rent").await.unwrap();

        let plan = store.get_monthly_plan("2026-12").await.unwrap();
        assert!(plan.category_cents.is_empty());
    }

    #[tokio::test]
    async fn sets_a_months_plans_together_or_not_at_all() {
        let store = store_with_rent().await;
        store.set_category_plan("2026-12", "rent", 100).await.unwrap();

        let plan = MonthlyPlan {
            month: "2026-12".into(),
            category_cents: BTreeMap::from([("missing".into(), 300), ("rent".into(), 200)]),
        };
        assert!(store.set_category_plans(&plan).await.is_err());
        let december = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents, BTreeMap::from([("rent".into(), 100)]));

        let plan = MonthlyPlan {
            month: "2026-12".into(),
            category_cents: BTreeMap::from([("rent".into(), 200)]),
        };
        store.set_category_plans(&plan).await.unwrap();
        let december = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents, BTreeMap::from([("rent".into(), 200)]));
    }

    #[tokio::test]
    async fn finds_the_latest_earlier_month_with_a_planned_amount() {
        let store = store_with_rent().await;
        assert_eq!(store.latest_planned_month("2026-12").await.unwrap(), None);

        store.set_category_plan("2026-08", "rent", 100).await.unwrap();
        store.set_category_plan("2026-10", "rent", 0).await.unwrap();
        store.set_category_plan("2026-12", "rent", 100).await.unwrap();

        assert_eq!(
            store.latest_planned_month("2026-12").await.unwrap().as_deref(),
            Some("2026-08")
        );
        assert_eq!(
            store.latest_planned_month("2027-01").await.unwrap().as_deref(),
            Some("2026-12")
        );
        assert_eq!(store.latest_planned_month("2026-08").await.unwrap(), None);
    }

    #[tokio::test]
    async fn stores_and_overwrites_plans_per_month() {
        let store = store_with_rent().await;
        store.set_category_plan("2026-11", "rent", 100).await.unwrap();
        store.set_category_plan("2026-11", "rent", 200).await.unwrap();
        store.set_category_plan("2026-12", "rent", 300).await.unwrap();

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
