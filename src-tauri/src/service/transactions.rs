use std::sync::Arc;

use uuid::Uuid;

use super::dates::{validated_date, validated_month};
use crate::error::{AppError, AppResult};
use crate::models::{
    FinanceTransaction, NewTransaction, SyncResult, TransactionQuery, TransactionSource,
    MAX_SAFE_CENTS,
};
use crate::store::{AccountStore, CategoryStore, TransactionStore};

pub struct TransactionService {
    transactions: Arc<dyn TransactionStore>,
    categories: Arc<dyn CategoryStore>,
    accounts: Arc<dyn AccountStore>,
}

impl TransactionService {
    pub fn new(
        transactions: Arc<dyn TransactionStore>,
        categories: Arc<dyn CategoryStore>,
        accounts: Arc<dyn AccountStore>,
    ) -> Self {
        Self {
            transactions,
            categories,
            accounts,
        }
    }

    pub async fn list_transactions(
        &self,
        query: &TransactionQuery,
    ) -> AppResult<Vec<FinanceTransaction>> {
        validated_month(&query.month)?;
        self.transactions.list_transactions(query).await
    }

    pub async fn list_transactions_for_year(
        &self,
        year: i32,
    ) -> AppResult<Vec<FinanceTransaction>> {
        self.transactions.list_transactions_for_year(year).await
    }

    pub async fn create_transaction(&self, input: NewTransaction) -> AppResult<FinanceTransaction> {
        validated_date(&input.date)?;

        let description = input.description.trim().to_string();
        if description.is_empty() {
            return Err(AppError::new("Enter a description."));
        }

        if self
            .accounts
            .find_account(&input.account_id)
            .await?
            .is_none()
        {
            return Err(AppError::new("Choose an account."));
        }

        if input.amount_cents == 0 || input.amount_cents.unsigned_abs() > MAX_SAFE_CENTS as u64 {
            return Err(AppError::new("Enter a valid amount."));
        }

        if let Some(category_id) = &input.category_id {
            self.check_category(category_id).await?;
        }

        let transaction = FinanceTransaction {
            id: Uuid::new_v4().to_string(),
            date: input.date,
            description,
            merchant: input.merchant,
            amount_cents: input.amount_cents,
            status: input.status,
            category_id: input.category_id,
            category_hint: input.category_hint,
            account_id: input.account_id,
            source: TransactionSource::Manual,
        };

        self.transactions.insert_transaction(&transaction).await?;
        Ok(transaction)
    }

    pub async fn update_transaction_category(
        &self,
        transaction_id: &str,
        category_id: Option<&str>,
    ) -> AppResult<FinanceTransaction> {
        if let Some(category_id) = category_id {
            self.check_category(category_id).await?;
        }

        self.transactions
            .set_transaction_category(transaction_id, category_id)
            .await?
            .ok_or_else(|| AppError::new("Transaction not found."))
    }

    async fn check_category(&self, category_id: &str) -> AppResult<()> {
        match self.categories.find_category(category_id).await? {
            Some(_) => Ok(()),
            None => Err(AppError::new("Category not found.")),
        }
    }

