use std::sync::Arc;

use uuid::Uuid;

use super::dates::{days_apart, validated_date, validated_month};
use crate::error::{AppError, AppResult};
use crate::models::{
    FinanceTransaction, TransactionClassification, TransactionDetails, TransactionOwnership, TransactionQuery,
    TransactionSource, TransferCounterpart, MAX_SAFE_CENTS,
};
use crate::store::{AccountStore, CategoryStore, TransactionStore};

const TRANSFER_CANDIDATE_LIMIT: usize = 20;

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

    pub async fn list_transactions(&self, query: &TransactionQuery) -> AppResult<Vec<FinanceTransaction>> {
        validated_month(&query.month)?;
        self.transactions.list_transactions(query).await
    }

    pub async fn create_transaction(&self, details: TransactionDetails) -> AppResult<FinanceTransaction> {
        let transaction = self
            .checked_transaction(Uuid::new_v4().to_string(), details, TransactionSource::Manual, None)
            .await?;

        self.transactions.insert_transaction(&transaction).await?;
        Ok(transaction)
    }

    pub async fn update_transaction(
        &self,
        transaction_id: &str,
        details: TransactionDetails,
    ) -> AppResult<FinanceTransaction> {
        let current = self.find_transaction(transaction_id).await?;
        if current.ownership.is_bank_owned() {
            return Err(bank_owned());
        }

        let transaction = self
            .checked_transaction(
                current.id,
                details,
                current.source,
                current.transfer_counterpart.clone(),
            )
            .await?;
        let keep_link = transaction.transfer
            && transaction.amount_cents == current.amount_cents
            && transaction.account_id == current.account_id;

        if !self.transactions.update_transaction(&transaction, keep_link).await? {
            return Err(self.refusal(transaction_id).await);
        }

        self.find_transaction(transaction_id).await
    }

    pub async fn delete_transaction(&self, transaction_id: &str) -> AppResult<()> {
        let transaction = self.find_transaction(transaction_id).await?;
        if transaction.ownership.is_bank_owned() {
            return Err(bank_owned());
        }

        if !self.transactions.delete_transaction(transaction_id).await? {
            return Err(self.refusal(transaction_id).await);
        }
        Ok(())
    }

    async fn refusal(&self, transaction_id: &str) -> AppError {
        match self.transactions.find_transaction(transaction_id).await {
            Ok(Some(_)) => bank_owned(),
            Ok(None) => transaction_not_found(),
            Err(error) => error,
        }
    }

    pub async fn classify_transaction(
        &self,
        transaction_id: &str,
        classification: &TransactionClassification,
    ) -> AppResult<FinanceTransaction> {
        let (category_id, transfer) = self.classification_columns(classification).await?;

        self.transactions
            .set_transaction_classification(transaction_id, category_id, transfer)
            .await?
            .ok_or_else(transaction_not_found)
    }

    pub async fn list_transfer_candidates(&self, transaction_id: &str) -> AppResult<Vec<FinanceTransaction>> {
        let transaction = self.find_transaction(transaction_id).await?;
        let Some(opposite_cents) = transaction.amount_cents.checked_neg() else {
            return Ok(Vec::new());
        };

        let candidates = self
            .transactions
            .list_transfer_candidates(&transaction.account_id, opposite_cents)
            .await?;

        let mut by_distance = candidates
            .into_iter()
            .map(|candidate| Ok((days_apart(&transaction.date, &candidate.date)?, candidate)))
            .collect::<AppResult<Vec<_>>>()?;
        by_distance.sort_by(|(days, candidate), (other_days, other)| {
            days.cmp(other_days).then_with(|| candidate.id.cmp(&other.id))
        });

        Ok(by_distance
            .into_iter()
            .take(TRANSFER_CANDIDATE_LIMIT)
            .map(|(_, candidate)| candidate)
            .collect())
    }

    pub async fn link_transfer(&self, transaction_id: &str, counterpart_id: &str) -> AppResult<FinanceTransaction> {
        let transaction = self.find_transaction(transaction_id).await?;
        let counterpart = self.find_transaction(counterpart_id).await?;

        if transaction.account_id == counterpart.account_id {
            return Err(AppError::new("Choose a transaction in another account."));
        }

        if transaction.amount_cents.checked_neg() != Some(counterpart.amount_cents) {
            return Err(AppError::new(
                "The other side of a transfer must have the opposite amount.",
            ));
        }

        let already_linked = || AppError::new("One of these transactions is already linked to another transfer.");
        if transaction.transfer_counterpart.is_some() || counterpart.transfer_counterpart.is_some() {
            return Err(already_linked());
        }

        if !self.transactions.link_transfer(transaction_id, counterpart_id).await? {
            return Err(already_linked());
        }

        self.find_transaction(transaction_id).await
    }

    pub async fn unlink_transfer(&self, transaction_id: &str) -> AppResult<FinanceTransaction> {
        let transaction = self.find_transaction(transaction_id).await?;
        if transaction.transfer_counterpart.is_none() {
            return Err(AppError::new("This transfer isn't linked to another transaction."));
        }

        self.transactions.unlink_transfer(transaction_id).await?;
        self.find_transaction(transaction_id).await
    }

    async fn checked_transaction(
        &self,
        id: String,
        details: TransactionDetails,
        source: TransactionSource,
        transfer_counterpart: Option<TransferCounterpart>,
    ) -> AppResult<FinanceTransaction> {
        validated_date(&details.date)?;

        let description = details.description.trim().to_string();
        if description.is_empty() {
            return Err(AppError::new("Enter a description."));
        }

        if self.accounts.find_account(&details.account_id).await?.is_none() {
            return Err(AppError::new("Choose an account."));
        }

        if details.amount_cents == 0 || details.amount_cents.unsigned_abs() > MAX_SAFE_CENTS as u64 {
            return Err(AppError::new("Enter a valid amount."));
        }

        let (category_id, transfer) = self.classification_columns(&details.classification).await?;

        Ok(FinanceTransaction {
            id,
            date: details.date,
            description,
            merchant: details.merchant,
            amount_cents: details.amount_cents,
            status: details.status,
            category_id: category_id.map(Into::into),
            category_hint: details.category_hint,
            account_id: details.account_id,
            source,
            transfer,
            transfer_counterpart,
            ownership: TransactionOwnership::Manual,
        })
    }

    async fn classification_columns<'a>(
        &self,
        classification: &'a TransactionClassification,
    ) -> AppResult<(Option<&'a str>, bool)> {
        match classification {
            TransactionClassification::Uncategorized => Ok((None, false)),
            TransactionClassification::Category(choice) => {
                self.check_category(&choice.category_id).await?;
                Ok((Some(&choice.category_id), false))
            }
            TransactionClassification::Transfer => Ok((None, true)),
        }
    }

    async fn find_transaction(&self, transaction_id: &str) -> AppResult<FinanceTransaction> {
        self.transactions
            .find_transaction(transaction_id)
            .await?
            .ok_or_else(transaction_not_found)
    }

    async fn check_category(&self, category_id: &str) -> AppResult<()> {
        match self.categories.find_category(category_id).await? {
            Some(_) => Ok(()),
            None => Err(AppError::new("Category not found.")),
        }
    }
}

