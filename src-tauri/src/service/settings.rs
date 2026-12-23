use std::collections::HashSet;
use std::sync::Arc;

use tokio::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::models::{Setting, SettingChange, SettingId, SettingState};
use crate::secrets::Secret;
use crate::settings::{SettingRules, SettingStorage, SettingValues, SettingsUpdate};

pub struct SettingsService {
    storage: Arc<SettingStorage>,
    rules: Vec<Arc<dyn SettingRules>>,
    changes: Mutex<()>,
}

struct PlannedWrite {
    id: SettingId,
    value: Option<Secret>,
    previous: Option<Option<Secret>>,
}

impl SettingsService {
    pub fn new(storage: Arc<SettingStorage>, rules: Vec<Arc<dyn SettingRules>>) -> AppResult<Self> {
        for id in SettingId::ALL {
            let owners = rules.iter().filter(|rules| rules.settings().contains(&id)).count();
            if owners != 1 {
                return Err(AppError::internal(format!(
                    "setting {} has {owners} rule sets instead of one",
                    id.name()
                )));
            }
        }

        Ok(Self {
            storage,
            rules,
            changes: Mutex::new(()),
        })
    }

    pub async fn get_settings(&self) -> AppResult<Vec<Setting>> {
        let mut settings = Vec::with_capacity(SettingId::ALL.len());
        for id in SettingId::ALL {
            let state = match self.storage.get(id).await {
                Ok(None) => SettingState::Unset,
                Ok(Some(value)) => SettingState::Set {
                    value: (!id.is_secret()).then(|| value.expose().to_string()),
                },
                Err(error) => {
                    eprintln!("couldn't read setting {}: {error}", id.name());
                    SettingState::Unreadable
                }
            };
            settings.push(Setting {
                id,
                secret: id.is_secret(),
                state,
            });
        }
        Ok(settings)
    }

    pub async fn update_settings(&self, changes: &[SettingChange]) -> AppResult<Vec<Setting>> {
        let _changes = self.changes.lock().await;

        let mut seen = HashSet::new();
        if !changes.iter().all(|change| seen.insert(change.id)) {
            return Err(AppError::new("Each setting can only be changed once per save."));
        }

        let mut writes = Vec::new();
        for rules in &self.rules {
            let owned: Vec<&SettingChange> = changes
                .iter()
                .filter(|change| rules.settings().contains(&change.id))
                .collect();
            if !owned.is_empty() {
                writes.extend(self.checked_writes(rules.as_ref(), &owned).await?);
            }
        }

        self.apply(&writes).await?;
        self.get_settings().await
    }

    async fn checked_writes(
        &self,
        rules: &dyn SettingRules,
        changes: &[&SettingChange],
    ) -> AppResult<Vec<PlannedWrite>> {
        let mut values = Vec::with_capacity(changes.len());
        for change in changes {
            let value = change
                .value
                .as_deref()
                .map(|value| rules.normalize(change.id, value))
                .transpose()?;
            values.push((change.id, value));
        }

        let mut current = SettingValues::new();
        let mut unreadable = HashSet::new();
        for &id in rules.settings() {
            match self.storage.get(id).await {
                Ok(Some(value)) => {
                    current.insert(id, value);
                }
                Ok(None) => {}
                Err(_) => {
                    unreadable.insert(id);
                }
            }
        }

        let mut proposed: SettingValues = current
            .iter()
            .map(|(id, value)| (*id, Secret::new(value.expose())))
            .collect();
        for (id, value) in &values {
            match value {
                Some(value) => proposed.insert(*id, Secret::new(value.as_str())),
                None => proposed.remove(id),
            };
        }

        let changed = values.iter().map(|(id, _)| *id).collect();
        let update = SettingsUpdate::new(current, proposed, changed);
        rules.check(&update).await?;

        Ok(values
            .into_iter()
            .map(|(id, value)| PlannedWrite {
                id,
                value: value.map(Secret::new),
                previous: (!unreadable.contains(&id)).then(|| update.current(id).map(Secret::new)),
            })
            .collect())
    }