    pub async fn sync_transactions(&self) -> AppResult<SyncResult> {
        Ok(SyncResult {
            added: 0,
            message: "No new transactions found".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Account, AccountType, BudgetCategory, CategoryKind, TransactionStatus};
    use crate::store::SqliteStore;

    async fn setup() -> (Arc<SqliteStore>, TransactionService) {
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        let wallet = Account {
            id: "wallet".into(),
            name: "Wallet".into(),
            account_type: AccountType::Cash,
            link: None,
        };
        store.insert_account(&wallet).await.unwrap();

        let service = TransactionService::new(store.clone(), store.clone(), store.clone());
        (store, service)
    }

    async fn add_category(store: &SqliteStore, id: &str, kind: CategoryKind) {
        let category = BudgetCategory {
            id: id.into(),
            name: id.into(),
            kind,
        };
        store.insert_category(&category).await.unwrap();
    }

    fn new_transaction(category_id: Option<&str>, amount_cents: i64) -> NewTransaction {
        NewTransaction {
            date: "2026-12-03".into(),
            description: "Lunch".into(),
            merchant: None,
            amount_cents,
            status: TransactionStatus::Posted,
            category_id: category_id.map(Into::into),
            category_hint: None,
            account_id: "wallet".into(),
        }
    }

    #[tokio::test]
    async fn creates_manual_transactions_with_generated_ids() {
        let (_, service) = setup().await;

        let first = service
            .create_transaction(new_transaction(None, 1_250))
            .await
            .unwrap();
        let second = service
            .create_transaction(new_transaction(None, 1_250))
            .await
            .unwrap();

        assert_eq!(first.source, TransactionSource::Manual);
        assert_ne!(first.id, second.id);
    }

    #[tokio::test]
    async fn rejects_unknown_categories_and_bad_amounts() {
        let (_, service) = setup().await;

        assert!(service
            .create_transaction(new_transaction(Some("missing"), -100))
            .await
            .is_err());
        assert!(service
            .create_transaction(new_transaction(None, 0))
            .await
            .is_err());
        assert!(service
            .create_transaction(new_transaction(None, i64::MIN))
            .await
            .is_err());
        assert!(service
            .create_transaction(new_transaction(None, -MAX_SAFE_CENTS))
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn keeps_the_sign_and_takes_categories_of_either_kind() {
        let (store, service) = setup().await;
        add_category(&store, "groceries", CategoryKind::Expense).await;
        add_category(&store, "salary", CategoryKind::Income).await;

        let refund = service
            .create_transaction(new_transaction(Some("groceries"), 500))
            .await
            .unwrap();
        let reversed_paycheck = service
            .create_transaction(new_transaction(Some("salary"), -40_000))
            .await
            .unwrap();

        assert_eq!(refund.amount_cents, 500);
        assert_eq!(reversed_paycheck.amount_cents, -40_000);
        assert!(service
            .update_transaction_category(&refund.id, Some("salary"))
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn recategorizes_only_known_transactions_and_categories() {
        let (store, service) = setup().await;
        add_category(&store, "gas", CategoryKind::Expense).await;
        let created = service
            .create_transaction(new_transaction(None, 100))
            .await
            .unwrap();

        let updated = service
            .update_transaction_category(&created.id, Some("gas"))
            .await
            .unwrap();
        assert_eq!(updated.category_id.as_deref(), Some("gas"));

        let cleared = service
            .update_transaction_category(&created.id, None)
            .await
            .unwrap();
        assert_eq!(cleared.category_id, None);

        assert!(service
            .update_transaction_category(&created.id, Some("missing"))
            .await
            .is_err());
        assert!(service
            .update_transaction_category("missing", None)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn sync_reports_no_new_transactions() {
        let (_, service) = setup().await;

        assert_eq!(service.sync_transactions().await.unwrap().added, 0);
    }

    #[tokio::test]
    async fn rejects_invalid_dates_and_blank_text() {
        let (_, service) = setup().await;

        let mut bad_date = new_transaction(None, 100);
        bad_date.date = "2026-12-5".into();
        assert!(service.create_transaction(bad_date).await.is_err());

        let mut blank_description = new_transaction(None, 100);
        blank_description.description = "   ".into();
        assert!(service.create_transaction(blank_description).await.is_err());

        let mut unknown_account = new_transaction(None, 100);
        unknown_account.account_id = "missing".into();
        assert!(service.create_transaction(unknown_account).await.is_err());
    }

    #[tokio::test]
    async fn trims_descriptions_and_rejects_malformed_months_when_listing() {
        let (_, service) = setup().await;

        let mut padded = new_transaction(None, 100);
        padded.description = "  Lunch  ".into();
        let created = service.create_transaction(padded).await.unwrap();
        assert_eq!(created.description, "Lunch");

        let query = TransactionQuery {
            month: "".into(),
            query: "".into(),
            direction: None,
            source: None,
            category_id: None,
        };
        assert!(service.list_transactions(&query).await.is_err());
    }
}
