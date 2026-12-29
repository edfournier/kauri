use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use super::{
    LinkAddedItem, LinkPurpose, LinkSession, LinkToken, LinkTokenRequest, PlaidAccount, PlaidApi, PlaidApiError,
    PlaidCredentials, PlaidError, PlaidItem, PlaidProduct, PlaidResult, PublicTokenExchange, TransactionsSyncPage,
};
use crate::models::PlaidEnvironment;
use crate::secrets::Secret;

const API_VERSION: &str = "2020-09-14";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const SYNC_PAGE_SIZE: u16 = 500;

pub struct HttpPlaidClient {
    http: reqwest::Client,
    base_url: Option<String>,
}

#[derive(Serialize)]
struct InstitutionsBody<'a> {
    count: u16,
    offset: u16,
    country_codes: &'a [String],
}

#[derive(Serialize)]
struct LinkTokenBody<'a> {
    client_name: &'a str,
    language: &'a str,
    country_codes: &'a [String],
    user: LinkTokenUser<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    products: Option<&'a [PlaidProduct]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transactions: Option<LinkTokenTransactions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access_token: Option<&'a str>,
    hosted_link: HostedLinkOptions,
}

#[derive(Serialize)]
struct HostedLinkOptions {}

#[derive(Serialize)]
struct LinkTokenUser<'a> {
    client_user_id: &'a str,
}

#[derive(Serialize)]
struct LinkTokenTransactions {
    days_requested: u16,
}

#[derive(Serialize)]
struct LinkTokenGetBody<'a> {
    link_token: &'a str,
}

#[derive(Serialize)]
struct PublicTokenBody<'a> {
    public_token: &'a str,
}

#[derive(Serialize)]
struct AccessTokenBody<'a> {
    access_token: &'a str,
}

#[derive(Serialize)]
struct TransactionsSyncBody<'a> {
    access_token: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    cursor: Option<&'a str>,
    count: u16,
}

#[derive(Deserialize)]
struct LinkTokenResponse {
    link_token: String,
    expiration: DateTime<Utc>,
    hosted_link_url: String,
}

#[derive(Deserialize)]
struct LinkTokenGetResponse {
    link_sessions: Option<Vec<LinkSessionResponse>>,
}

#[derive(Deserialize)]
struct LinkSessionResponse {
    finished_at: Option<String>,
    exit: Option<LinkExitResponse>,
    results: Option<LinkResultsResponse>,
}

#[derive(Deserialize)]
struct LinkExitResponse {
    error: Option<LinkErrorResponse>,
}

#[derive(Deserialize)]
struct LinkErrorResponse {
    display_message: Option<String>,
    error_message: Option<String>,
}

impl LinkErrorResponse {
    fn into_message(self) -> Option<String> {
        [self.display_message, self.error_message]
            .into_iter()
            .flatten()
            .find(|message| !message.trim().is_empty())
    }
}

#[derive(Deserialize)]
struct LinkResultsResponse {
    item_add_results: Option<Vec<ItemAddResponse>>,
}

#[derive(Deserialize)]
struct ItemAddResponse {
    public_token: String,
    institution: Option<LinkInstitutionResponse>,
}

#[derive(Deserialize)]
struct LinkInstitutionResponse {
    institution_id: Option<String>,
    name: Option<String>,
}

impl From<LinkSessionResponse> for LinkSession {
    fn from(session: LinkSessionResponse) -> Self {
        let added_item = session
            .results
            .and_then(|results| results.item_add_results)
            .and_then(|items| items.into_iter().next())
            .map(LinkAddedItem::from);

        Self {
            ended: session.finished_at.is_some() || session.exit.is_some(),
            exited: session.exit.is_some(),
            error: session
                .exit
                .and_then(|exit| exit.error)
                .and_then(LinkErrorResponse::into_message),
            added_item,
        }
    }
}

impl From<ItemAddResponse> for LinkAddedItem {
    fn from(item: ItemAddResponse) -> Self {
        let (institution_id, institution_name) = item
            .institution
            .map(|institution| (institution.institution_id, institution.name))
            .unwrap_or_default();

        Self {
            public_token: Secret::new(item.public_token),
            institution_id,
            institution_name,
        }
    }
}

