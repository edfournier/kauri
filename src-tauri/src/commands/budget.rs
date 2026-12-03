use crate::{AppResult, BudgetCategory, BudgetCategoryUpdate, MonthlyPlan, NewBudgetCategory};
use tauri::State;

use crate::AppBudgetService;

#[tauri::command]
#[specta::specta]
pub async fn list_categories(
    service: State<'_, AppBudgetService>,
) -> AppResult<Vec<BudgetCategory>> {
    service.list_categories().await
}

#[tauri::command]
#[specta::specta]
pub async fn create_category(
    service: State<'_, AppBudgetService>,
    category: NewBudgetCategory,
) -> AppResult<BudgetCategory> {
    service.create_category(&category).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_category(
    service: State<'_, AppBudgetService>,
    category_id: String,
    changes: BudgetCategoryUpdate,
) -> AppResult<BudgetCategory> {
    service.update_category(&category_id, &changes).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_category(
    service: State<'_, AppBudgetService>,
    category_id: String,
) -> AppResult<()> {
    service.delete_category(&category_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn get_monthly_plan(
    service: State<'_, AppBudgetService>,
    month: String,
) -> AppResult<MonthlyPlan> {
    service.get_monthly_plan(&month).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_planned_income(
    service: State<'_, AppBudgetService>,
    month: String,
    amount_cents: i64,
) -> AppResult<()> {
    service.set_planned_income(&month, amount_cents).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_category_plan(
    service: State<'_, AppBudgetService>,
    month: String,
    category_id: String,
    amount_cents: i64,
) -> AppResult<()> {
    service
        .set_category_plan(&month, &category_id, amount_cents)
        .await
}
