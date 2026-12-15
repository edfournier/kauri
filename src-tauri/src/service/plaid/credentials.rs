use std::sync::Arc;

use crate::clients::plaid::PlaidCredentials;
use crate::error::{AppError, AppResult};
use crate::models::PlaidEnvironment;
use crate::secrets::{SecretKey, SecretStore};
use crate::store::{SettingKey, SettingsStore};

pub struct PlaidCredentialSource {
    pub(super) secrets: Arc<dyn SecretStore>,
    pub(super) settings: Arc<dyn SettingsStore>,
}

impl PlaidCredentialSource {
    pub fn new(secrets: Arc<dyn SecretStore>, settings: Arc<dyn SettingsStore>) -> Self {
        Self { secrets, settings }
    }

    async fn environment(&self) -> AppResult<Option<PlaidEnvironment>> {
        let Some(value) = self.settings.get_setting(SettingKey::PlaidEnvironment).await? else {
            return Ok(None);
        };

        PlaidEnvironment::parse(&value)
            .map(Some)
            .ok_or_else(|| AppError::internal(format!("unknown Plaid environment {value:?}")))
    }

    pub async fn credentials(&self) -> AppResult<Option<PlaidCredentials>> {
        let client_id = self.secrets.get(&SecretKey::PlaidClientId).await?;
        let secret = self.secrets.get(&SecretKey::PlaidSecret).await?;
        let environment = self.environment().await?;

        let (Some(client_id), Some(secret), Some(environment)) = (client_id, secret, environment) else {
            return Ok(None);
        };

        Ok(Some(PlaidCredentials {
            client_id: client_id.expose().to_string(),
            secret,
            environment,
        }))
    }

    pub(super) async fn credentials_for(&self, environment: PlaidEnvironment) -> AppResult<Option<PlaidCredentials>> {
        let credentials = self.credentials().await?;
        Ok(credentials.filter(|credentials| credentials.environment == environment))
    }

    pub(super) async fn required_credentials(&self) -> AppResult<PlaidCredentials> {
        self.credentials()
            .await?
            .ok_or_else(|| AppError::new("Add your Plaid keys in Settings first."))
    }
}