#[derive(Deserialize)]
struct PublicTokenResponse {
    access_token: String,
    item_id: String,
}

#[derive(Deserialize)]
struct AccountsResponse {
    accounts: Vec<PlaidAccount>,
}

#[derive(Deserialize)]
struct ItemResponse {
    item: PlaidItem,
}

fn transport(error: reqwest::Error) -> PlaidError {
    PlaidError::Transport(error.without_url().to_string())
}

impl HttpPlaidClient {
    pub fn new() -> PlaidResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(transport)?;

        Ok(Self { http, base_url: None })
    }

    #[cfg(test)]
    fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: Some(base_url.into()),
        }
    }

    fn url(&self, environment: PlaidEnvironment, path: &str) -> String {
        let base = match (&self.base_url, environment) {
            (Some(base), _) => base.as_str(),
            (None, PlaidEnvironment::Sandbox) => "https://sandbox.plaid.com",
            (None, PlaidEnvironment::Production) => "https://production.plaid.com",
        };
        format!("{base}{path}")
    }

    async fn post<B: Serialize + Sync, R: DeserializeOwned>(
        &self,
        credentials: &PlaidCredentials,
        path: &str,
        body: &B,
    ) -> PlaidResult<R> {
        let response = self
            .http
            .post(self.url(credentials.environment, path))
            .header("PLAID-CLIENT-ID", &credentials.client_id)
            .header("PLAID-SECRET", credentials.secret.expose())
            .header("Plaid-Version", API_VERSION)
            .json(body)
            .send()
            .await
            .map_err(transport)?;

        let status = response.status();
        let bytes = response.bytes().await.map_err(transport)?;

        if status.is_success() {
            return serde_json::from_slice(&bytes)
                .map_err(|error| PlaidError::UnexpectedResponse(format!("{path}: {error}")));
        }

        match serde_json::from_slice::<PlaidApiError>(&bytes) {
            Ok(error) => Err(PlaidError::Api(error)),
            Err(_) => Err(PlaidError::UnexpectedResponse(format!("{path} returned HTTP {status}"))),
        }
    }
}

#[async_trait]
impl PlaidApi for HttpPlaidClient {
    async fn verify_credentials(&self, credentials: &PlaidCredentials, country_codes: &[String]) -> PlaidResult<()> {
        let body = InstitutionsBody {
            count: 1,
            offset: 0,
            country_codes,
        };

        self.post::<_, IgnoredAny>(credentials, "/institutions/get", &body)
            .await?;
        Ok(())
    }

    async fn create_link_token(
        &self,
        credentials: &PlaidCredentials,
        request: &LinkTokenRequest,
    ) -> PlaidResult<LinkToken> {
        let (products, transactions, access_token) = match &request.purpose {
            LinkPurpose::AddItem {
                products,
                transactions_days_requested,
            } => {
                let transactions = LinkTokenTransactions {
                    days_requested: *transactions_days_requested,
                };
                (Some(products.as_slice()), Some(transactions), None)
            }
            LinkPurpose::RepairItem { access_token } => (None, None, Some(access_token.expose())),
        };

        let body = LinkTokenBody {
            client_name: &request.client_name,
            language: &request.language,
            country_codes: &request.country_codes,
            user: LinkTokenUser {
                client_user_id: &request.client_user_id,
            },
            products,
            transactions,
            access_token,
            hosted_link: HostedLinkOptions {},
        };

        let response: LinkTokenResponse = self.post(credentials, "/link/token/create", &body).await?;

        Ok(LinkToken {
            link_token: Secret::new(response.link_token),
            expiration: response.expiration,
            hosted_link_url: response.hosted_link_url,
        })
    }

    async fn get_link_sessions(
        &self,
        credentials: &PlaidCredentials,
        link_token: &Secret,
    ) -> PlaidResult<Vec<LinkSession>> {
        let body = LinkTokenGetBody {
            link_token: link_token.expose(),
        };

        let response: LinkTokenGetResponse = self.post(credentials, "/link/token/get", &body).await?;

        let sessions = response.link_sessions.unwrap_or_default();
        Ok(sessions.into_iter().map(LinkSession::from).collect())
    }

