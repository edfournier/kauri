use crate::{Account, AccountDetails, AppResult};
use tauri::State;

use crate::AccountService;

#[tauri::command]
#[specta::specta]
pub async fn list_accounts(service: State<'_, AccountService>) -> AppResult<Vec<Account>> {
    service.list_accounts().await
}

#[tauri::command]
#[specta::specta]
pub async fn create_account(
    service: State<'_, AccountService>,
    account: AccountDetails,
) -> AppResult<Account> {
    service.create_account(&account).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_account(
    service: State<'_, AccountService>,
    account_id: String,
    changes: AccountDetails,
) -> AppResult<Account> {
    service.update_account(&account_id, &changes).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_account(
    service: State<'_, AccountService>,
    account_id: String,
) -> AppResult<()> {
    service.delete_account(&account_id).await
}
