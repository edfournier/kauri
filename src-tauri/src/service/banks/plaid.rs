use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    BankAccount, BankAccountKind, BankConnection, BankConnectionStatus, BankProvider,
    PlaidEnvironment, PlaidLinkSuccess, PlaidLinkToken,
};
use crate::plaid::{LinkTokenRequest, PlaidAccount, PlaidApi, PlaidCredentials, PlaidProduct};
use crate::secrets::{Secret, SecretKey, SecretStore};
use crate::service::plaid::{country_codes, plaid_error, PlaidCredentialSource};

const LINK_CLIENT_NAME: &str = "Kauri";
const LINK_LANGUAGE: &str = "en";
const LINK_PRODUCTS: [PlaidProduct; 1] = [PlaidProduct::Transactions];
const TRANSACTION_HISTORY_DAYS: u16 = 730;

pub(super) struct NewPlaidBank {
    pub(super) connection: BankConnection,
    credentials: PlaidCredentials,
    access_token: Secret,
}

pub(super) struct PlaidBanks {
    source: Arc<PlaidCredentialSource>,
    api: Arc<dyn PlaidApi>,
    tokens: Arc<dyn SecretStore>,
}

fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(String::from)
}

fn account_kind(account: &PlaidAccount) -> BankAccountKind {
    match (account.account_type.as_str(), account.subtype.as_deref()) {
        ("depository", Some("checking")) => BankAccountKind::Checking,
        ("depository", Some("savings")) => BankAccountKind::Savings,
        ("credit", _) => BankAccountKind::CreditCard,
        ("loan", _) => BankAccountKind::Loan,
        ("investment" | "brokerage", _) => BankAccountKind::Investment,
        _ => BankAccountKind::Other,
    }
}

fn bank_account(connection_id: &str, account: PlaidAccount) -> BankAccount {
    BankAccount {
        id: Uuid::new_v4().to_string(),
        connection_id: connection_id.to_string(),
        account_id: None,
        kind: account_kind(&account),
        external_id: account.account_id,
        name: account.name,
        official_name: account.official_name,
        mask: account.mask,
        iso_currency_code: account.balances.iso_currency_code,
    }
}

impl PlaidBanks {
    pub(super) fn new(
        source: Arc<PlaidCredentialSource>,
        api: Arc<dyn PlaidApi>,
        tokens: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            source,
            api,
            tokens,
        }
    }

    pub(super) async fn create_link_token(
        &self,
        client_user_id: &str,
    ) -> AppResult<PlaidLinkToken> {
        let credentials = self.source.required_credentials().await?;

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

    pub(super) async fn link_bank(
        &self,
        connection_id: &str,
        link: &PlaidLinkSuccess,
    ) -> AppResult<NewPlaidBank> {
        let credentials = self.source.required_credentials().await?;

        let public_token = link.public_token.trim();
        if public_token.is_empty() {
            return Err(AppError::new(
                "Plaid didn't finish connecting the bank. Try connecting again.",
            ));
        }

        let exchange = self
            .api
            .exchange_public_token(&credentials, public_token)
            .await
            .map_err(plaid_error)?;

        let saved = async {
            let accounts = self
                .api
                .get_accounts(&credentials, &exchange.access_token)
                .await
                .map_err(plaid_error)?;

            let token_key = SecretKey::plaid_access_token(connection_id);
            self.tokens.set(&token_key, &exchange.access_token).await?;
            Ok::<_, AppError>(accounts)
        }
        .await;

        let accounts = match saved {
            Ok(accounts) => accounts,
            Err(error) => {
                if let Err(cleanup) = self
                    .api
                    .remove_item(&credentials, &exchange.access_token)
                    .await
                {
                    eprintln!(
                        "couldn't remove Plaid item {} after a failed connection: {cleanup}",
                        exchange.item_id
                    );
                }
                return Err(error);
            }
        };

        let connection = BankConnection {
            id: connection_id.to_string(),
            provider: BankProvider::Plaid {
                environment: credentials.environment,
            },
            external_id: exchange.item_id.clone(),
            institution_id: optional_text(link.institution_id.as_deref()),
            institution_name: optional_text(link.institution_name.as_deref()),
            status: BankConnectionStatus::Connected,
            created_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            last_synced_at: None,
            accounts: accounts
                .into_iter()
                .map(|account| bank_account(connection_id, account))
                .collect(),
        };

        Ok(NewPlaidBank {
            connection,
            credentials,
            access_token: exchange.access_token,
        })
    }

    pub(super) async fn forget(&self, bank: NewPlaidBank) {
        let connection_id = &bank.connection.id;

        if let Err(cleanup) = self
            .api
            .remove_item(&bank.credentials, &bank.access_token)
            .await
        {
            eprintln!("couldn't remove the Plaid item for connection {connection_id}: {cleanup}");
        }

        let token_key = SecretKey::plaid_access_token(connection_id);
        if let Err(cleanup) = self.tokens.delete(&token_key).await {
            eprintln!("couldn't remove the access token for connection {connection_id}: {cleanup}");
        }
    }

    pub(super) async fn disconnect(
        &self,
        connection_id: &str,
        environment: PlaidEnvironment,
    ) -> AppResult<bool> {
        let token_key = SecretKey::plaid_access_token(connection_id);
        let removed = self.remove_item(environment, &token_key).await?;

        self.tokens.delete(&token_key).await?;
        Ok(removed)
    }

    async fn remove_item(
        &self,
        environment: PlaidEnvironment,
        token_key: &SecretKey,
    ) -> AppResult<bool> {
        let credentials = self.source.credentials().await?;
        let access_token = self.tokens.get(token_key).await?;

        let (Some(credentials), Some(access_token)) = (credentials, access_token) else {
            return Ok(false);
        };
        if credentials.environment != environment {
            return Ok(false);
        }

        match self.api.remove_item(&credentials, &access_token).await {
            Ok(()) => Ok(true),
            Err(error) if error.is_item_gone() => Ok(true),
            Err(error) => Err(plaid_error(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plaid::PlaidBalances;

    fn plaid_account(account_type: &str, subtype: Option<&str>) -> PlaidAccount {
        PlaidAccount {
            account_id: "account".into(),
            name: "Account".into(),
            official_name: None,
            mask: None,
            account_type: account_type.into(),
            subtype: subtype.map(String::from),
            balances: PlaidBalances {
                iso_currency_code: None,
                unofficial_currency_code: None,
            },
        }
    }

    #[test]
    fn plaid_account_types_map_to_bank_account_kinds() {
        let kinds: Vec<_> = [
            ("depository", Some("checking")),
            ("depository", Some("savings")),
            ("depository", Some("cd")),
            ("credit", Some("credit card")),
            ("loan", Some("mortgage")),
            ("investment", None),
            ("brokerage", None),
            ("other", None),
        ]
        .into_iter()
        .map(|(account_type, subtype)| account_kind(&plaid_account(account_type, subtype)))
        .collect();

        assert_eq!(
            kinds,
            [
                BankAccountKind::Checking,
                BankAccountKind::Savings,
                BankAccountKind::Other,
                BankAccountKind::CreditCard,
                BankAccountKind::Loan,
                BankAccountKind::Investment,
                BankAccountKind::Investment,
                BankAccountKind::Other,
            ]
        );
    }
}
