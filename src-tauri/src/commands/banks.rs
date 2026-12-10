use crate::{
    Account, AppResult, BankAccountChoice, BankConnection, BankDisconnection, PlaidLinkSuccess,
    PlaidLinkToken,
};
use tauri::State;

use crate::BankService;

const LOCAL_USER_ID: &str = "local";

#[tauri::command]
#[specta::specta]
pub async fn list_bank_connections(
    service: State<'_, BankService>,
) -> AppResult<Vec<BankConnection>> {
    service.list_connections().await
}

#[tauri::command]
#[specta::specta]
pub async fn create_plaid_link_token(service: State<'_, BankService>) -> AppResult<PlaidLinkToken> {
    service.create_plaid_link_token(LOCAL_USER_ID).await
}

#[tauri::command]
#[specta::specta]
pub async fn connect_plaid_bank(
    service: State<'_, BankService>,
    link: PlaidLinkSuccess,
) -> AppResult<BankConnection> {
    service.connect_plaid_bank(&link).await
}

#[tauri::command]
#[specta::specta]
pub async fn add_bank_accounts(
    service: State<'_, BankService>,
    connection_id: String,
    choices: Vec<BankAccountChoice>,
) -> AppResult<Vec<Account>> {
    service.add_accounts(&connection_id, &choices).await
}

#[tauri::command]
#[specta::specta]
pub async fn disconnect_bank(
    service: State<'_, BankService>,
    id: String,
) -> AppResult<BankDisconnection> {
    service.disconnect_bank(&id).await
}
