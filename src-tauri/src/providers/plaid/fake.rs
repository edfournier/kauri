use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{TimeDelta, Utc};
use futures_util::future::BoxFuture;

use super::api::{PlaidBalances, TransactionsUpdateStatus};
use super::credentials::secret_setting;
use super::PlaidSettingRules;
use super::{
    LinkAddedItem, LinkSession, LinkToken, LinkTokenRequest, PlaidAccount, PlaidApi, PlaidApiError, PlaidCredentials,
    PlaidError, PlaidItem, PlaidResult, PlaidTransaction, PublicTokenExchange, RemovedTransaction,
    TransactionsSyncPage,
};
use crate::models::{PlaidEnvironment, SettingChange, SettingId};
use crate::secrets::{KeyringSecretStore, Secret};
use crate::service::SettingsService;
use crate::settings::SettingStorage;

type LinkSessions = Box<dyn Fn() -> Vec<LinkSession> + Send>;

pub struct FakePlaidApi {
    pub link_lifetime_seconds: AtomicI64,
    pub rejects_keys: AtomicBool,
    pub verified_country_codes: Mutex<Vec<Vec<String>>>,
    pub link_requests: Mutex<Vec<(String, LinkTokenRequest)>>,
    pub link_sessions: Mutex<Option<LinkSessions>>,
    pub link_checks: Mutex<Vec<PlaidEnvironment>>,
    pub link_check_fails: AtomicBool,
    pub exchanged_public_tokens: Mutex<Vec<String>>,
    pub reuses_item: AtomicBool,
    pub accounts_fail: AtomicBool,
    pub item_error: Mutex<Option<PlaidApiError>>,
    pub checked_items: Mutex<Vec<String>>,
    pub removed_access_tokens: Mutex<Vec<String>>,
    pub remove_finds_no_item: AtomicBool,
    pub remove_unreachable: AtomicBool,
    pub sync_pages: Mutex<HashMap<String, VecDeque<PlaidResult<TransactionsSyncPage>>>>,
    pub sync_calls: Mutex<Vec<(String, Option<String>)>>,
    pub during_sync: Mutex<VecDeque<BoxFuture<'static, ()>>>,
}

impl Default for FakePlaidApi {
    fn default() -> Self {
        Self {
            link_lifetime_seconds: AtomicI64::new(1800),
            rejects_keys: Default::default(),
            verified_country_codes: Default::default(),
            link_requests: Default::default(),
            link_sessions: Default::default(),
            link_checks: Default::default(),
            link_check_fails: Default::default(),
            exchanged_public_tokens: Default::default(),
            reuses_item: Default::default(),
            accounts_fail: Default::default(),
            item_error: Default::default(),
            checked_items: Default::default(),
            removed_access_tokens: Default::default(),
            remove_finds_no_item: Default::default(),
            remove_unreachable: Default::default(),
            sync_pages: Default::default(),
            sync_calls: Default::default(),
            during_sync: Default::default(),
        }
    }
}

impl FakePlaidApi {
    pub fn set_link_sessions(&self, sessions: impl Fn() -> Vec<LinkSession> + Send + 'static) {
        *self.link_sessions.lock().unwrap() = Some(Box::new(sessions));
    }

    pub fn queue_sync(&self, access_token: &str, page: PlaidResult<TransactionsSyncPage>) {
        self.sync_pages
            .lock()
            .unwrap()
            .entry(access_token.to_string())
            .or_default()
            .push_back(page);
    }

    pub fn run_during_sync(&self, work: BoxFuture<'static, ()>) {
        self.during_sync.lock().unwrap().push_back(work);
    }

    pub fn sync_cursors(&self, access_token: &str) -> Vec<Option<String>> {
        self.sync_calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(token, _)| token == access_token)
            .map(|(_, cursor)| cursor.clone())
            .collect()
    }
}

pub fn link_session(ended: bool, added_item: Option<LinkAddedItem>) -> LinkSession {
    LinkSession {
        ended,
        exited: ended && added_item.is_none(),
        error: None,
        added_item,
    }
}

pub fn added_item(public_token: &str) -> LinkAddedItem {
    LinkAddedItem {
        public_token: Secret::new(public_token),
        institution_id: Some("ins_109508".into()),
        institution_name: Some("  First Platypus Bank ".into()),
    }
}

pub fn api_error(code: &str) -> PlaidError {
    PlaidError::Api(item_error(code))
}

pub fn item_error(code: &str) -> PlaidApiError {
    PlaidApiError {
        error_type: "ITEM_ERROR".into(),
        error_code: code.into(),
        error_message: code.to_lowercase(),
        display_message: None,
        request_id: None,
    }
}

