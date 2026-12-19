use crate::{AppResult, BudgetCategory, BudgetCategoryUpdate, MonthlyPlan, NewBudgetCategory};
use tauri::State;

use crate::BudgetService;

#[tauri::command]
#[specta::specta]
pub async fn list_categories(service: State<'_, BudgetService>) -> AppResult<Vec<BudgetCategory>> {
    service.list_categories().await
}

#[tauri::command]
#[specta::specta]
pub async fn create_category(
    service: State<'_, BudgetService>,
    category: NewBudgetCategory,
) -> AppResult<BudgetCategory> {
    service.create_category(&category).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_category(
    service: State<'_, BudgetService>,
    category_id: String,
    changes: BudgetCategoryUpdate,
) -> AppResult<BudgetCategory> {
    service.update_category(&category_id, &changes).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_category(service: State<'_, BudgetService>, category_id: String) -> AppResult<()> {
    service.delete_category(&category_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn get_monthly_plan(service: State<'_, BudgetService>, month: String) -> AppResult<MonthlyPlan> {
    service.get_monthly_plan(&month).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_category_plan(
    service: State<'_, BudgetService>,
    month: String,
    category_id: String,
    amount_cents: i64,
) -> AppResult<()> {
    service.set_category_plan(&month, &category_id, amount_cents).await
}

#[tauri::command]
#[specta::specta]
pub async fn get_latest_planned_month(service: State<'_, BudgetService>, before: String) -> AppResult<Option<String>> {
    service.latest_planned_month(&before).await
}

#[tauri::command]
#[specta::specta]
pub async fn copy_monthly_plan(
    service: State<'_, BudgetService>,
    from_month: String,
    to_month: String,
) -> AppResult<MonthlyPlan> {
    service.copy_monthly_plan(&from_month, &to_month).await
}
