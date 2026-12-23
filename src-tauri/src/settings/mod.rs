mod storage;

pub use storage::SettingStorage;

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;

use crate::error::AppResult;
use crate::models::SettingId;
use crate::secrets::Secret;

#[async_trait]
pub trait SettingRules: Send + Sync {
    fn settings(&self) -> &'static [SettingId];
    fn normalize(&self, id: SettingId, value: &str) -> AppResult<String>;
    async fn check(&self, update: &SettingsUpdate) -> AppResult<()>;
}

pub type SettingValues = HashMap<SettingId, Secret>;

pub struct SettingsUpdate {
    current: SettingValues,
    proposed: SettingValues,
    changed: HashSet<SettingId>,
}

impl SettingsUpdate {
    pub fn new(current: SettingValues, proposed: SettingValues, changed: HashSet<SettingId>) -> Self {
        Self {
            current,
            proposed,
            changed,
        }
    }

    pub fn current(&self, id: SettingId) -> Option<&str> {
        self.current.get(&id).map(Secret::expose)
    }

    pub fn proposed(&self, id: SettingId) -> Option<&str> {
        self.proposed.get(&id).map(Secret::expose)
    }

    pub fn changed(&self, id: SettingId) -> bool {
        self.changed.contains(&id)
    }
}