    async fn exchange_public_token(
        &self,
        credentials: &PlaidCredentials,
        public_token: &str,
    ) -> PlaidResult<PublicTokenExchange> {
        let body = PublicTokenBody { public_token };

        let response: PublicTokenResponse = self.post(credentials, "/item/public_token/exchange", &body).await?;

        Ok(PublicTokenExchange {
            access_token: Secret::new(response.access_token),
            item_id: response.item_id,
        })
    }

    async fn get_accounts(
        &self,
        credentials: &PlaidCredentials,
        access_token: &Secret,
    ) -> PlaidResult<Vec<PlaidAccount>> {
        let body = AccessTokenBody {
            access_token: access_token.expose(),
        };

        let response: AccountsResponse = self.post(credentials, "/accounts/get", &body).await?;
        Ok(response.accounts)
    }

    async fn get_item(&self, credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<PlaidItem> {
        let body = AccessTokenBody {
            access_token: access_token.expose(),
        };

        let response: ItemResponse = self.post(credentials, "/item/get", &body).await?;
        Ok(response.item)
    }

    async fn sync_transactions(
        &self,
        credentials: &PlaidCredentials,
        access_token: &Secret,
        cursor: Option<&str>,
    ) -> PlaidResult<TransactionsSyncPage> {
        let body = TransactionsSyncBody {
            access_token: access_token.expose(),
            cursor,
            count: SYNC_PAGE_SIZE,
        };

        self.post(credentials, "/transactions/sync", &body).await
    }

    async fn remove_item(&self, credentials: &PlaidCredentials, access_token: &Secret) -> PlaidResult<()> {
        let body = AccessTokenBody {
            access_token: access_token.expose(),
        };

        self.post::<_, IgnoredAny>(credentials, "/item/remove", &body).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::providers::plaid::api::TransactionsUpdateStatus;

    fn credentials() -> PlaidCredentials {
        PlaidCredentials {
            client_id: "client-id".into(),
            secret: Secret::new("sandbox-secret"),
            environment: PlaidEnvironment::Sandbox,
        }
    }

    async fn respond(route: &str, expected_body: serde_json::Value, response: ResponseTemplate) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(route))
            .and(header("PLAID-CLIENT-ID", "client-id"))
            .and(header("PLAID-SECRET", "sandbox-secret"))
            .and(header("Plaid-Version", API_VERSION))
            .and(body_json(expected_body))
            .respond_with(response)
            .expect(1)
            .mount(&server)
            .await;
        server
    }

