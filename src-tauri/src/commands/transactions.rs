use crate::{AppResult, FinanceTransaction, TransactionClassification, TransactionDetails, TransactionQuery};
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
pub async fn create_transaction(
    service: State<'_, TransactionService>,
    transaction: TransactionDetails,
) -> AppResult<FinanceTransaction> {
    service.create_transaction(transaction).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_transaction(
    service: State<'_, TransactionService>,
    transaction_id: String,
    details: TransactionDetails,
) -> AppResult<FinanceTransaction> {
    service.update_transaction(&transaction_id, details).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_transaction(service: State<'_, TransactionService>, transaction_id: String) -> AppResult<()> {
    service.delete_transaction(&transaction_id).await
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
