use crate::{
    Account, AppError, AppResult, BankAccountChanges, BankConnection, BankDisconnection, BankProviderKind,
    BankSignInStatus, BankSyncResult,
};
use tauri::State;

use crate::BankService;

const LOCAL_USER_ID: &str = "local";

#[tauri::command]
#[specta::specta]
pub async fn list_bank_connections(service: State<'_, BankService>) -> AppResult<Vec<BankConnection>> {
    service.list_connections().await
}

#[tauri::command]
#[specta::specta]
pub async fn start_bank_sign_in(service: State<'_, BankService>, provider: BankProviderKind) -> AppResult<String> {
    service.start_sign_in(provider, LOCAL_USER_ID).await
}

#[tauri::command]
#[specta::specta]
pub async fn start_bank_repair(service: State<'_, BankService>, connection_id: String) -> AppResult<String> {
    service.start_repair(&connection_id, LOCAL_USER_ID).await
}

#[tauri::command]
#[specta::specta]
pub async fn open_bank_sign_in(service: State<'_, BankService>, id: String) -> AppResult<()> {
    let url = service.sign_in_url(&id)?;

    open::that_detached(url).map_err(|error| {
        eprintln!("couldn't open the browser: {error}");
        AppError::new("Couldn't open your browser. Try again.")
    })
}

#[tauri::command]
#[specta::specta]
pub async fn check_bank_sign_in(service: State<'_, BankService>, id: String) -> AppResult<BankSignInStatus> {
    service.check_sign_in(&id).await
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_bank_sign_in(service: State<'_, BankService>, id: String) -> AppResult<BankSignInStatus> {
    Ok(service.cancel_sign_in(&id).await)
}

#[tauri::command]
#[specta::specta]
pub async fn load_bank_accounts(service: State<'_, BankService>, connection_id: String) -> AppResult<BankConnection> {
    service.load_accounts(&connection_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_bank_accounts(
    service: State<'_, BankService>,
    connection_id: String,
    changes: BankAccountChanges,
) -> AppResult<Vec<Account>> {
    service.update_accounts(&connection_id, &changes).await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_banks(service: State<'_, BankService>) -> AppResult<BankSyncResult> {
    service.sync_banks().await
}

#[tauri::command]
#[specta::specta]
pub async fn disconnect_bank(service: State<'_, BankService>, id: String) -> AppResult<BankDisconnection> {
    service.disconnect_bank(&id).await
}