    async fn apply(&self, writes: &[PlannedWrite]) -> AppResult<()> {
        let changes: Vec<_> = writes.iter().map(|write| (write.id, write.value.as_ref())).collect();
        let Err(error) = self.storage.write(&changes).await else {
            return Ok(());
        };

        let previous: Vec<_> = writes
            .iter()
            .filter_map(|write| write.previous.as_ref().map(|value| (write.id, value.as_ref())))
            .collect();
        if let Err(restore_error) = self.storage.write(&previous).await {
            eprintln!("couldn't restore settings after a failed save: {restore_error}");
        }

        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use async_trait::async_trait;

    use super::*;
    use crate::secrets::{KeyringSecretStore, SecretKey, SecretStore};
    use crate::store::{SettingWrite, SettingsStore, SqliteStore};

    struct FlakyValues {
        inner: SqliteStore,
        fail_writes: AtomicBool,
    }

    #[async_trait]
    impl SettingsStore for FlakyValues {
        async fn get_setting(&self, id: SettingId) -> AppResult<Option<String>> {
            self.inner.get_setting(id).await
        }

        async fn write_settings(&self, writes: &[SettingWrite<'_>]) -> AppResult<()> {
            if self.fail_writes.load(Ordering::SeqCst) {
                return Err(AppError::new("Something went wrong with your data."));
            }
            self.inner.write_settings(writes).await
        }
    }

    #[derive(Default)]
    struct FlakySecrets {
        inner: Option<KeyringSecretStore>,
        fail_reads: AtomicBool,
        fail_writes: AtomicBool,
    }

    impl FlakySecrets {
        fn new() -> Self {
            Self {
                inner: Some(KeyringSecretStore::with_store(
                    keyring_core::mock::Store::new().unwrap(),
                    "com.kauri.test",
                )),
                ..Self::default()
            }
        }

        fn inner(&self) -> &KeyringSecretStore {
            self.inner.as_ref().unwrap()
        }
    }

    #[async_trait]
    impl SecretStore for FlakySecrets {
        async fn get(&self, key: &SecretKey) -> AppResult<Option<Secret>> {
            if self.fail_reads.load(Ordering::SeqCst) {
                return Err(AppError::new("Couldn't access the system credential store."));
            }
            self.inner().get(key).await
        }

        async fn set(&self, key: &SecretKey, secret: &Secret) -> AppResult<()> {
            if self.fail_writes.load(Ordering::SeqCst) {
                return Err(AppError::new("Couldn't access the system credential store."));
            }
            self.inner().set(key, secret).await
        }

        async fn delete(&self, key: &SecretKey) -> AppResult<bool> {
            self.inner().delete(key).await
        }
    }

    #[derive(Default)]
    struct TestRules {
        rejects: AtomicBool,
    }

    #[async_trait]
    impl SettingRules for TestRules {
        fn settings(&self) -> &'static [SettingId] {
            &SettingId::ALL
        }

        fn normalize(&self, _id: SettingId, value: &str) -> AppResult<String> {
            let value = value.trim();
            if value.is_empty() {
                return Err(AppError::new("Enter a value."));
            }
            Ok(value.to_string())
        }

        async fn check(&self, _update: &SettingsUpdate) -> AppResult<()> {
            if self.rejects.load(Ordering::SeqCst) {
                return Err(AppError::new("Rejected."));
            }
            Ok(())
        }
    }

    struct Fixture {
        service: SettingsService,
        storage: Arc<SettingStorage>,
        rules: Arc<TestRules>,
        values: Arc<FlakyValues>,
        secrets: Arc<FlakySecrets>,
    }

    async fn fixture() -> Fixture {
        let values = Arc::new(FlakyValues {
            inner: SqliteStore::open_in_memory().await.unwrap(),
            fail_writes: AtomicBool::new(false),
        });
        let secrets = Arc::new(FlakySecrets::new());
        let rules = Arc::new(TestRules::default());
        let storage = Arc::new(SettingStorage::new(values.clone(), secrets.clone()));

        Fixture {
            service: SettingsService::new(storage.clone(), vec![rules.clone()]).unwrap(),
            storage,
            rules,
            values,
            secrets,
        }
    }

    fn set(id: SettingId, value: &str) -> SettingChange {
        SettingChange {
            id,
            value: Some(value.into()),
        }
    }

    fn clear(id: SettingId) -> SettingChange {
        SettingChange { id, value: None }
    }

    fn state(settings: &[Setting], id: SettingId) -> SettingState {
        settings.iter().find(|setting| setting.id == id).unwrap().state.clone()
    }

    fn value(value: &str) -> SettingState {
        SettingState::Set {
            value: Some(value.into()),
        }
    }

    const HIDDEN: SettingState = SettingState::Set { value: None };

    #[tokio::test]
    async fn every_setting_needs_exactly_one_rule_set() {
        let values = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let storage = Arc::new(SettingStorage::new(values, Arc::new(FlakySecrets::new())));

        assert!(SettingsService::new(storage.clone(), Vec::new()).is_err());
        let twice: Vec<Arc<dyn SettingRules>> = vec![Arc::new(TestRules::default()), Arc::new(TestRules::default())];
        assert!(SettingsService::new(storage, twice).is_err());
    }

    #[tokio::test]
    async fn lists_every_setting_and_starts_unset() {
        let settings = fixture().await.service.get_settings().await.unwrap();

        assert_eq!(settings.len(), SettingId::ALL.len());
        assert!(settings.iter().all(|setting| setting.state == SettingState::Unset));
        assert!(settings.iter().all(|setting| setting.secret == setting.id.is_secret()));
    }

    #[tokio::test]
    async fn reports_plain_values_but_never_secret_ones() {
        let Fixture { service, .. } = fixture().await;

        let settings = service
            .update_settings(&[
                set(SettingId::PlaidClientId, "  client "),
                set(SettingId::PlaidSandboxSecret, "secret"),
            ])
            .await
            .unwrap();

        assert_eq!(state(&settings, SettingId::PlaidClientId), value("client"));
        assert_eq!(state(&settings, SettingId::PlaidSandboxSecret), HIDDEN);
    }

    #[tokio::test]
    async fn clearing_removes_a_setting() {
        let Fixture { service, .. } = fixture().await;
        service
            .update_settings(&[set(SettingId::PlaidSandboxSecret, "secret")])
            .await
            .unwrap();

        let settings = service
            .update_settings(&[clear(SettingId::PlaidSandboxSecret)])
            .await
            .unwrap();

        assert_eq!(state(&settings, SettingId::PlaidSandboxSecret), SettingState::Unset);
    }

    #[tokio::test]
    async fn invalid_or_rejected_changes_write_nothing() {
        let Fixture { service, rules, .. } = fixture().await;

        let blank = service
            .update_settings(&[
                set(SettingId::PlaidClientId, "client"),
                set(SettingId::PlaidSandboxSecret, " "),
            ])
            .await;
        rules.rejects.store(true, Ordering::SeqCst);
        let rejected = service
            .update_settings(&[set(SettingId::PlaidClientId, "client")])
            .await;

        assert!(blank.is_err());
        assert!(rejected.is_err());
        let settings = service.get_settings().await.unwrap();
        assert_eq!(state(&settings, SettingId::PlaidClientId), SettingState::Unset);
    }

    #[tokio::test]
    async fn the_same_setting_cannot_change_twice_in_one_save() {
        let Fixture { service, .. } = fixture().await;

        let result = service
            .update_settings(&[set(SettingId::PlaidClientId, "a"), set(SettingId::PlaidClientId, "b")])
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn a_failed_database_write_restores_the_secrets_already_written() {
        let Fixture {
            service,
            storage,
            values,
            ..
        } = fixture().await;
        service
            .update_settings(&[set(SettingId::PlaidSandboxSecret, "old")])
            .await
            .unwrap();
        values.fail_writes.store(true, Ordering::SeqCst);

        let result = service
            .update_settings(&[
                set(SettingId::PlaidSandboxSecret, "new"),
                set(SettingId::PlaidClientId, "client"),
            ])
            .await;

        assert!(result.is_err());
        let secret = storage.get(SettingId::PlaidSandboxSecret).await.unwrap().unwrap();
        assert_eq!(secret.expose(), "old");
        assert!(storage.get(SettingId::PlaidClientId).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_failed_write_restores_the_earlier_values() {
        let Fixture { service, secrets, .. } = fixture().await;
        service
            .update_settings(&[set(SettingId::PlaidClientId, "old")])
            .await
            .unwrap();
        secrets.fail_writes.store(true, Ordering::SeqCst);

        let result = service
            .update_settings(&[
                set(SettingId::PlaidClientId, "new"),
                set(SettingId::PlaidSandboxSecret, "secret"),
            ])
            .await;

        assert!(result.is_err());
        let settings = service.get_settings().await.unwrap();
        assert_eq!(state(&settings, SettingId::PlaidClientId), value("old"));
        assert_eq!(state(&settings, SettingId::PlaidSandboxSecret), SettingState::Unset);
    }

    #[tokio::test]
    async fn an_unreadable_secret_is_reported_and_can_be_replaced() {
        let Fixture { service, secrets, .. } = fixture().await;
        service
            .update_settings(&[set(SettingId::PlaidClientId, "client")])
            .await
            .unwrap();
        secrets.fail_reads.store(true, Ordering::SeqCst);

        let settings = service.get_settings().await.unwrap();
        assert_eq!(state(&settings, SettingId::PlaidClientId), value("client"));
        assert_eq!(
            state(&settings, SettingId::PlaidSandboxSecret),
            SettingState::Unreadable
        );

        service
            .update_settings(&[set(SettingId::PlaidSandboxSecret, "secret")])
            .await
            .unwrap();
        secrets.fail_reads.store(false, Ordering::SeqCst);
        let settings = service.get_settings().await.unwrap();
        assert_eq!(state(&settings, SettingId::PlaidSandboxSecret), HIDDEN);
    }
}
