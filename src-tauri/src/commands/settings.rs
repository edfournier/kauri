use tauri::State;

use crate::{AppResult, Setting, SettingChange, SettingsService};

#[tauri::command]
#[specta::specta]
pub async fn get_settings(service: State<'_, SettingsService>) -> AppResult<Vec<Setting>> {
    service.get_settings().await
}

#[tauri::command]
#[specta::specta]
pub async fn update_settings(
    service: State<'_, SettingsService>,
    changes: Vec<SettingChange>,
) -> AppResult<Vec<Setting>> {
    service.update_settings(&changes).await
}