pub fn plaid_transaction(transaction_id: &str, account_id: &str, date: &str, amount_cents: i64) -> PlaidTransaction {
    PlaidTransaction {
        transaction_id: transaction_id.into(),
        account_id: account_id.into(),
        amount_cents,
        iso_currency_code: Some("USD".into()),
        unofficial_currency_code: None,
        date: date.into(),
        authorized_date: None,
        name: format!("Purchase {transaction_id}"),
        merchant_name: None,
        pending: false,
        pending_transaction_id: None,
        payment_channel: None,
        personal_finance_category: None,
    }
}

pub fn sync_page(
    added: Vec<PlaidTransaction>,
    removed: &[(&str, &str)],
    next_cursor: &str,
    has_more: bool,
) -> TransactionsSyncPage {
    TransactionsSyncPage {
        added,
        modified: Vec::new(),
        removed: removed
            .iter()
            .map(|(transaction_id, account_id)| RemovedTransaction {
                transaction_id: transaction_id.to_string(),
                account_id: account_id.to_string(),
            })
            .collect(),
        next_cursor: next_cursor.into(),
        has_more,
        accounts: Vec::new(),
        transactions_update_status: TransactionsUpdateStatus::HistoricalUpdateComplete,
    }
}

pub fn keyring() -> Arc<KeyringSecretStore> {
    Arc::new(KeyringSecretStore::with_store(
        keyring_core::mock::Store::new().unwrap(),
        "com.kauri.test",
    ))
}

pub fn plaid_settings(storage: Arc<SettingStorage>, api: Arc<FakePlaidApi>) -> SettingsService {
    SettingsService::new(storage, vec![Arc::new(PlaidSettingRules::new(api))]).unwrap()
}

pub fn change(id: SettingId, value: &str) -> SettingChange {
    SettingChange {
        id,
        value: Some(value.into()),
    }
}

pub fn clear(id: SettingId) -> SettingChange {
    SettingChange { id, value: None }
}

pub fn no_plaid_keys() -> Vec<SettingChange> {
    [
        SettingId::PlaidEnvironment,
        SettingId::PlaidClientId,
        SettingId::PlaidSandboxSecret,
        SettingId::PlaidProductionSecret,
    ]
    .map(clear)
    .to_vec()
}

pub fn plaid_keys(environment: PlaidEnvironment, secret: &str) -> Vec<SettingChange> {
    vec![
        change(SettingId::PlaidEnvironment, environment.as_str()),
        change(SettingId::PlaidClientId, "client"),
        change(secret_setting(environment), secret),
    ]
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

        let link_token = format!("link-{}-token", credentials.environment.as_str());
        Ok(LinkToken {
            hosted_link_url: format!("https://secure.plaid.test/{link_token}"),
            link_token: Secret::new(link_token),
            expiration: Utc::now() + TimeDelta::seconds(self.link_lifetime_seconds.load(Ordering::SeqCst)),
        })
    }

    async fn get_link_sessions(
        &self,
        credentials: &PlaidCredentials,
        _link_token: &Secret,
    ) -> PlaidResult<Vec<LinkSession>> {
        self.link_checks.lock().unwrap().push(credentials.environment);
        tokio::task::yield_now().await;

        if self.link_check_fails.load(Ordering::SeqCst) {
            return Err(PlaidError::Transport("connection reset".into()));
        }

        let sessions = self.link_sessions.lock().unwrap();
        Ok(sessions.as_ref().map(|sessions| sessions()).unwrap_or_default())
    }

    async fn exchange_public_token(
        &self,
        _credentials: &PlaidCredentials,
        public_token: &str,
    ) -> PlaidResult<PublicTokenExchange> {
        let mut exchanged = self.exchanged_public_tokens.lock().unwrap();
        exchanged.push(public_token.to_string());

        let number = exchanged.len();
        let item = if self.reuses_item.load(Ordering::SeqCst) {
            1
        } else {
            number
        };
        Ok(PublicTokenExchange {
            access_token: Secret::new(format!("access-sandbox-{number}")),
            item_id: format!("item-{item}"),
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

    async fn get_item(&self, _credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<PlaidItem> {
        self.checked_items
            .lock()
            .unwrap()
            .push(access_token.expose().to_string());

        Ok(PlaidItem {
            error: self.item_error.lock().unwrap().clone(),
        })
    }

    async fn sync_transactions(
        &self,
        _credentials: &PlaidCredentials,
        access_token: &Secret,
        cursor: Option<&str>,
    ) -> PlaidResult<TransactionsSyncPage> {
        let access_token = access_token.expose().to_string();
        self.sync_calls
            .lock()
            .unwrap()
            .push((access_token.clone(), cursor.map(String::from)));

        let during = self.during_sync.lock().unwrap().pop_front();
        if let Some(work) = during {
            work.await;
        }

        let queued = self
            .sync_pages
            .lock()
            .unwrap()
            .get_mut(&access_token)
            .and_then(VecDeque::pop_front);
        queued.unwrap_or_else(|| Ok(sync_page(Vec::new(), &[], cursor.unwrap_or("cursor-0"), false)))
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
