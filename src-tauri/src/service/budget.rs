use std::sync::Arc;

use super::dates::validated_month;
use crate::error::{AppError, AppResult};
use crate::models::{BudgetCategory, BudgetCategoryUpdate, MonthlyPlan, NewBudgetCategory, MAX_SAFE_CENTS};
use crate::store::{CategoryStore, PlanStore};

pub struct BudgetService {
    categories: Arc<dyn CategoryStore>,
    plans: Arc<dyn PlanStore>,
}

fn validated_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new("Enter a category name."));
    }
    Ok(name)
}

fn validated_plan_amount(amount_cents: i64) -> AppResult<i64> {
    if !(0..=MAX_SAFE_CENTS).contains(&amount_cents) {
        return Err(AppError::new("Planned amounts must be zero or greater."));
    }
    Ok(amount_cents)
}

fn has_amounts(plan: &MonthlyPlan) -> bool {
    plan.category_cents.values().any(|amount_cents| *amount_cents > 0)
}

fn slug(name: &str) -> String {
    let mut slug = String::new();
    for character in name.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }

    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        "category".to_string()
    } else {
        slug.to_string()
    }
}

impl BudgetService {
    pub fn new(categories: Arc<dyn CategoryStore>, plans: Arc<dyn PlanStore>) -> Self {
        Self { categories, plans }
    }

    pub async fn list_categories(&self) -> AppResult<Vec<BudgetCategory>> {
        self.categories.list_categories().await
    }

    pub async fn create_category(&self, input: &NewBudgetCategory) -> AppResult<BudgetCategory> {
        let name = validated_name(&input.name)?;
        if self.categories.find_category_by_name(input.kind, name).await?.is_some() {
            return Err(AppError::new("That category already exists."));
        }

        let base_id = slug(name);
        let mut id = base_id.clone();
        let mut suffix = 2;
        while self.categories.find_category(&id).await?.is_some() {
            id = format!("{base_id}-{suffix}");
            suffix += 1;
        }

        let category = BudgetCategory {
            id,
            name: name.to_string(),
            kind: input.kind,
        };

        self.categories.insert_category(&category).await?;
        Ok(category)
    }

    pub async fn update_category(
        &self,
        category_id: &str,
        changes: &BudgetCategoryUpdate,
    ) -> AppResult<BudgetCategory> {
        let Some(category) = self.categories.find_category(category_id).await? else {
            return Err(AppError::new("Category not found."));
        };

        let name = validated_name(&changes.name)?;
        if let Some(existing) = self.categories.find_category_by_name(category.kind, name).await? {
            if existing.id != category_id {
                return Err(AppError::new("That category name is already in use."));
            }
        }

        self.categories.rename_category(category_id, name).await?;

        Ok(BudgetCategory {
            name: name.to_string(),
            ..category
        })
    }

    pub async fn delete_category(&self, category_id: &str) -> AppResult<()> {
        if !self.categories.delete_category(category_id).await? {
            return Err(AppError::new("Category not found."));
        }
        Ok(())
    }

    pub async fn get_monthly_plan(&self, month: &str) -> AppResult<MonthlyPlan> {
        validated_month(month)?;
        self.plans.get_monthly_plan(month).await
    }

    pub async fn set_category_plan(&self, month: &str, category_id: &str, amount_cents: i64) -> AppResult<()> {
        validated_month(month)?;

        if self.categories.find_category(category_id).await?.is_none() {
            return Err(AppError::new("Category not found."));
        }

        let amount_cents = validated_plan_amount(amount_cents)?;
        self.plans.set_category_plan(month, category_id, amount_cents).await
    }

    pub async fn latest_planned_month(&self, before: &str) -> AppResult<Option<String>> {
        validated_month(before)?;
        self.plans.latest_planned_month(before).await
    }

    pub async fn copy_monthly_plan(&self, from_month: &str, to_month: &str) -> AppResult<MonthlyPlan> {
        validated_month(from_month)?;
        validated_month(to_month)?;
        if from_month == to_month {
            return Err(AppError::new("Choose another month to copy from."));
        }

        let current = self.plans.get_monthly_plan(to_month).await?;
        if has_amounts(&current) {
            return Err(AppError::new("This month already has a plan."));
        }

        let source = self.plans.get_monthly_plan(from_month).await?;
        if !has_amounts(&source) {
            return Err(AppError::new("That month has no plan to copy."));
        }

        let plan = MonthlyPlan {
            month: to_month.to_string(),
            category_cents: source
                .category_cents
                .into_iter()
                .filter(|(_, amount_cents)| *amount_cents > 0)
                .collect(),
        };
        self.plans.set_category_plans(&plan).await?;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::models::CategoryKind;
    use crate::store::SqliteStore;

    async fn service() -> BudgetService {
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        BudgetService::new(store.clone(), store)
    }

    fn new_category(name: &str) -> NewBudgetCategory {
        NewBudgetCategory {
            name: name.into(),
            kind: CategoryKind::Expense,
        }
    }

    fn new_income_category(name: &str) -> NewBudgetCategory {
        NewBudgetCategory {
            name: name.into(),
            kind: CategoryKind::Income,
        }
    }

    #[tokio::test]
    async fn creates_trimmed_names_with_unique_slug_ids() {
        let service = service().await;

        let first = service.create_category(&new_category("  Pet Care! ")).await.unwrap();
        assert_eq!(first.id, "pet-care");
        assert_eq!(first.name, "Pet Care!");

        let second = service.create_category(&new_category("Pet-Care")).await.unwrap();
        assert_eq!(second.id, "pet-care-2");
    }

    #[tokio::test]
    async fn rejects_blank_and_duplicate_names() {
        let service = service().await;
        service.create_category(&new_category("Rent")).await.unwrap();

        assert!(service.create_category(&new_category("   ")).await.is_err());
        assert!(service.create_category(&new_category("rent")).await.is_err());
    }

    #[tokio::test]
    async fn names_are_unique_per_kind() {
        let service = service().await;
        let expense = service.create_category(&new_category("Other")).await.unwrap();

        let income = service.create_category(&new_income_category("other")).await.unwrap();

        assert_eq!(income.kind, CategoryKind::Income);
        assert_ne!(income.id, expense.id);
        assert!(service.create_category(&new_income_category("OTHER")).await.is_err());
    }

    #[tokio::test]
    async fn renames_only_to_available_names() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();
        service.create_category(&new_category("Gas")).await.unwrap();

        let renamed = service
            .update_category(&rent.id, &BudgetCategoryUpdate { name: "RENT".into() })
            .await
            .unwrap();
        assert_eq!(renamed.name, "RENT");
        assert_eq!(renamed.kind, CategoryKind::Expense);

        let taken = BudgetCategoryUpdate { name: "gas".into() };
        assert!(service.update_category(&rent.id, &taken).await.is_err());

        let missing = BudgetCategoryUpdate { name: "X".into() };
        assert!(service.update_category("nope", &missing).await.is_err());
    }

