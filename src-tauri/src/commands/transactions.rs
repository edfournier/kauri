use crate::{AppResult, FinanceTransaction, NewTransaction, SyncResult, TransactionQuery};
use tauri::State;

use crate::AppTransactionService;

#[tauri::command]
#[specta::specta]
pub async fn list_transactions(
    service: State<'_, AppTransactionService>,
    query: TransactionQuery,
) -> AppResult<Vec<FinanceTransaction>> {
    service.list_transactions(&query).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_transactions_for_year(
    service: State<'_, AppTransactionService>,
    year: i32,
) -> AppResult<Vec<FinanceTransaction>> {
    service.list_transactions_for_year(year).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_transaction(
    service: State<'_, AppTransactionService>,
    transaction: NewTransaction,
) -> AppResult<FinanceTransaction> {
    service.create_transaction(transaction).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_transaction_category(
    service: State<'_, AppTransactionService>,
    transaction_id: String,
    category_id: Option<String>,
) -> AppResult<FinanceTransaction> {
    service
        .update_transaction_category(&transaction_id, category_id.as_deref())
        .await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_transactions(service: State<'_, AppTransactionService>) -> AppResult<SyncResult> {
    service.sync_transactions().await
}
