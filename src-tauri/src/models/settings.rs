use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SettingId {
    PlaidEnvironment,
    PlaidClientId,
    PlaidSandboxSecret,
    PlaidProductionSecret,
}

struct SettingSpec {
    name: &'static str,
    secret: bool,
}

impl SettingId {
    pub const ALL: [SettingId; 4] = [
        Self::PlaidEnvironment,
        Self::PlaidClientId,
        Self::PlaidSandboxSecret,
        Self::PlaidProductionSecret,
    ];

    fn spec(self) -> SettingSpec {
        let (name, secret) = match self {
            Self::PlaidEnvironment => ("plaid.environment", false),
            Self::PlaidClientId => ("plaid.client_id", false),
            Self::PlaidSandboxSecret => ("plaid.sandbox_secret", true),
            Self::PlaidProductionSecret => ("plaid.production_secret", true),
        };
        SettingSpec { name, secret }
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn is_secret(self) -> bool {
        self.spec().secret
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub id: SettingId,
    pub secret: bool,
    pub state: SettingState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SettingState {
    Unset,
    Set {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    Unreadable,
}

#[derive(Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SettingChange {
    pub id: SettingId,
    #[serde(default)]
    pub value: Option<String>,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_setting_has_a_unique_name() {
        let names: HashSet<_> = SettingId::ALL.iter().map(|id| id.name()).collect();

        assert_eq!(names.len(), SettingId::ALL.len());
    }

    #[test]
    fn only_plaid_secrets_are_secret() {
        let secret: Vec<_> = SettingId::ALL.into_iter().filter(|id| id.is_secret()).collect();

        assert_eq!(
            secret,
            [SettingId::PlaidSandboxSecret, SettingId::PlaidProductionSecret]
        );
    }
}
