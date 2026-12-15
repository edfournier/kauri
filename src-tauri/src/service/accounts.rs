use std::sync::Arc;

use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{Account, AccountDetails};
use crate::store::AccountStore;

fn validated_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new("Enter an account name."));
    }
    Ok(name)
}

pub struct AccountService {
    accounts: Arc<dyn AccountStore>,
}

impl AccountService {
    pub fn new(accounts: Arc<dyn AccountStore>) -> Self {
        Self { accounts }
    }

    pub async fn list_accounts(&self) -> AppResult<Vec<Account>> {
        self.accounts.list_accounts().await
    }

    pub async fn create_account(&self, details: &AccountDetails) -> AppResult<Account> {
        let name = validated_name(&details.name)?;
        self.ensure_name_is_free(name, None).await?;

        let account = Account {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            account_type: details.account_type,
            link: None,
        };

        self.accounts.insert_account(&account).await?;
        Ok(account)
    }

    pub async fn update_account(&self, account_id: &str, details: &AccountDetails) -> AppResult<Account> {
        let Some(account) = self.accounts.find_account(account_id).await? else {
            return Err(AppError::new("Account not found."));
        };

        let name = validated_name(&details.name)?;
        if account.link.is_some() && name != account.name {
            return Err(AppError::new("A connected account keeps its bank's name."));
        }
        if name != account.name {
            self.ensure_name_is_free(name, Some(account_id)).await?;
        }

        let account = Account {
            name: name.to_string(),
            account_type: details.account_type,
            ..account
        };

        self.accounts.update_account(&account).await?;
        Ok(account)
    }

    pub async fn delete_account(&self, account_id: &str) -> AppResult<()> {
        if !self.accounts.delete_account(account_id).await? {
            return Err(AppError::new("Account not found."));
        }
        Ok(())
    }

    async fn ensure_name_is_free(&self, name: &str, account_id: Option<&str>) -> AppResult<()> {
        let taken = self
            .accounts
            .find_accounts_by_name(name)
            .await?
            .iter()
            .any(|existing| Some(existing.id.as_str()) != account_id);
        if taken {
            return Err(AppError::new("An account with that name already exists."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        AccountType, BankAccount, BankAccountKind, BankConnection, BankConnectionStatus, BankProvider, PlaidEnvironment,
    };
    use crate::store::{BankAccountLinks, BankConnectionStore, BankLinkUpdate, SqliteStore};

    async fn service() -> AccountService {
        AccountService::new(Arc::new(SqliteStore::open_in_memory().await.unwrap()))
    }

    fn details(name: &str, account_type: AccountType) -> AccountDetails {
        AccountDetails {
            name: name.into(),
            account_type,
        }
    }

    #[tokio::test]
    async fn creates_accounts_with_trimmed_unique_names() {
        let service = service().await;

        let wallet = service
            .create_account(&details("  Wallet ", AccountType::Cash))
            .await
            .unwrap();
        assert_eq!(wallet.name, "Wallet");
        assert_eq!(service.list_accounts().await.unwrap(), [wallet]);

        assert!(service
            .create_account(&details("wallet", AccountType::Checking))
            .await
            .is_err());
        assert!(service
            .create_account(&details("   ", AccountType::Cash))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn updates_accounts_keeping_names_unique() {
        let service = service().await;
        let wallet = service
            .create_account(&details("Wallet", AccountType::Cash))
            .await
            .unwrap();
        service
            .create_account(&details("Visa", AccountType::CreditCard))
            .await
            .unwrap();

        let renamed = service
            .update_account(&wallet.id, &details("WALLET", AccountType::Savings))
            .await
            .unwrap();
        assert_eq!(renamed.name, "WALLET");
        assert_eq!(renamed.account_type, AccountType::Savings);

        assert!(service
            .update_account(&wallet.id, &details("visa", AccountType::Cash))
            .await
            .is_err());
        assert!(service
            .update_account("missing", &details("Other", AccountType::Cash))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn connected_accounts_keep_their_bank_name_but_can_change_type() {
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let service = AccountService::new(store.clone());
        store
            .insert_bank_connection(&BankConnection {
                id: "bank".into(),
                provider: BankProvider::Plaid {
                    environment: PlaidEnvironment::Sandbox,
                },
                external_id: "item".into(),
                institution_id: None,
                institution_name: None,
                status: BankConnectionStatus::Connected,
                created_at: "2026-12-10T12:00:00Z".into(),
                last_synced_at: None,
                accounts: vec![BankAccount {
                    id: "bank-checking".into(),
                    connection_id: "bank".into(),
                    account_id: None,
                    external_id: "plaid-checking".into(),
                    name: "Plaid Checking".into(),
                    official_name: None,
                    mask: Some("0000".into()),
                    kind: BankAccountKind::Checking,
                    iso_currency_code: None,
                    import_from: None,
                }],
            })
            .await
            .unwrap();
        store
            .update_bank_links(&BankLinkUpdate {
                new_accounts: vec![Account {
                    id: "checking".into(),
                    name: "Plaid Checking".into(),
                    account_type: AccountType::Checking,
                    link: None,
                }],
                renamed_accounts: Vec::new(),
                links: vec![BankAccountLinks {
                    bank_account_id: "bank-checking".into(),
                    expected_account_id: None,
                    account_id: Some("checking".into()),
                    import_from: Some("2026-11-01".into()),
                }],
                clear_sync_cursor: None,
            })
            .await
            .unwrap();
        service
            .create_account(&details("Wallet", AccountType::Cash))
            .await
            .unwrap();
        store
            .insert_account(&Account {
                id: "manual-twin".into(),
                name: "Plaid Checking".into(),
                account_type: AccountType::Checking,
                link: None,
            })
            .await
            .unwrap();

        let renamed = service
            .update_account("checking", &details("Main checking", AccountType::Checking))
            .await
            .unwrap_err();
        let retyped = service
            .update_account("checking", &details("Plaid Checking", AccountType::Savings))
            .await
            .unwrap();

        assert!(renamed.message.contains("keeps its bank's name"));
        assert_eq!(retyped.name, "Plaid Checking");
        assert_eq!(retyped.account_type, AccountType::Savings);
        assert!(service
            .create_account(&details("plaid checking", AccountType::Cash))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn deletes_only_existing_accounts() {
        let service = service().await;
        let wallet = service
            .create_account(&details("Wallet", AccountType::Cash))
            .await
            .unwrap();

        service.delete_account(&wallet.id).await.unwrap();
        assert!(service.delete_account(&wallet.id).await.is_err());
    }
}
