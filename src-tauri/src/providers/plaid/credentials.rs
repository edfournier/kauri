use std::sync::Arc;

use super::PlaidCredentials;
use crate::error::{AppError, AppResult};
use crate::models::{PlaidEnvironment, SettingId};
use crate::settings::SettingStorage;

pub struct PlaidCredentialSource {
    storage: Arc<SettingStorage>,
}

pub(super) fn secret_setting(environment: PlaidEnvironment) -> SettingId {
    match environment {
        PlaidEnvironment::Sandbox => SettingId::PlaidSandboxSecret,
        PlaidEnvironment::Production => SettingId::PlaidProductionSecret,
    }
}

impl PlaidCredentialSource {
    pub fn new(storage: Arc<SettingStorage>) -> Self {
        Self { storage }
    }

    async fn environment(&self) -> AppResult<Option<PlaidEnvironment>> {
        let Some(value) = self.storage.get(SettingId::PlaidEnvironment).await? else {
            return Ok(None);
        };

        PlaidEnvironment::parse(value.expose())
            .map(Some)
            .ok_or_else(|| AppError::internal(format!("unknown Plaid environment {:?}", value.expose())))
    }

    pub async fn credentials(&self) -> AppResult<Option<PlaidCredentials>> {
        let Some(environment) = self.environment().await? else {
            return Ok(None);
        };

        self.credentials_for(environment).await
    }

    pub(super) async fn credentials_for(&self, environment: PlaidEnvironment) -> AppResult<Option<PlaidCredentials>> {
        let client_id = self.storage.get(SettingId::PlaidClientId).await?;
        let secret = self.storage.get(secret_setting(environment)).await?;

        let (Some(client_id), Some(secret)) = (client_id, secret) else {
            return Ok(None);
        };

        Ok(Some(PlaidCredentials {
            client_id: client_id.expose().to_string(),
            secret,
            environment,
        }))
    }

    pub(super) async fn required_credentials(&self) -> AppResult<PlaidCredentials> {
        self.credentials()
            .await?
            .ok_or_else(|| AppError::new("Add your Plaid credentials in Settings first."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::plaid::fake::keyring;
    use crate::secrets::Secret;
    use crate::store::SqliteStore;

    async fn source() -> (PlaidCredentialSource, Arc<SettingStorage>) {
        let values = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let storage = Arc::new(SettingStorage::new(values, keyring()));
        (PlaidCredentialSource::new(storage.clone()), storage)
    }

    async fn save(storage: &SettingStorage, id: SettingId, value: &str) {
        storage.write(&[(id, Some(&Secret::new(value)))]).await.unwrap();
    }

    #[tokio::test]
    async fn resolves_the_selected_environment() {
        let (source, storage) = source().await;
        save(&storage, SettingId::PlaidEnvironment, "production").await;
        save(&storage, SettingId::PlaidClientId, "client").await;
        save(&storage, SettingId::PlaidSandboxSecret, "sandbox-secret").await;
        save(&storage, SettingId::PlaidProductionSecret, "production-secret").await;

        let credentials = source.credentials().await.unwrap().unwrap();

        assert_eq!(credentials.environment, PlaidEnvironment::Production);
        assert_eq!(credentials.client_id, "client");
        assert_eq!(credentials.secret.expose(), "production-secret");
    }

    #[tokio::test]
    async fn resolves_another_environment_that_has_its_secret() {
        let (source, storage) = source().await;
        save(&storage, SettingId::PlaidEnvironment, "production").await;
        save(&storage, SettingId::PlaidClientId, "client").await;
        save(&storage, SettingId::PlaidSandboxSecret, "sandbox-secret").await;

        let sandbox = source
            .credentials_for(PlaidEnvironment::Sandbox)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(sandbox.secret.expose(), "sandbox-secret");
        assert!(source.credentials().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn incomplete_keys_resolve_to_none() {
        let (source, storage) = source().await;
        assert!(source.credentials().await.unwrap().is_none());

        save(&storage, SettingId::PlaidEnvironment, "sandbox").await;
        save(&storage, SettingId::PlaidSandboxSecret, "secret").await;

        assert!(source.credentials().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn unknown_stored_environment_is_an_error() {
        let (source, storage) = source().await;
        save(&storage, SettingId::PlaidEnvironment, "development").await;

        assert!(source.credentials().await.is_err());
    }
}