    fn countries(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| code.to_string()).collect()
    }

    fn ok(body: serde_json::Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(body)
    }

    #[test]
    fn environments_map_to_plaid_hosts() {
        let client = HttpPlaidClient::new().unwrap();

        assert_eq!(
            client.url(PlaidEnvironment::Sandbox, "/item/remove"),
            "https://sandbox.plaid.com/item/remove"
        );
        assert_eq!(
            client.url(PlaidEnvironment::Production, "/item/remove"),
            "https://production.plaid.com/item/remove"
        );
    }

    #[tokio::test]
    async fn verifies_credentials_with_a_minimal_institutions_call() {
        let server = respond(
            "/institutions/get",
            json!({ "count": 1, "offset": 0, "country_codes": ["US", "CA"] }),
            ok(json!({ "institutions": [], "total": 0, "request_id": "req" })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());

        client
            .verify_credentials(&credentials(), &countries(&["US", "CA"]))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn parses_plaid_errors_and_detects_invalid_keys() {
        let server = respond(
            "/institutions/get",
            json!({ "count": 1, "offset": 0, "country_codes": ["US"] }),
            ResponseTemplate::new(400).set_body_json(json!({
                "error_type": "INVALID_INPUT",
                "error_code": "INVALID_API_KEYS",
                "error_message": "invalid client_id or secret provided",
                "display_message": null,
                "request_id": "req-1"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let error = client
            .verify_credentials(&credentials(), &countries(&["US"]))
            .await
            .unwrap_err();

        assert!(error.is_invalid_api_keys());
        let PlaidError::Api(api_error) = error else {
            panic!("expected an API error");
        };
        assert_eq!(api_error.request_id.as_deref(), Some("req-1"));
    }

    #[tokio::test]
    async fn non_json_failures_are_unexpected_responses() {
        let server = respond(
            "/institutions/get",
            json!({ "count": 1, "offset": 0, "country_codes": ["US"] }),
            ResponseTemplate::new(502).set_body_string("Bad Gateway"),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let error = client
            .verify_credentials(&credentials(), &countries(&["US"]))
            .await
            .unwrap_err();

        assert!(matches!(error, PlaidError::UnexpectedResponse(_)));
        assert!(!error.is_invalid_api_keys());
    }

    #[tokio::test]
    async fn creates_link_tokens() {
        let server = respond(
            "/link/token/create",
            json!({
                "client_name": "Kauri",
                "language": "en",
                "country_codes": ["US"],
                "user": { "client_user_id": "local" },
                "products": ["transactions"],
                "transactions": { "days_requested": 730 },
                "hosted_link": {}
            }),
            ok(json!({
                "link_token": "link-sandbox-123",
                "expiration": "2026-12-07T02:00:00Z",
                "hosted_link_url": "https://secure.plaid.com/hl/abc",
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let request = LinkTokenRequest {
            client_name: "Kauri".into(),
            client_user_id: "local".into(),
            language: "en".into(),
            country_codes: countries(&["US"]),
            purpose: LinkPurpose::AddItem {
                products: vec![PlaidProduct::Transactions],
                transactions_days_requested: 730,
            },
        };

        let token = client.create_link_token(&credentials(), &request).await.unwrap();

        assert_eq!(token.link_token.expose(), "link-sandbox-123");
        assert_eq!(token.expiration.to_rfc3339(), "2026-12-07T02:00:00+00:00");
        assert_eq!(token.hosted_link_url, "https://secure.plaid.com/hl/abc");
    }

    #[tokio::test]
    async fn repairs_an_item_with_its_access_token_and_no_products() {
        let server = respond(
            "/link/token/create",
            json!({
                "client_name": "Kauri",
                "language": "en",
                "country_codes": ["US"],
                "user": { "client_user_id": "local" },
                "access_token": "access-sandbox-1",
                "hosted_link": {}
            }),
            ok(json!({
                "link_token": "link-sandbox-123",
                "expiration": "2026-12-07T02:00:00Z",
                "hosted_link_url": "https://secure.plaid.com/hl/abc",
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let request = LinkTokenRequest {
            client_name: "Kauri".into(),
            client_user_id: "local".into(),
            language: "en".into(),
            country_codes: countries(&["US"]),
            purpose: LinkPurpose::RepairItem {
                access_token: Secret::new("access-sandbox-1"),
            },
        };

        client.create_link_token(&credentials(), &request).await.unwrap();
    }

    #[tokio::test]
    async fn reads_whether_an_item_has_an_error() {
        let healthy = json!({ "item_id": "item-1", "error": null });
        let broken = json!({
            "item_id": "item-1",
            "error": {
                "error_type": "ITEM_ERROR",
                "error_code": "ITEM_LOGIN_REQUIRED",
                "error_message": "the login details of this item have changed",
                "display_message": null
            }
        });

        for (item, expected) in [(healthy, None), (broken, Some("ITEM_LOGIN_REQUIRED"))] {
            let server = respond(
                "/item/get",
                json!({ "access_token": "access-sandbox-1" }),
                ok(json!({ "item": item, "request_id": "req" })),
            )
            .await;

            let client = HttpPlaidClient::with_base_url(server.uri());
            let item = client
                .get_item(&credentials(), &Secret::new("access-sandbox-1"))
                .await
                .unwrap();

            assert_eq!(item.error.map(|error| error.error_code).as_deref(), expected);
        }
    }

    #[tokio::test]
    async fn reads_link_sessions() {
        let server = respond(
            "/link/token/get",
            json!({ "link_token": "link-sandbox-123" }),
            ok(json!({
                "link_token": "link-sandbox-123",
                "link_sessions": [
                    { "link_session_id": "open", "started_at": "2026-12-07T01:00:00Z", "finished_at": null },
                    {
                        "link_session_id": "exited",
                        "finished_at": "2026-12-07T01:05:00Z",
                        "exit": { "error": null, "metadata": { "status": "requires_credentials" } },
                        "results": { "item_add_results": [] }
                    },
                    {
                        "link_session_id": "failed",
                        "finished_at": "2026-12-07T01:07:00Z",
                        "exit": {
                            "error": {
                                "error_type": "INSTITUTION_ERROR",
                                "error_code": "INSTITUTION_DOWN",
                                "error_message": "this institution is not currently responding",
                                "display_message": ""
                            },
                            "metadata": {}
                        }
                    },
                    {
                        "link_session_id": "added",
                        "finished_at": "2026-12-07T01:10:00Z",
                        "exit": null,
                        "results": {
                            "item_add_results": [{
                                "public_token": "public-sandbox-1",
                                "accounts": [],
                                "institution": { "institution_id": "ins_1", "name": "First Platypus Bank" }
                            }]
                        }
                    }
                ],
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let sessions = client
            .get_link_sessions(&credentials(), &Secret::new("link-sandbox-123"))
            .await
            .unwrap();

        let ended: Vec<_> = sessions.iter().map(|session| session.ended).collect();
        assert_eq!(ended, [false, true, true, true]);
        assert!(sessions[..3].iter().all(|session| session.added_item.is_none()));

        let errors: Vec<_> = sessions.iter().map(|session| session.error.as_deref()).collect();
        assert_eq!(
            errors,
            [None, None, Some("this institution is not currently responding"), None]
        );

        let item = sessions[3].added_item.as_ref().unwrap();
        assert_eq!(item.public_token.expose(), "public-sandbox-1");
        assert_eq!(item.institution_id.as_deref(), Some("ins_1"));
        assert_eq!(item.institution_name.as_deref(), Some("First Platypus Bank"));
    }

    #[tokio::test]
    async fn a_link_nobody_opened_has_no_sessions() {
        let server = respond(
            "/link/token/get",
            json!({ "link_token": "link-sandbox-123" }),
            ok(json!({ "link_token": "link-sandbox-123", "request_id": "req" })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let sessions = client
            .get_link_sessions(&credentials(), &Secret::new("link-sandbox-123"))
            .await
            .unwrap();

        assert!(sessions.is_empty());
    }

    #[tokio::test]
    async fn exchanges_public_tokens_for_secret_access_tokens() {
        let server = respond(
            "/item/public_token/exchange",
            json!({ "public_token": "public-sandbox-1" }),
            ok(json!({
                "access_token": "access-sandbox-1",
                "item_id": "item-1",
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let exchange = client
            .exchange_public_token(&credentials(), "public-sandbox-1")
            .await
            .unwrap();

        assert_eq!(exchange.access_token.expose(), "access-sandbox-1");
        assert_eq!(exchange.item_id, "item-1");
        assert_eq!(format!("{:?}", exchange.access_token), "Secret([redacted])");
    }

    #[tokio::test]
    async fn gets_accounts_with_their_currency() {
        let server = respond(
            "/accounts/get",
            json!({ "access_token": "access-sandbox-1" }),
            ok(json!({
                "accounts": [{
                    "account_id": "acc-1",
                    "name": "Plaid Credit Card",
                    "official_name": null,
                    "mask": "3333",
                    "type": "credit",
                    "subtype": "credit card",
                    "balances": {
                        "available": null,
                        "current": 410.5,
                        "limit": 2000,
                        "iso_currency_code": "USD",
                        "unofficial_currency_code": null
                    }
                }],
                "item": {},
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let accounts = client
            .get_accounts(&credentials(), &Secret::new("access-sandbox-1"))
            .await
            .unwrap();

        let account = &accounts[0];
        assert_eq!(account.account_type, "credit");
        assert_eq!(account.mask.as_deref(), Some("3333"));
        assert_eq!(account.balances.iso_currency_code.as_deref(), Some("USD"));
    }

    #[tokio::test]
    async fn first_sync_omits_the_cursor_and_parses_a_page() {
        let server = respond(
            "/transactions/sync",
            json!({ "access_token": "access-sandbox-1", "count": 500 }),
            ok(json!({
                "added": [{
                    "transaction_id": "txn-1",
                    "account_id": "acc-1",
                    "amount": 12.34,
                    "iso_currency_code": "USD",
                    "unofficial_currency_code": null,
                    "date": "2026-12-01",
                    "authorized_date": "2026-11-30",
                    "name": "STARBUCKS 1234",
                    "merchant_name": "Starbucks",
                    "pending": false,
                    "pending_transaction_id": "txn-0",
                    "payment_channel": "in store",
                    "personal_finance_category": {
                        "primary": "FOOD_AND_DRINK",
                        "detailed": "FOOD_AND_DRINK_COFFEE",
                        "confidence_level": "VERY_HIGH",
                        "version": "v2"
                    },
                    "location": {},
                    "counterparties": []
                }],
                "modified": [],
                "removed": [{ "transaction_id": "txn-0", "account_id": "acc-1" }],
                "next_cursor": "cursor-2",
                "has_more": true,
                "transactions_update_status": "HISTORICAL_UPDATE_COMPLETE",
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let page = client
            .sync_transactions(&credentials(), &Secret::new("access-sandbox-1"), None)
            .await
            .unwrap();

        let transaction = &page.added[0];
        assert_eq!(transaction.amount_cents, 1234);
        assert_eq!(transaction.merchant_name.as_deref(), Some("Starbucks"));
        assert_eq!(transaction.pending_transaction_id.as_deref(), Some("txn-0"));
        assert_eq!(
            transaction
                .personal_finance_category
                .as_ref()
                .and_then(|category| category.primary.as_deref()),
            Some("FOOD_AND_DRINK")
        );
        assert_eq!(page.removed[0].transaction_id, "txn-0");
        assert_eq!(page.next_cursor, "cursor-2");
        assert!(page.has_more);
        assert_eq!(
            page.transactions_update_status,
            TransactionsUpdateStatus::HistoricalUpdateComplete
        );
    }

    #[tokio::test]
    async fn later_syncs_send_the_cursor() {
        let server = respond(
            "/transactions/sync",
            json!({ "access_token": "access-sandbox-1", "cursor": "cursor-2", "count": 500 }),
            ok(json!({
                "added": [],
                "modified": [],
                "removed": [],
                "next_cursor": "cursor-3",
                "has_more": false,
                "request_id": "req"
            })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());
        let page = client
            .sync_transactions(&credentials(), &Secret::new("access-sandbox-1"), Some("cursor-2"))
            .await
            .unwrap();

        assert_eq!(page.next_cursor, "cursor-3");
        assert_eq!(page.transactions_update_status, TransactionsUpdateStatus::Unknown);
    }

    #[tokio::test]
    async fn sync_errors_tell_paging_restarts_and_sign_in_apart() {
        let mut errors = Vec::new();
        for code in ["TRANSACTIONS_SYNC_MUTATION_DURING_PAGINATION", "ITEM_LOGIN_REQUIRED"] {
            let server = respond(
                "/transactions/sync",
                json!({ "access_token": "access-sandbox-1", "count": 500 }),
                ResponseTemplate::new(400).set_body_json(json!({
                    "error_type": "ITEM_ERROR",
                    "error_code": code,
                    "error_message": "sync failed",
                    "request_id": "req"
                })),
            )
            .await;

            let client = HttpPlaidClient::with_base_url(server.uri());
            errors.push(
                client
                    .sync_transactions(&credentials(), &Secret::new("access-sandbox-1"), None)
                    .await
                    .unwrap_err(),
            );
        }

        assert!(errors[0].is_sync_mutation() && !errors[0].is_login_required());
        assert!(errors[1].is_login_required() && !errors[1].is_sync_mutation());
    }

    #[tokio::test]
    async fn removes_items() {
        let server = respond(
            "/item/remove",
            json!({ "access_token": "access-sandbox-1" }),
            ok(json!({ "request_id": "req" })),
        )
        .await;

        let client = HttpPlaidClient::with_base_url(server.uri());

        client
            .remove_item(&credentials(), &Secret::new("access-sandbox-1"))
            .await
            .unwrap();
    }
}
