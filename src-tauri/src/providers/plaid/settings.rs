use std::sync::Arc;

use async_trait::async_trait;

use super::credentials::secret_setting;
use super::{country_codes, plaid_error, PlaidApi, PlaidCredentials};
use crate::error::{AppError, AppResult};
use crate::models::{PlaidEnvironment, SettingId};
use crate::secrets::Secret;
use crate::settings::{SettingRules, SettingsUpdate};

const MAX_KEY_LENGTH: usize = 128;

const PLAID_SETTINGS: &[SettingId] = &[
    SettingId::PlaidEnvironment,
    SettingId::PlaidClientId,
    SettingId::PlaidSandboxSecret,
    SettingId::PlaidProductionSecret,
];

const ENVIRONMENTS: [PlaidEnvironment; 2] = [PlaidEnvironment::Sandbox, PlaidEnvironment::Production];

pub struct PlaidSettingRules {
    api: Arc<dyn PlaidApi>,
}

fn environment_label(environment: PlaidEnvironment) -> &'static str {
    match environment {
        PlaidEnvironment::Sandbox => "Sandbox",
        PlaidEnvironment::Production => "Production",
    }
}

fn validated_key<'a>(value: &'a str, label: &str) -> AppResult<&'a str> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::new(format!("Enter your Plaid {label}.")));
    }

    let well_formed = value.len() <= MAX_KEY_LENGTH
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if !well_formed {
        return Err(AppError::new(format!(
            "That doesn't look like a Plaid {label}. Copy it again from the Plaid dashboard."
        )));
    }

    Ok(value)
}

impl PlaidSettingRules {
    pub fn new(api: Arc<dyn PlaidApi>) -> Self {
        Self { api }
    }

    async fn verify(&self, update: &SettingsUpdate, environment: PlaidEnvironment) -> AppResult<()> {
        let client_id = update.proposed(SettingId::PlaidClientId);
        let secret = update.proposed(secret_setting(environment));
        let (Some(client_id), Some(secret)) = (client_id, secret) else {
            return Ok(());
        };

        let credentials = PlaidCredentials {
            client_id: client_id.to_string(),
            secret: Secret::new(secret),
            environment,
        };
        self.api
            .verify_credentials(&credentials, &country_codes())
            .await
            .map_err(plaid_error)
    }
}

