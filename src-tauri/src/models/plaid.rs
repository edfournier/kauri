use serde::{Deserialize, Serialize};
use specta::Type;

use super::text_enum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum PlaidEnvironment {
    Sandbox,
    Production,
}

text_enum!(PlaidEnvironment {
    Sandbox => "sandbox",
    Production => "production",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum PlaidCredentialMode {
    Byok,
    Managed,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaidSettings {
    pub mode: PlaidCredentialMode,
    pub configured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<PlaidEnvironment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id_hint: Option<String>,
}

#[derive(Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaidCredentialsInput {
    pub client_id: String,
    pub secret: String,
    pub environment: PlaidEnvironment,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaidLinkToken {
    pub link_token: String,
    pub expiration: String,
}

#[derive(Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaidLinkSuccess {
    pub public_token: String,
    #[serde(default)]
    pub institution_id: Option<String>,
    #[serde(default)]
    pub institution_name: Option<String>,
}
