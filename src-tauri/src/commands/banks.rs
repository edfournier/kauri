use crate::{
    Account, AppResult, BankAccountChanges, BankConnection, BankDisconnection, BankLinkResult, BankLinkStart,
    BankProviderKind, BankSyncResult, PlaidLinkSuccess, PlaidLinkToken,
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
pub async fn create_plaid_link_token(service: State<'_, BankService>) -> AppResult<PlaidLinkToken> {
    let BankLinkStart::Plaid(token) = service.start_link(BankProviderKind::Plaid, LOCAL_USER_ID).await?;
    Ok(token)
}

#[tauri::command]
#[specta::specta]
pub async fn connect_plaid_bank(service: State<'_, BankService>, link: PlaidLinkSuccess) -> AppResult<BankConnection> {
    service.connect_bank(&BankLinkResult::Plaid(link)).await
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
