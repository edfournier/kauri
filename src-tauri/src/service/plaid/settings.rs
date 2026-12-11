use std::sync::Arc;

use super::{country_codes, plaid_error, PlaidCredentialSource};
use crate::clients::plaid::{PlaidApi, PlaidCredentials};
use crate::error::{AppError, AppResult};
use crate::models::{PlaidCredentialsInput, PlaidSettings};
use crate::secrets::{Secret, SecretKey};
use crate::store::SettingKey;

const MAX_KEY_LENGTH: usize = 128;
const HINT_LENGTH: usize = 4;
const PLAID_SECRET_KEYS: [SecretKey; 2] = [SecretKey::PlaidClientId, SecretKey::PlaidSecret];

pub struct PlaidSettingsService {
    source: Arc<PlaidCredentialSource>,
    api: Arc<dyn PlaidApi>,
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

fn hint(client_id: &str) -> String {
    let skip = client_id.chars().count().saturating_sub(HINT_LENGTH);
    format!("…{}", client_id.chars().skip(skip).collect::<String>())
}

impl PlaidSettingsService {
    pub fn new(source: Arc<PlaidCredentialSource>, api: Arc<dyn PlaidApi>) -> Self {
        Self { source, api }
    }

    pub async fn get_settings(&self) -> AppResult<PlaidSettings> {
        let credentials = self.source.credentials().await?;

        Ok(PlaidSettings {
            configured: credentials.is_some(),
            environment: credentials.as_ref().map(|credentials| credentials.environment),
            client_id_hint: credentials.as_ref().map(|credentials| hint(&credentials.client_id)),
        })
    }

    pub async fn save_credentials(&self, input: &PlaidCredentialsInput) -> AppResult<PlaidSettings> {
        let PlaidCredentialSource { secrets, settings } = self.source.as_ref();

        let credentials = PlaidCredentials {
            client_id: validated_key(&input.client_id, "client ID")?.to_string(),
            secret: Secret::new(validated_key(&input.secret, "secret")?),
            environment: input.environment,
        };

        self.api
            .verify_credentials(&credentials, &country_codes())
            .await
            .map_err(plaid_error)?;

        secrets
            .set(&SecretKey::PlaidClientId, &Secret::new(credentials.client_id.as_str()))
            .await?;
        secrets.set(&SecretKey::PlaidSecret, &credentials.secret).await?;
        settings
            .set_setting(SettingKey::PlaidEnvironment, credentials.environment.as_str())
            .await?;

        self.get_settings().await
    }

    pub async fn clear_credentials(&self) -> AppResult<()> {
        let PlaidCredentialSource { secrets, settings } = self.source.as_ref();

        for key in &PLAID_SECRET_KEYS {
            secrets.delete(key).await?;
        }
        settings.delete_setting(SettingKey::PlaidEnvironment).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::models::PlaidEnvironment;
    use crate::secrets::{KeyringSecretStore, SecretStore};
    use crate::service::plaid::fake::{keyring, FakePlaidApi};
    use crate::store::{SettingsStore, SqliteStore};

    struct Fixture {
        service: PlaidSettingsService,
        api: Arc<FakePlaidApi>,
        secrets: Arc<KeyringSecretStore>,
        settings: Arc<SqliteStore>,
    }

    async fn fixture() -> Fixture {
        let api = Arc::new(FakePlaidApi::default());
        let secrets = keyring();
        let settings = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let source = Arc::new(PlaidCredentialSource::new(secrets.clone(), settings.clone()));

        Fixture {
            service: PlaidSettingsService::new(source, api.clone()),
            api,
            secrets,
            settings,
        }
    }

    fn input(client_id: &str, secret: &str) -> PlaidCredentialsInput {
        PlaidCredentialsInput {
            client_id: client_id.into(),
            secret: secret.into(),
            environment: PlaidEnvironment::Sandbox,
        }
    }

    #[tokio::test]
    async fn starts_unconfigured() {
        let settings = fixture().await.service.get_settings().await.unwrap();

        assert!(!settings.configured);
        assert!(settings.client_id_hint.is_none());
    }

    #[tokio::test]
    async fn saves_trimmed_credentials_and_only_reports_a_hint() {
        let Fixture { service, .. } = fixture().await;

        let settings = service
            .save_credentials(&input("  5f1a2b3c4d5e6f7a8b9c0d1e ", "sandbox_secret_123"))
            .await
            .unwrap();

        assert!(settings.configured);
        assert_eq!(settings.environment, Some(PlaidEnvironment::Sandbox));
        assert_eq!(settings.client_id_hint.as_deref(), Some("…0d1e"));

        let credentials = service.source.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.client_id, "5f1a2b3c4d5e6f7a8b9c0d1e");
        assert_eq!(credentials.secret.expose(), "sandbox_secret_123");
    }

    #[tokio::test]
    async fn keys_go_to_the_secret_store_and_environment_to_settings() {
        let Fixture {
            service,
            secrets,
            settings,
            ..
        } = fixture().await;

        service.save_credentials(&input("client", "secret")).await.unwrap();

        let environment = settings.get_setting(SettingKey::PlaidEnvironment).await.unwrap();
        assert_eq!(environment.as_deref(), Some("sandbox"));

        let secret = secrets.get(&SecretKey::PlaidSecret).await.unwrap().unwrap();
        assert_eq!(secret.expose(), "secret");
    }

    #[tokio::test]
    async fn rejects_blank_or_malformed_keys() {
        let Fixture { service, .. } = fixture().await;

        assert!(service.save_credentials(&input("", "secret")).await.is_err());
        assert!(service.save_credentials(&input("client", "  ")).await.is_err());
        assert!(service.save_credentials(&input("client id", "secret")).await.is_err());
        assert!(service
            .save_credentials(&input("client", &"a".repeat(MAX_KEY_LENGTH + 1)))
            .await
            .is_err());

        assert!(!service.get_settings().await.unwrap().configured);
    }

    #[tokio::test]
    async fn clearing_removes_keys_and_environment() {
        let Fixture { service, settings, .. } = fixture().await;
        service.save_credentials(&input("client", "secret")).await.unwrap();

        service.clear_credentials().await.unwrap();

        assert!(service.source.credentials().await.unwrap().is_none());
        assert!(settings
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn missing_environment_reads_as_unconfigured() {
        let Fixture { service, settings, .. } = fixture().await;
        service.save_credentials(&input("client", "secret")).await.unwrap();

        settings.delete_setting(SettingKey::PlaidEnvironment).await.unwrap();

        assert!(!service.get_settings().await.unwrap().configured);
    }

    #[tokio::test]
    async fn unknown_stored_environment_is_an_error() {
        let Fixture { service, settings, .. } = fixture().await;
        service.save_credentials(&input("client", "secret")).await.unwrap();

        settings
            .set_setting(SettingKey::PlaidEnvironment, "development")
            .await
            .unwrap();

        assert!(service.source.credentials().await.is_err());
    }

    #[tokio::test]
    async fn keys_plaid_rejects_are_not_stored() {
        let Fixture {
            service, api, settings, ..
        } = fixture().await;
        api.rejects_keys.store(true, Ordering::SeqCst);

        let error = service
            .save_credentials(&input("client", "wrong-secret"))
            .await
            .unwrap_err();

        assert!(error.message.contains("didn't accept these keys"));
        assert!(service.source.credentials().await.unwrap().is_none());
        assert!(settings
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap()
            .is_none());
    }
}