    #[tokio::test]
    async fn deleting_an_unknown_category_fails() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();

        service.delete_category(&rent.id).await.unwrap();
        assert!(service.delete_category(&rent.id).await.is_err());
    }

    #[tokio::test]
    async fn plans_income_and_expense_categories_alike() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();
        let salary = service.create_category(&new_income_category("Salary")).await.unwrap();

        service.set_category_plan("2026-12", &salary.id, 400_000).await.unwrap();
        service.set_category_plan("2026-12", &rent.id, 150_000).await.unwrap();

        let plan = service.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(plan.category_cents.get(&salary.id), Some(&400_000));
        assert_eq!(plan.category_cents.get(&rent.id), Some(&150_000));
    }

    #[tokio::test]
    async fn rejects_negative_plans_and_unknown_categories() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();

        assert!(service.set_category_plan("2026-12", &rent.id, -1).await.is_err());
        assert!(service.set_category_plan("2026-12", "missing", 1).await.is_err());

        service.set_category_plan("2026-12", &rent.id, 150_000).await.unwrap();
        let plan = service.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(plan.category_cents.get(&rent.id), Some(&150_000));
    }

    #[tokio::test]
    async fn copies_a_months_plan_into_an_empty_month() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();
        let gas = service.create_category(&new_category("Gas")).await.unwrap();
        let salary = service.create_category(&new_income_category("Salary")).await.unwrap();
        service.set_category_plan("2026-10", &rent.id, 150_000).await.unwrap();
        service.set_category_plan("2026-10", &salary.id, 400_000).await.unwrap();
        service.set_category_plan("2026-10", &gas.id, 0).await.unwrap();
        service.set_category_plan("2026-12", &gas.id, 0).await.unwrap();

        assert_eq!(
            service.latest_planned_month("2026-12").await.unwrap().as_deref(),
            Some("2026-10")
        );
        let copied = service.copy_monthly_plan("2026-10", "2026-12").await.unwrap();

        let expected = BTreeMap::from([(rent.id.clone(), 150_000), (salary.id.clone(), 400_000)]);
        assert_eq!(copied.month, "2026-12");
        assert_eq!(copied.category_cents, expected);
        let december = service.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents.get(&rent.id), Some(&150_000));
        assert_eq!(december.category_cents.get(&salary.id), Some(&400_000));
        assert_eq!(december.category_cents.get(&gas.id), Some(&0));
    }

    #[tokio::test]
    async fn copies_only_into_a_month_with_no_plan_from_one_with_a_plan() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();
        let gas = service.create_category(&new_category("Gas")).await.unwrap();

        let error = service.copy_monthly_plan("2026-11", "2026-12").await.unwrap_err();
        assert_eq!(error.to_string(), "That month has no plan to copy.");

        service.set_category_plan("2026-11", &rent.id, 150_000).await.unwrap();
        service.set_category_plan("2026-12", &gas.id, 5_000).await.unwrap();
        let error = service.copy_monthly_plan("2026-11", "2026-12").await.unwrap_err();
        assert_eq!(error.to_string(), "This month already has a plan.");
        assert!(service.copy_monthly_plan("2026-11", "2026-11").await.is_err());

        let december = service.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents, BTreeMap::from([(gas.id, 5_000)]));
        assert!(service.copy_monthly_plan("garbage", "2026-12").await.is_err());
        assert!(service.copy_monthly_plan("2026-11", "garbage").await.is_err());
        assert!(service.latest_planned_month("garbage").await.is_err());
    }

    #[tokio::test]
    async fn rejects_malformed_months() {
        let service = service().await;
        let rent = service.create_category(&new_category("Rent")).await.unwrap();

        assert!(service.get_monthly_plan("").await.is_err());
        assert!(service.set_category_plan("garbage", &rent.id, 100).await.is_err());
    }
}
