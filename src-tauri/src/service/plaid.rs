use std::sync::Arc;

use crate::error::{AppError, AppResult};
use crate::models::{
    PlaidCredentialMode, PlaidCredentialsInput, PlaidEnvironment, PlaidLinkToken, PlaidSettings,
};
use crate::plaid::{LinkTokenRequest, PlaidApi, PlaidCredentials, PlaidError, PlaidProduct};
use crate::secrets::{Secret, SecretKey, SecretStore};
use crate::store::{SettingKey, SettingsStore};

const MAX_KEY_LENGTH: usize = 128;
const HINT_LENGTH: usize = 4;
const PLAID_SECRET_KEYS: [SecretKey; 2] = [SecretKey::PlaidClientId, SecretKey::PlaidSecret];

const LINK_CLIENT_NAME: &str = "Kauri";
const LINK_LANGUAGE: &str = "en";
const COUNTRY_CODES: [&str; 1] = ["US"];
const LINK_PRODUCTS: [PlaidProduct; 1] = [PlaidProduct::Transactions];
const TRANSACTION_HISTORY_DAYS: u16 = 730;

pub enum PlaidCredentialSource {
    Byok {
        secrets: Arc<dyn SecretStore>,
        settings: Arc<dyn SettingsStore>,
    },
    Managed {
        secrets: Arc<dyn SecretStore>,
        environment: Option<PlaidEnvironment>,
    },
}

pub struct PlaidService {
    source: PlaidCredentialSource,
    api: Arc<dyn PlaidApi>,
}