fn bank_owned() -> AppError {
    AppError::new(
        "Your bank provides this transaction, so it can't be edited or deleted. You can still choose its category.",
    )
}

fn transaction_not_found() -> AppError {
    AppError::new("Transaction not found.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Account, AccountType, BudgetCategory, CategoryChoice, CategoryKind, TransactionStatus};
    use crate::store::SqliteStore;

    async fn setup() -> (Arc<SqliteStore>, TransactionService) {
        let store = Arc::new(SqliteStore::open_in_memory().await.unwrap());
        for (id, name) in [("wallet", "Wallet"), ("checking", "Checking"), ("visa", "Visa")] {
            let account = Account {
                id: id.into(),
                name: name.into(),
                account_type: AccountType::Cash,
                link: None,
            };
            store.insert_account(&account).await.unwrap();
        }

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

    fn category(category_id: &str) -> TransactionClassification {
        TransactionClassification::Category(CategoryChoice {
            category_id: category_id.into(),
        })
    }

    fn new_transaction(category_id: Option<&str>, amount_cents: i64) -> TransactionDetails {
        TransactionDetails {
            date: "2026-12-03".into(),
            description: "Lunch".into(),
            merchant: None,
            amount_cents,
            status: TransactionStatus::Posted,
            classification: category_id.map_or(TransactionClassification::Uncategorized, category),
            category_hint: None,
            account_id: "wallet".into(),
        }
    }

    async fn add_in(
        service: &TransactionService,
        account_id: &str,
        date: &str,
        amount_cents: i64,
    ) -> FinanceTransaction {
        let mut input = new_transaction(None, amount_cents);
        input.account_id = account_id.into();
        input.date = date.into();
        service.create_transaction(input).await.unwrap()
    }

    async fn find(store: &SqliteStore, id: &str) -> FinanceTransaction {
        store.find_transaction(id).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn creates_manual_transactions_with_generated_ids() {
        let (_, service) = setup().await;

        let first = service.create_transaction(new_transaction(None, 1_250)).await.unwrap();
        let second = service.create_transaction(new_transaction(None, 1_250)).await.unwrap();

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
        assert!(service.create_transaction(new_transaction(None, 0)).await.is_err());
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
            .classify_transaction(&refund.id, &category("salary"))
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn recategorizes_only_known_transactions_and_categories() {
        let (store, service) = setup().await;
        add_category(&store, "gas", CategoryKind::Expense).await;
        let created = service.create_transaction(new_transaction(None, 100)).await.unwrap();

        let updated = service
            .classify_transaction(&created.id, &category("gas"))
            .await
            .unwrap();
        assert_eq!(updated.category_id.as_deref(), Some("gas"));

        let cleared = service
            .classify_transaction(&created.id, &TransactionClassification::Uncategorized)
            .await
            .unwrap();
        assert_eq!(cleared.category_id, None);

        assert!(service
            .classify_transaction(&created.id, &category("missing"))
            .await
            .is_err());
        assert!(service
            .classify_transaction("missing", &TransactionClassification::Uncategorized)
            .await
            .is_err());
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
            category: None,
        };
        assert!(service.list_transactions(&query).await.is_err());
    }

    #[tokio::test]
    async fn marking_a_transfer_clears_the_category_and_a_category_clears_the_mark() {
        let (store, service) = setup().await;
        add_category(&store, "gas", CategoryKind::Expense).await;
        let created = service
            .create_transaction(new_transaction(Some("gas"), -100))
            .await
            .unwrap();

        let transfer = service
            .classify_transaction(&created.id, &TransactionClassification::Transfer)
            .await
            .unwrap();
        assert!(transfer.transfer);
        assert_eq!(transfer.category_id, None);

        let categorized = service
            .classify_transaction(&created.id, &category("gas"))
            .await
            .unwrap();
        assert!(!categorized.transfer);
        assert_eq!(categorized.category_id.as_deref(), Some("gas"));
    }

    #[tokio::test]
    async fn creates_a_transfer() {
        let (_, service) = setup().await;

        let mut input = new_transaction(None, -5_000);
        input.classification = TransactionClassification::Transfer;
        let created = service.create_transaction(input).await.unwrap();

        assert!(created.transfer);
        assert_eq!(created.category_id, None);
        assert_eq!(created.transfer_counterpart, None);
    }

    #[tokio::test]
    async fn links_both_sides_and_marks_them_as_transfers() {
        let (store, service) = setup().await;
        add_category(&store, "rent", CategoryKind::Expense).await;
        let payment = add_in(&service, "checking", "2026-12-03", -20_000).await;
        let mut received = new_transaction(Some("rent"), 20_000);
        received.account_id = "visa".into();
        let received = service.create_transaction(received).await.unwrap();

        let linked = service.link_transfer(&payment.id, &received.id).await.unwrap();

        let counterpart = linked.transfer_counterpart.unwrap();
        assert!(linked.transfer);
        assert_eq!(counterpart.transaction_id, received.id);
        assert_eq!(counterpart.account_id, "visa");

        let other_side = find(&store, &received.id).await;
        assert!(other_side.transfer);
        assert_eq!(other_side.category_id, None);
        assert_eq!(other_side.transfer_counterpart.unwrap().transaction_id, payment.id);
    }

    #[tokio::test]
    async fn rejects_links_in_the_same_account_with_other_amounts_or_already_linked() {
        let (_, service) = setup().await;
        let payment = add_in(&service, "checking", "2026-12-03", -20_000).await;
        let same_account = add_in(&service, "checking", "2026-12-03", 20_000).await;
        let other_amount = add_in(&service, "visa", "2026-12-03", 19_999).await;
        let same_sign = add_in(&service, "visa", "2026-12-03", -20_000).await;
        let received = add_in(&service, "visa", "2026-12-03", 20_000).await;
        let second_received = add_in(&service, "wallet", "2026-12-03", 20_000).await;

        assert!(service.link_transfer(&payment.id, &same_account.id).await.is_err());
        assert!(service.link_transfer(&payment.id, &payment.id).await.is_err());
        assert!(service.link_transfer(&payment.id, &other_amount.id).await.is_err());
        assert!(service.link_transfer(&payment.id, &same_sign.id).await.is_err());
        assert!(service.link_transfer(&payment.id, "missing").await.is_err());

        service.link_transfer(&payment.id, &received.id).await.unwrap();
        assert!(service.link_transfer(&payment.id, &second_received.id).await.is_err());
        assert!(service.link_transfer(&second_received.id, &received.id).await.is_err());
    }

    #[tokio::test]
    async fn unlinking_or_categorizing_one_side_leaves_one_sided_transfers() {
        let (store, service) = setup().await;
        add_category(&store, "gas", CategoryKind::Expense).await;
        let payment = add_in(&service, "checking", "2026-12-03", -20_000).await;
        let received = add_in(&service, "visa", "2026-12-04", 20_000).await;

        service.link_transfer(&payment.id, &received.id).await.unwrap();
        let unlinked = service.unlink_transfer(&received.id).await.unwrap();
        assert!(unlinked.transfer);
        assert_eq!(unlinked.transfer_counterpart, None);

        let other_side = find(&store, &payment.id).await;
        assert!(other_side.transfer);
        assert_eq!(other_side.transfer_counterpart, None);
        assert!(service.unlink_transfer(&payment.id).await.is_err());

        service.link_transfer(&payment.id, &received.id).await.unwrap();
        service
            .classify_transaction(&payment.id, &category("gas"))
            .await
            .unwrap();
        let left = find(&store, &received.id).await;
        assert!(left.transfer);
        assert_eq!(left.transfer_counterpart, None);
    }

    #[tokio::test]
    async fn lists_unlinked_opposite_amounts_in_other_accounts_closest_date_first() {
        let (_, service) = setup().await;
        let payment = add_in(&service, "checking", "2026-12-10", -20_000).await;
        let far = add_in(&service, "visa", "2026-11-01", 20_000).await;
        let near = add_in(&service, "visa", "2026-12-12", 20_000).await;
        let nearest = add_in(&service, "wallet", "2026-12-09", 20_000).await;
        add_in(&service, "checking", "2026-12-10", 20_000).await;
        add_in(&service, "visa", "2026-12-10", 19_999).await;
        let linked = add_in(&service, "visa", "2026-12-10", 20_000).await;
        let linked_other = add_in(&service, "wallet", "2026-12-10", -20_000).await;
        service.link_transfer(&linked.id, &linked_other.id).await.unwrap();

        let candidates = service.list_transfer_candidates(&payment.id).await.unwrap();

        let ids: Vec<_> = candidates.iter().map(|candidate| candidate.id.as_str()).collect();
        assert_eq!(ids, [nearest.id.as_str(), near.id.as_str(), far.id.as_str()]);
    }

    #[tokio::test]
    async fn limits_transfer_candidates() {
        let (_, service) = setup().await;
        let payment = add_in(&service, "checking", "2026-12-10", -500).await;
        for _ in 0..TRANSFER_CANDIDATE_LIMIT + 5 {
            add_in(&service, "visa", "2026-12-10", 500).await;
        }

        let candidates = service.list_transfer_candidates(&payment.id).await.unwrap();

        assert_eq!(candidates.len(), TRANSFER_CANDIDATE_LIMIT);
    }

    #[tokio::test]
    async fn edits_every_detail_of_a_manual_transaction() {
        let (store, service) = setup().await;
        add_category(&store, "salary", CategoryKind::Income).await;
        let created = add_in(&service, "wallet", "2026-12-03", 1_250).await;

        let mut details = new_transaction(Some("salary"), 250_000);
        details.description = "  Paycheck ".into();
        details.date = "2026-12-15".into();
        details.account_id = "checking".into();
        let updated = service.update_transaction(&created.id, details).await.unwrap();

        assert_eq!(updated.id, created.id);
        assert_eq!(updated.description, "Paycheck");
        assert_eq!(updated.date, "2026-12-15");
        assert_eq!(updated.amount_cents, 250_000);
        assert_eq!(updated.account_id, "checking");
        assert_eq!(updated.category_id.as_deref(), Some("salary"));
        assert_eq!(updated.source, TransactionSource::Manual);
    }

    #[tokio::test]
    async fn an_edit_is_checked_like_a_new_transaction() {
        let (_, service) = setup().await;
        let created = add_in(&service, "wallet", "2026-12-03", 1_250).await;

        let mut blank = new_transaction(None, 1_250);
        blank.description = " ".into();
        let mut no_account = new_transaction(None, 1_250);
        no_account.account_id = "missing".into();

        assert!(service.update_transaction(&created.id, blank).await.is_err());
        assert!(service.update_transaction(&created.id, no_account).await.is_err());
        assert!(service
            .update_transaction(&created.id, new_transaction(None, 0))
            .await
            .is_err());
        assert!(service
            .update_transaction(&created.id, new_transaction(Some("missing"), 1_250))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn editing_or_deleting_an_unknown_transaction_is_an_error() {
        let (_, service) = setup().await;

        let edit = service
            .update_transaction("missing", new_transaction(None, 1_250))
            .await;
        let delete = service.delete_transaction("missing").await;

        assert_eq!(edit.unwrap_err().message, "Transaction not found.");
        assert_eq!(delete.unwrap_err().message, "Transaction not found.");
    }

    async fn linked_pair(service: &TransactionService) -> (FinanceTransaction, FinanceTransaction) {
        let payment = add_in(service, "checking", "2026-12-03", -5_000).await;
        let received = add_in(service, "visa", "2026-12-04", 5_000).await;
        service.link_transfer(&payment.id, &received.id).await.unwrap();
        (payment, received)
    }

    fn transfer_details(account_id: &str, amount_cents: i64) -> TransactionDetails {
        let mut details = new_transaction(None, amount_cents);
        details.account_id = account_id.into();
        details.classification = TransactionClassification::Transfer;
        details
    }

    #[tokio::test]
    async fn editing_a_linked_transfer_keeps_its_link_when_its_amount_and_account_stay() {
        let (store, service) = setup().await;
        let (payment, received) = linked_pair(&service).await;

        let mut details = transfer_details("checking", -5_000);
        details.description = "Card payment".into();
        let updated = service.update_transaction(&payment.id, details).await.unwrap();

        assert_eq!(updated.transfer_counterpart.unwrap().transaction_id, received.id);
        assert!(find(&store, &received.id).await.transfer_counterpart.is_some());
    }

    #[tokio::test]
    async fn changing_a_linked_transfers_amount_account_or_category_unlinks_it() {
        let (store, service) = setup().await;
        add_category(&store, "groceries", CategoryKind::Expense).await;

        for details in [
            transfer_details("checking", -4_000),
            transfer_details("wallet", -5_000),
            new_transaction(Some("groceries"), -5_000),
        ] {
            let (payment, received) = linked_pair(&service).await;
            let mut details = details;
            if details.classification != TransactionClassification::Transfer {
                details.account_id = "checking".into();
            }

            let updated = service.update_transaction(&payment.id, details).await.unwrap();

            assert!(updated.transfer_counterpart.is_none());
            let other = find(&store, &received.id).await;
            assert!(other.transfer);
            assert!(other.transfer_counterpart.is_none());
        }
    }

    #[tokio::test]
    async fn deleting_one_side_of_a_transfer_leaves_the_other_one_sided() {
        let (store, service) = setup().await;
        let (payment, received) = linked_pair(&service).await;

        service.delete_transaction(&payment.id).await.unwrap();

        assert!(store.find_transaction(&payment.id).await.unwrap().is_none());
        let other = find(&store, &received.id).await;
        assert!(other.transfer);
        assert!(other.transfer_counterpart.is_none());
    }
}
