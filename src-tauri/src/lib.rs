mod commands;
mod error;
mod models;
mod providers;
mod secrets;
mod service;
mod settings;
mod store;

pub use error::{AppError, AppResult};
pub use models::*;
pub use providers::plaid::{HttpPlaidClient, PlaidApi, PlaidCredentialSource, PlaidProvider, PlaidSettingRules};
pub use providers::BankProviderAdapter;
pub use secrets::{KeyringSecretStore, Secret, SecretKey, SecretStore};
pub use service::{AccountService, BankService, BudgetService, SettingsService, TransactionService};
pub use settings::{SettingRules, SettingStorage};
pub use store::{
    AccountStore, BankConnectionStore, CategoryStore, PlanStore, SettingsStore, SqliteStore, TransactionStore,
};

use std::sync::Arc;

use tauri::Manager;
use tauri_specta::{collect_commands, Builder};

const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/gen/bindings.ts");
const DATABASE_FILE: &str = "kauri.db";

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::list_accounts,
            commands::create_account,
            commands::update_account,
            commands::delete_account,
            commands::list_categories,
            commands::create_category,
            commands::update_category,
            commands::delete_category,
            commands::get_monthly_plan,
            commands::set_category_plan,
            commands::get_latest_planned_month,
            commands::copy_monthly_plan,
            commands::list_transactions,
            commands::create_transaction,
            commands::update_transaction,
            commands::delete_transaction,
            commands::classify_transaction,
            commands::list_transfer_candidates,
            commands::link_transfer,
            commands::unlink_transfer,
            commands::get_settings,
            commands::update_settings,
            commands::list_bank_connections,
            commands::start_bank_sign_in,
            commands::start_bank_repair,
            commands::open_bank_sign_in,
            commands::check_bank_sign_in,
            commands::cancel_bank_sign_in,
            commands::load_bank_accounts,
            commands::update_bank_accounts,
            commands::sync_banks,
            commands::disconnect_bank,
        ])
        .dangerously_cast_bigints_to_number()
        .disable_serde_phases()
}

pub fn export_bindings() -> Result<(), String> {
    specta_builder()
        .export(specta_typescript::Typescript::default(), BINDINGS_PATH)
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings().expect("failed to export TypeScript bindings");

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let store = Arc::new(tauri::async_runtime::block_on(SqliteStore::open(
                &data_dir.join(DATABASE_FILE),
            ))?);
            let secrets: Arc<dyn SecretStore> = Arc::new(KeyringSecretStore::new(app.config().identifier.clone()));
            let plaid_api: Arc<dyn PlaidApi> = Arc::new(HttpPlaidClient::new()?);

            let setting_storage = Arc::new(SettingStorage::new(store.clone(), secrets.clone()));
            let plaid_source = Arc::new(PlaidCredentialSource::new(setting_storage.clone()));

            let plaid: Arc<dyn BankProviderAdapter> =
                Arc::new(PlaidProvider::new(plaid_source, plaid_api.clone(), secrets));
            let setting_rules: Vec<Arc<dyn SettingRules>> = vec![Arc::new(PlaidSettingRules::new(plaid_api))];

            app.manage(SettingsService::new(setting_storage, setting_rules)?);
            app.manage(BankService::new(
                vec![plaid],
                store.clone(),
                store.clone(),
                store.clone(),
            ));
            app.manage(AccountService::new(store.clone()));
            app.manage(BudgetService::new(store.clone(), store.clone()));
            app.manage(TransactionService::new(store.clone(), store.clone(), store));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kauri");
}