fn plaid_error(error: PlaidError) -> AppError {
    eprintln!("{error}");

    if error.is_invalid_api_keys() {
        return AppError::new(
            "Plaid didn't accept these keys. Check the client ID, and that the secret matches the selected environment.",
        );
    }

    match error {
        PlaidError::Api(api_error) => api_error.display_message.map_or_else(
            || AppError::new("Plaid couldn't complete the request. Try again in a moment."),
            AppError::new,
        ),
        PlaidError::Transport(_) => {
            AppError::new("Couldn't reach Plaid. Check your internet connection and try again.")
        }
        PlaidError::UnexpectedResponse(_) => {
            AppError::new("Plaid sent a response Kauri didn't understand. Try again in a moment.")
        }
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

fn country_codes() -> Vec<String> {
    COUNTRY_CODES.map(String::from).to_vec()
}

fn hint(client_id: &str) -> String {
    let skip = client_id.chars().count().saturating_sub(HINT_LENGTH);
    format!("…{}", client_id.chars().skip(skip).collect::<String>())
}

impl PlaidService {
    pub fn new(source: PlaidCredentialSource, api: Arc<dyn PlaidApi>) -> Self {
        Self { source, api }
    }

    fn mode(&self) -> PlaidCredentialMode {
        match self.source {
            PlaidCredentialSource::Byok { .. } => PlaidCredentialMode::Byok,
            PlaidCredentialSource::Managed { .. } => PlaidCredentialMode::Managed,
        }
    }

    fn secrets(&self) -> &dyn SecretStore {
        match &self.source {
            PlaidCredentialSource::Byok { secrets, .. } => secrets.as_ref(),
            PlaidCredentialSource::Managed { secrets, .. } => secrets.as_ref(),
        }
    }

    fn byok_stores(&self) -> AppResult<(&dyn SecretStore, &dyn SettingsStore)> {
        match &self.source {
            PlaidCredentialSource::Byok { secrets, settings } => {
                Ok((secrets.as_ref(), settings.as_ref()))
            }
            PlaidCredentialSource::Managed { .. } => Err(AppError::new(
                "Plaid is managed by this server, so its keys can't be changed here.",
            )),
        }
    }

    async fn environment(&self) -> AppResult<Option<PlaidEnvironment>> {
        let settings = match &self.source {
            PlaidCredentialSource::Byok { settings, .. } => settings,
            PlaidCredentialSource::Managed { environment, .. } => return Ok(*environment),
        };

        let Some(value) = settings.get_setting(SettingKey::PlaidEnvironment).await? else {
            return Ok(None);
        };

        PlaidEnvironment::parse(&value)
            .map(Some)
            .ok_or_else(|| AppError::internal(format!("unknown Plaid environment {value:?}")))
    }

    pub async fn credentials(&self) -> AppResult<Option<PlaidCredentials>> {
        let secrets = self.secrets();
        let client_id = secrets.get(SecretKey::PlaidClientId).await?;
        let secret = secrets.get(SecretKey::PlaidSecret).await?;
        let environment = self.environment().await?;

        let (Some(client_id), Some(secret), Some(environment)) = (client_id, secret, environment)
        else {
            return Ok(None);
        };

        Ok(Some(PlaidCredentials {
            client_id: client_id.expose().to_string(),
            secret,
            environment,
        }))
    }

    pub async fn get_settings(&self) -> AppResult<PlaidSettings> {
        let mode = self.mode();
        let credentials = self.credentials().await?;

        let (environment, client_id_hint) = match (&credentials, mode) {
            (Some(credentials), PlaidCredentialMode::Byok) => (
                Some(credentials.environment),
                Some(hint(&credentials.client_id)),
            ),
            _ => (None, None),
        };

        Ok(PlaidSettings {
            mode,
            configured: credentials.is_some(),
            environment,
            client_id_hint,
        })
    }

    pub async fn save_credentials(
        &self,
        input: &PlaidCredentialsInput,
    ) -> AppResult<PlaidSettings> {
        let (secrets, settings) = self.byok_stores()?;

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
            .set(
                SecretKey::PlaidClientId,
                &Secret::new(credentials.client_id.as_str()),
            )
            .await?;
        secrets
            .set(SecretKey::PlaidSecret, &credentials.secret)
            .await?;
        settings
            .set_setting(
                SettingKey::PlaidEnvironment,
                credentials.environment.as_str(),
            )
            .await?;

        self.get_settings().await
    }

    pub async fn create_link_token(&self, client_user_id: &str) -> AppResult<PlaidLinkToken> {
        let credentials = self.required_credentials().await?;

        let request = LinkTokenRequest {
            client_name: LINK_CLIENT_NAME.to_string(),
            client_user_id: client_user_id.to_string(),
            language: LINK_LANGUAGE.to_string(),
            country_codes: country_codes(),
            products: LINK_PRODUCTS.to_vec(),
            transactions_days_requested: TRANSACTION_HISTORY_DAYS,
        };

        let token = self
            .api
            .create_link_token(&credentials, &request)
            .await
            .map_err(plaid_error)?;

        Ok(PlaidLinkToken {
            link_token: token.link_token,
            expiration: token.expiration,
        })
    }

    async fn required_credentials(&self) -> AppResult<PlaidCredentials> {
        self.credentials().await?.ok_or_else(|| match self.mode() {
            PlaidCredentialMode::Byok => AppError::new("Add your Plaid keys in Settings first."),
            PlaidCredentialMode::Managed => AppError::new("Bank connections aren't available yet."),
        })
    }

    pub async fn clear_credentials(&self) -> AppResult<()> {
        let (secrets, settings) = self.byok_stores()?;

        for key in PLAID_SECRET_KEYS {
            secrets.delete(key).await?;
        }
        settings
            .delete_setting(SettingKey::PlaidEnvironment)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;
    use crate::plaid::{
        LinkToken, PlaidAccount, PlaidApiError, PlaidResult, PublicTokenExchange,
        TransactionsSyncPage,
    };
    use crate::secrets::{EnvSecretStore, KeyringSecretStore};
    use crate::store::SqliteStore;

    #[derive(Default)]
    struct FakePlaidApi {
        rejects_keys: AtomicBool,
        verified_country_codes: Mutex<Vec<Vec<String>>>,
        link_requests: Mutex<Vec<(String, LinkTokenRequest)>>,
    }

    #[async_trait]
    impl PlaidApi for FakePlaidApi {
        async fn verify_credentials(
            &self,
            _credentials: &PlaidCredentials,
            country_codes: &[String],
        ) -> PlaidResult<()> {
            self.verified_country_codes
                .lock()
                .unwrap()
                .push(country_codes.to_vec());

            if !self.rejects_keys.load(Ordering::SeqCst) {
                return Ok(());
            }

            Err(PlaidError::Api(PlaidApiError {
                error_type: "INVALID_INPUT".into(),
                error_code: "INVALID_API_KEYS".into(),
                error_message: "invalid client_id or secret provided".into(),
                display_message: None,
                request_id: None,
            }))
        }

        async fn create_link_token(
            &self,
            credentials: &PlaidCredentials,
            request: &LinkTokenRequest,
        ) -> PlaidResult<LinkToken> {
            self.link_requests
                .lock()
                .unwrap()
                .push((credentials.client_id.clone(), request.clone()));

            Ok(LinkToken {
                link_token: format!("link-{}-token", credentials.environment.as_str()),
                expiration: "2026-12-07T02:00:00Z".into(),
            })
        }

        async fn exchange_public_token(
            &self,
            _credentials: &PlaidCredentials,
            _public_token: &str,
        ) -> PlaidResult<PublicTokenExchange> {
            unreachable!("not used by PlaidService yet")
        }

        async fn get_accounts(
            &self,
            _credentials: &PlaidCredentials,
            _access_token: &Secret,
        ) -> PlaidResult<Vec<PlaidAccount>> {
            unreachable!("not used by PlaidService yet")
        }

        async fn sync_transactions(
            &self,
            _credentials: &PlaidCredentials,
            _access_token: &Secret,
            _cursor: Option<&str>,
        ) -> PlaidResult<TransactionsSyncPage> {
            unreachable!("not used by PlaidService yet")
        }

        async fn remove_item(
            &self,
            _credentials: &PlaidCredentials,
            _access_token: &Secret,
        ) -> PlaidResult<()> {
            unreachable!("not used by PlaidService yet")
        }
    }

    struct Byok {
        service: PlaidService,
        api: Arc<FakePlaidApi>,
        secrets: Arc<KeyringSecretStore>,
        settings: Arc<SqliteStore>,
    }

    async fn byok() -> Byok {
        let api = Arc::new(FakePlaidApi::default());
        let secrets = Arc::new(KeyringSecretStore::with_store(
            keyring_core::mock::Store::new().unwrap(),
            "com.kauri.test",
        ));
        let settings = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let source = PlaidCredentialSource::Byok {
            secrets: secrets.clone(),
            settings: settings.clone(),
        };

        Byok {
            service: PlaidService::new(source, api.clone()),
            api,
            secrets,
            settings,
        }
    }

    fn managed(vars: &[(&str, &str)], environment: Option<PlaidEnvironment>) -> PlaidService {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        let secrets = EnvSecretStore::from_lookup(|name| vars.get(name).cloned());
        let source = PlaidCredentialSource::Managed {
            secrets: Arc::new(secrets),
            environment,
        };

        PlaidService::new(source, Arc::new(FakePlaidApi::default()))
    }

    fn input(client_id: &str, secret: &str) -> PlaidCredentialsInput {
        PlaidCredentialsInput {
            client_id: client_id.into(),
            secret: secret.into(),
            environment: PlaidEnvironment::Sandbox,
        }
    }

    #[tokio::test]
    async fn byok_starts_unconfigured() {
        let settings = byok().await.service.get_settings().await.unwrap();

        assert_eq!(settings.mode, PlaidCredentialMode::Byok);
        assert!(!settings.configured);
        assert!(settings.client_id_hint.is_none());
    }

    #[tokio::test]
    async fn saves_trimmed_credentials_and_only_reports_a_hint() {
        let Byok { service, .. } = byok().await;

        let settings = service
            .save_credentials(&input("  5f1a2b3c4d5e6f7a8b9c0d1e ", "sandbox_secret_123"))
            .await
            .unwrap();

        assert!(settings.configured);
        assert_eq!(settings.environment, Some(PlaidEnvironment::Sandbox));
        assert_eq!(settings.client_id_hint.as_deref(), Some("…0d1e"));

        let credentials = service.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.client_id, "5f1a2b3c4d5e6f7a8b9c0d1e");
        assert_eq!(credentials.secret.expose(), "sandbox_secret_123");
    }

    #[tokio::test]
    async fn keys_go_to_the_secret_store_and_environment_to_settings() {
        let Byok {
            service,
            secrets,
            settings,
            ..
        } = byok().await;

        service
            .save_credentials(&input("client", "secret"))
            .await
            .unwrap();

        let environment = settings
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap();
        assert_eq!(environment.as_deref(), Some("sandbox"));

        let secret = secrets.get(SecretKey::PlaidSecret).await.unwrap().unwrap();
        assert_eq!(secret.expose(), "secret");
    }

    #[tokio::test]
    async fn rejects_blank_or_malformed_keys() {
        let Byok { service, .. } = byok().await;

        assert!(service
            .save_credentials(&input("", "secret"))
            .await
            .is_err());
        assert!(service
            .save_credentials(&input("client", "  "))
            .await
            .is_err());
        assert!(service
            .save_credentials(&input("client id", "secret"))
            .await
            .is_err());
        assert!(service
            .save_credentials(&input("client", &"a".repeat(MAX_KEY_LENGTH + 1)))
            .await
            .is_err());

        assert!(!service.get_settings().await.unwrap().configured);
    }

    #[tokio::test]
    async fn clearing_removes_keys_and_environment() {
        let Byok {
            service, settings, ..
        } = byok().await;
        service
            .save_credentials(&input("client", "secret"))
            .await
            .unwrap();

        service.clear_credentials().await.unwrap();

        assert!(service.credentials().await.unwrap().is_none());
        assert!(settings
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn missing_environment_reads_as_unconfigured() {
        let Byok {
            service, settings, ..
        } = byok().await;
        service
            .save_credentials(&input("client", "secret"))
            .await
            .unwrap();

        settings
            .delete_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap();

        assert!(!service.get_settings().await.unwrap().configured);
    }

    #[tokio::test]
    async fn unknown_stored_environment_is_an_error() {
        let Byok {
            service, settings, ..
        } = byok().await;
        service
            .save_credentials(&input("client", "secret"))
            .await
            .unwrap();

        settings
            .set_setting(SettingKey::PlaidEnvironment, "development")
            .await
            .unwrap();

        assert!(service.credentials().await.is_err());
    }

    #[tokio::test]
    async fn managed_mode_reports_configuration_without_details() {
        let service = managed(
            &[
                ("KAURI_PLAID_CLIENT_ID", "client"),
                ("KAURI_PLAID_SECRET", "secret"),
            ],
            Some(PlaidEnvironment::Production),
        );

        let settings = service.get_settings().await.unwrap();

        assert_eq!(settings.mode, PlaidCredentialMode::Managed);
        assert!(settings.configured);
        assert!(settings.environment.is_none());
        assert!(settings.client_id_hint.is_none());

        let credentials = service.credentials().await.unwrap().unwrap();
        assert_eq!(credentials.environment, PlaidEnvironment::Production);
    }

    #[tokio::test]
    async fn managed_mode_without_full_config_is_unconfigured() {
        let keys_only = managed(
            &[
                ("KAURI_PLAID_CLIENT_ID", "client"),
                ("KAURI_PLAID_SECRET", "secret"),
            ],
            None,
        );
        let environment_only = managed(
            &[("KAURI_PLAID_CLIENT_ID", "client")],
            Some(PlaidEnvironment::Sandbox),
        );

        assert!(!keys_only.get_settings().await.unwrap().configured);
        assert!(!environment_only.get_settings().await.unwrap().configured);
    }

    #[tokio::test]
    async fn managed_mode_rejects_changes() {
        let service = managed(&[], Some(PlaidEnvironment::Sandbox));

        assert!(service
            .save_credentials(&input("client", "secret"))
            .await
            .is_err());
        assert!(service.clear_credentials().await.is_err());
    }

    #[tokio::test]
    async fn keys_plaid_rejects_are_not_stored() {
        let Byok {
            service,
            api,
            settings,
            ..
        } = byok().await;
        api.rejects_keys.store(true, Ordering::SeqCst);

        let error = service
            .save_credentials(&input("client", "wrong-secret"))
            .await
            .unwrap_err();

        assert!(error.message.contains("didn't accept these keys"));
        assert!(service.credentials().await.unwrap().is_none());
        assert!(settings
            .get_setting(SettingKey::PlaidEnvironment)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn link_tokens_require_saved_keys() {
        let Byok { service, .. } = byok().await;
        let unconfigured_server = managed(&[], None);

        let byok_error = service.create_link_token("local").await.unwrap_err();
        let managed_error = unconfigured_server
            .create_link_token("user-1")
            .await
            .unwrap_err();

        assert!(byok_error.message.contains("Add your Plaid keys"));
        assert!(managed_error.message.contains("aren't available"));
    }

    #[tokio::test]
    async fn creates_link_tokens_with_stored_keys_for_the_given_user() {
        let Byok { service, api, .. } = byok().await;
        service
            .save_credentials(&input("client", "secret"))
            .await
            .unwrap();

        let token = service.create_link_token("local").await.unwrap();

        assert_eq!(token.link_token, "link-sandbox-token");

        let requests = api.link_requests.lock().unwrap();
        let (client_id, request) = &requests[0];
        assert_eq!(client_id, "client");
        assert_eq!(request.client_user_id, "local");
        assert_eq!(request.products, vec![PlaidProduct::Transactions]);
        assert_eq!(request.transactions_days_requested, 730);

        let verified = api.verified_country_codes.lock().unwrap();
        assert_eq!(verified[0], request.country_codes);
    }

    #[tokio::test]
    async fn managed_mode_creates_link_tokens_with_server_keys() {
        let service = managed(
            &[
                ("KAURI_PLAID_CLIENT_ID", "client"),
                ("KAURI_PLAID_SECRET", "secret"),
            ],
            Some(PlaidEnvironment::Production),
        );

        let token = service.create_link_token("user-1").await.unwrap();

        assert_eq!(token.link_token, "link-production-token");
    }
}
