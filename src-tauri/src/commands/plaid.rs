use crate::{AppResult, PlaidCredentialsInput, PlaidSettings};
use tauri::State;

use crate::PlaidSettingsService;

#[tauri::command]
#[specta::specta]
pub async fn get_plaid_settings(service: State<'_, PlaidSettingsService>) -> AppResult<PlaidSettings> {
    service.get_settings().await
}

#[tauri::command]
#[specta::specta]
pub async fn save_plaid_credentials(
    service: State<'_, PlaidSettingsService>,
    credentials: PlaidCredentialsInput,
) -> AppResult<PlaidSettings> {
    service.save_credentials(&credentials).await
}

#[tauri::command]
#[specta::specta]
pub async fn clear_plaid_credentials(service: State<'_, PlaidSettingsService>) -> AppResult<()> {
    service.clear_credentials().await
}
