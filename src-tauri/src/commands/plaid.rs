use crate::{AppResult, PlaidCredentialsInput, PlaidLinkToken, PlaidSettings};
use tauri::State;

use crate::PlaidService;

const LOCAL_USER_ID: &str = "local";

#[tauri::command]
#[specta::specta]
pub async fn get_plaid_settings(service: State<'_, PlaidService>) -> AppResult<PlaidSettings> {
    service.get_settings().await
}

#[tauri::command]
#[specta::specta]
pub async fn save_plaid_credentials(
    service: State<'_, PlaidService>,
    credentials: PlaidCredentialsInput,
) -> AppResult<PlaidSettings> {
    service.save_credentials(&credentials).await
}

#[tauri::command]
#[specta::specta]
pub async fn clear_plaid_credentials(service: State<'_, PlaidService>) -> AppResult<()> {
    service.clear_credentials().await
}

#[tauri::command]
#[specta::specta]
pub async fn create_plaid_link_token(
    service: State<'_, PlaidService>,
) -> AppResult<PlaidLinkToken> {
    service.create_link_token(LOCAL_USER_ID).await
}
