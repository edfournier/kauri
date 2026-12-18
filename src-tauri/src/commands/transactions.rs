use crate::{AppResult, FinanceTransaction, NewTransaction, TransactionClassification, TransactionQuery};
use tauri::State;

use crate::TransactionService;

#[tauri::command]
#[specta::specta]
pub async fn list_transactions(
    service: State<'_, TransactionService>,
    query: TransactionQuery,
) -> AppResult<Vec<FinanceTransaction>> {
    service.list_transactions(&query).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_transactions_for_year(
    service: State<'_, TransactionService>,
    year: i32,
) -> AppResult<Vec<FinanceTransaction>> {
    service.list_transactions_for_year(year).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_transaction(
    service: State<'_, TransactionService>,
    transaction: NewTransaction,
) -> AppResult<FinanceTransaction> {
    service.create_transaction(transaction).await
}

#[tauri::command]
#[specta::specta]
pub async fn classify_transaction(
    service: State<'_, TransactionService>,
    transaction_id: String,
    classification: TransactionClassification,
) -> AppResult<FinanceTransaction> {
    service.classify_transaction(&transaction_id, &classification).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_transfer_candidates(
    service: State<'_, TransactionService>,
    transaction_id: String,
) -> AppResult<Vec<FinanceTransaction>> {
    service.list_transfer_candidates(&transaction_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_transfer(
    service: State<'_, TransactionService>,
    transaction_id: String,
    counterpart_id: String,
) -> AppResult<FinanceTransaction> {
    service.link_transfer(&transaction_id, &counterpart_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn unlink_transfer(
    service: State<'_, TransactionService>,
    transaction_id: String,
) -> AppResult<FinanceTransaction> {
    service.unlink_transfer(&transaction_id).await
}
