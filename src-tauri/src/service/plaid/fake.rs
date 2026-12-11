use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::clients::plaid::{
    LinkToken, LinkTokenRequest, PlaidAccount, PlaidApi, PlaidApiError, PlaidBalances, PlaidCredentials, PlaidError,
    PlaidResult, PublicTokenExchange, TransactionsSyncPage,
};
use crate::secrets::{KeyringSecretStore, Secret};

#[derive(Default)]
pub struct FakePlaidApi {
    pub rejects_keys: AtomicBool,
    pub verified_country_codes: Mutex<Vec<Vec<String>>>,
    pub link_requests: Mutex<Vec<(String, LinkTokenRequest)>>,
    pub exchanged_public_tokens: Mutex<Vec<String>>,
    pub accounts_fail: AtomicBool,
    pub removed_access_tokens: Mutex<Vec<String>>,
    pub remove_finds_no_item: AtomicBool,
    pub remove_unreachable: AtomicBool,
}

pub fn keyring() -> Arc<KeyringSecretStore> {
    Arc::new(KeyringSecretStore::with_store(
        keyring_core::mock::Store::new().unwrap(),
        "com.kauri.test",
    ))
}

fn plaid_account(account_id: &str, account_type: &str) -> PlaidAccount {
    PlaidAccount {
        account_id: account_id.into(),
        name: format!("Account {account_id}"),
        official_name: None,
        mask: Some("0000".into()),
        account_type: account_type.into(),
        subtype: None,
        balances: PlaidBalances {
            iso_currency_code: Some("USD".into()),
            unofficial_currency_code: None,
        },
    }
}

#[async_trait]
impl PlaidApi for FakePlaidApi {
    async fn verify_credentials(&self, _credentials: &PlaidCredentials, country_codes: &[String]) -> PlaidResult<()> {
        self.verified_country_codes.lock().unwrap().push(country_codes.to_vec());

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
        public_token: &str,
    ) -> PlaidResult<PublicTokenExchange> {
        self.exchanged_public_tokens
            .lock()
            .unwrap()
            .push(public_token.to_string());

        Ok(PublicTokenExchange {
            access_token: Secret::new("access-sandbox-1"),
            item_id: "item-1".into(),
        })
    }

    async fn get_accounts(
        &self,
        _credentials: &PlaidCredentials,
        _access_token: &Secret,
    ) -> PlaidResult<Vec<PlaidAccount>> {
        if self.accounts_fail.load(Ordering::SeqCst) {
            return Err(PlaidError::Transport("connection reset".into()));
        }

        let mut checking = plaid_account("checking", "depository");
        checking.subtype = Some("checking".into());

        Ok(vec![
            checking,
            plaid_account("card", "credit"),
            plaid_account("crypto", "other"),
            plaid_account("mortgage", "loan"),
        ])
    }

    async fn sync_transactions(
        &self,
        _credentials: &PlaidCredentials,
        _access_token: &Secret,
        _cursor: Option<&str>,
    ) -> PlaidResult<TransactionsSyncPage> {
        unreachable!("no service syncs transactions yet")
    }

    async fn remove_item(&self, _credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<()> {
        if self.remove_unreachable.load(Ordering::SeqCst) {
            return Err(PlaidError::Transport("connection reset".into()));
        }
        if self.remove_finds_no_item.load(Ordering::SeqCst) {
            return Err(PlaidError::Api(PlaidApiError {
                error_type: "ITEM_ERROR".into(),
                error_code: "ITEM_NOT_FOUND".into(),
                error_message: "the requested item was not found".into(),
                display_message: None,
                request_id: None,
            }));
        }

        self.removed_access_tokens
            .lock()
            .unwrap()
            .push(access_token.expose().to_string());
        Ok(())
    }
}