#[async_trait]
impl SettingRules for PlaidSettingRules {
    fn settings(&self) -> &'static [SettingId] {
        PLAID_SETTINGS
    }

    fn normalize(&self, id: SettingId, value: &str) -> AppResult<String> {
        let value = match id {
            SettingId::PlaidEnvironment => PlaidEnvironment::parse(value.trim())
                .ok_or_else(|| AppError::new("Choose Sandbox or Production."))?
                .as_str(),
            SettingId::PlaidClientId => validated_key(value, "client ID")?,
            SettingId::PlaidSandboxSecret => validated_key(value, "Sandbox secret")?,
            SettingId::PlaidProductionSecret => validated_key(value, "Production secret")?,
        };
        Ok(value.to_string())
    }

    async fn check(&self, update: &SettingsUpdate) -> AppResult<()> {
        let environment = update
            .proposed(SettingId::PlaidEnvironment)
            .and_then(PlaidEnvironment::parse);
        let switched = update.changed(SettingId::PlaidEnvironment)
            && update.proposed(SettingId::PlaidEnvironment) != update.current(SettingId::PlaidEnvironment);

        if let Some(environment) = environment {
            let secret = secret_setting(environment);
            let secret_entered = update.changed(secret) && update.proposed(secret).is_some();
            if switched && !secret_entered {
                let label = environment_label(environment);
                return Err(AppError::new(format!(
                    "Enter your Plaid {label} secret to use {label}."
                )));
            }

            if switched || update.changed(SettingId::PlaidClientId) || update.changed(secret) {
                self.verify(update, environment).await?;
            }
        }

        for other in ENVIRONMENTS.into_iter().filter(|other| Some(*other) != environment) {
            if update.changed(secret_setting(other)) {
                self.verify(update, other).await?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::{SettingChange, SettingState};
    use crate::providers::plaid::fake::{change, clear, keyring, plaid_keys, plaid_settings, FakePlaidApi};
    use crate::providers::plaid::PlaidCredentialSource;
    use crate::service::SettingsService;
    use crate::settings::SettingStorage;
    use crate::store::SqliteStore;

    struct Fixture {
        service: SettingsService,
        source: PlaidCredentialSource,
        api: Arc<FakePlaidApi>,
    }

    async fn fixture() -> Fixture {
        let api = Arc::new(FakePlaidApi::default());
        let storage = plaid_storage().await;

        Fixture {
            service: plaid_settings(storage.clone(), api.clone()),
            source: PlaidCredentialSource::new(storage),
            api,
        }
    }

    async fn plaid_storage() -> Arc<SettingStorage> {
        let values = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        Arc::new(SettingStorage::new(values, keyring()))
    }

    fn verifications(api: &FakePlaidApi) -> usize {
        api.verified_country_codes.lock().unwrap().len()
    }

    async fn save(service: &SettingsService, changes: &[SettingChange]) -> AppResult<()> {
        service.update_settings(changes).await.map(|_| ())
    }

    #[tokio::test]
    async fn saves_trimmed_keys_verified_with_plaid() {
        let Fixture { service, source, api } = fixture().await;

        save(
            &service,
            &[
                change(SettingId::PlaidEnvironment, "sandbox"),
                change(SettingId::PlaidClientId, "  5f1a2b3c4d5e6f7a8b9c0d1e "),
                change(SettingId::PlaidSandboxSecret, "sandbox_secret_123"),
            ],
        )
        .await
        .unwrap();

        let credentials = source.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.client_id, "5f1a2b3c4d5e6f7a8b9c0d1e");
        assert_eq!(credentials.secret.expose(), "sandbox_secret_123");
        assert_eq!(verifications(&api), 1);
        assert_eq!(api.verified_country_codes.lock().unwrap()[0], ["US"]);
    }

    #[tokio::test]
    async fn rejects_blank_or_malformed_keys() {
        let Fixture { service, source, .. } = fixture().await;

        assert!(save(&service, &[change(SettingId::PlaidClientId, " ")]).await.is_err());
        assert!(save(&service, &[change(SettingId::PlaidClientId, "client id")])
            .await
            .is_err());
        let long = "a".repeat(MAX_KEY_LENGTH + 1);
        assert!(save(&service, &[change(SettingId::PlaidClientId, &long)])
            .await
            .is_err());
        assert!(save(&service, &[change(SettingId::PlaidEnvironment, "development")])
            .await
            .is_err());

        assert!(source.credentials().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn an_incomplete_setup_saves_without_verifying() {
        let Fixture { service, api, .. } = fixture().await;

        save(&service, &[change(SettingId::PlaidClientId, "client")])
            .await
            .unwrap();

        assert_eq!(verifications(&api), 0);
    }

    #[tokio::test]
    async fn the_last_missing_key_verifies_the_combination() {
        let Fixture { service, source, api } = fixture().await;
        save(&service, &[change(SettingId::PlaidClientId, "client")])
            .await
            .unwrap();

        save(
            &service,
            &[
                change(SettingId::PlaidEnvironment, "sandbox"),
                change(SettingId::PlaidSandboxSecret, "secret"),
            ],
        )
        .await
        .unwrap();

        assert_eq!(verifications(&api), 1);
        assert!(source.credentials().await.unwrap().is_some());
    }

    #[tokio::test]
    async fn keys_plaid_rejects_are_not_stored() {
        let Fixture { service, source, api } = fixture().await;
        save(&service, &plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();
        api.rejects_keys.store(true, Ordering::SeqCst);

        let error = save(&service, &[change(SettingId::PlaidSandboxSecret, "wrong")])
            .await
            .unwrap_err();

        assert!(error.message.contains("didn't accept these credentials"));
        let credentials = source.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.secret.expose(), "secret");
    }

    #[tokio::test]
    async fn switching_environment_needs_that_environments_secret() {
        let Fixture { service, source, .. } = fixture().await;
        save(&service, &plaid_keys(PlaidEnvironment::Sandbox, "sandbox-secret"))
            .await
            .unwrap();
        save(&service, &plaid_keys(PlaidEnvironment::Production, "production-secret"))
            .await
            .unwrap();

        let error = save(&service, &[change(SettingId::PlaidEnvironment, "sandbox")])
            .await
            .unwrap_err();
        assert!(error.message.contains("Enter your Plaid Sandbox secret"));
        assert_eq!(
            source.credentials().await.unwrap().unwrap().environment,
            PlaidEnvironment::Production
        );

        save(
            &service,
            &[
                change(SettingId::PlaidEnvironment, "sandbox"),
                change(SettingId::PlaidSandboxSecret, "new-sandbox-secret"),
            ],
        )
        .await
        .unwrap();
        let credentials = source.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.environment, PlaidEnvironment::Sandbox);
        assert_eq!(credentials.secret.expose(), "new-sandbox-secret");
    }

    #[tokio::test]
    async fn choosing_the_first_environment_needs_its_secret() {
        let Fixture { service, .. } = fixture().await;

        let error = save(&service, &[change(SettingId::PlaidEnvironment, "production")])
            .await
            .unwrap_err();

        assert!(error.message.contains("Enter your Plaid Production secret"));
    }

    #[tokio::test]
    async fn keeping_the_same_environment_needs_no_secret() {
        let Fixture { service, api, .. } = fixture().await;
        save(&service, &plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();

        save(&service, &[change(SettingId::PlaidEnvironment, "sandbox")])
            .await
            .unwrap();

        assert_eq!(verifications(&api), 1);
    }

    #[tokio::test]
    async fn the_other_environments_secret_is_verified_on_its_own() {
        let Fixture { service, api, .. } = fixture().await;
        save(&service, &plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();
        api.rejects_keys.store(true, Ordering::SeqCst);

        let result = save(&service, &[change(SettingId::PlaidProductionSecret, "wrong")]).await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn removing_every_key_unconfigures_plaid() {
        let Fixture { service, source, .. } = fixture().await;
        save(&service, &plaid_keys(PlaidEnvironment::Sandbox, "secret"))
            .await
            .unwrap();

        let settings = service
            .update_settings(&PLAID_SETTINGS.iter().map(|id| clear(*id)).collect::<Vec<_>>())
            .await
            .unwrap();

        assert!(settings.iter().all(|setting| setting.state == SettingState::Unset));
        assert!(source.credentials().await.unwrap().is_none());
    }
}
