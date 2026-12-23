use async_trait::async_trait;

use super::{parsed, SqliteStore};
use crate::store::{ImportedTransaction, MatchCandidate, TransactionStore};
use crate::{
    AppResult, CategoryFilter, FinanceTransaction, TransactionDirection, TransactionQuery, TransactionSource,
    TransactionStatus, TransferCounterpart,
};

macro_rules! columns {
    () => {
        "t.id, t.date, t.description, t.merchant, t.amount_cents, t.status, t.category_id, t.category_hint, t.account_id, t.source, t.transfer, p.id, p.account_id,
         EXISTS (SELECT 1 FROM bank_accounts b WHERE b.id = t.bank_account_id AND b.account_id = t.account_id)"
    };
}

macro_rules! from_transactions {
    () => {
        " FROM transactions t LEFT JOIN transactions p ON p.id = t.transfer_counterpart_id"
    };
}

const LIST_MONTH_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    from_transactions!(),
    "
      LEFT JOIN categories c ON c.id = t.category_id
      JOIN accounts a ON a.id = t.account_id
      WHERE t.date >= ?1 AND t.date < ?1 || '~'
        AND (?2 IS NULL OR (?2 = 'in' AND t.amount_cents > 0) OR (?2 = 'out' AND t.amount_cents < 0))
        AND (?3 IS NULL OR t.source = ?3)
        AND (?4 IS NULL
             OR (?4 = 'category' AND t.category_id = ?5)
             OR (?4 = 'uncategorized' AND t.category_id IS NULL AND t.transfer = 0)
             OR (?4 = 'transfers' AND t.transfer = 1))
        AND (?6 = '' OR instr(
             lower(t.description || ' ' || coalesce(t.merchant, '') || ' ' || a.name || ' ' || coalesce(c.name, '')),
             lower(?6)) > 0)
      ORDER BY t.date DESC, t.rowid DESC"
);

#[cfg(test)]
const LIST_ALL_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    from_transactions!(),
    " ORDER BY t.date DESC, t.rowid DESC"
);

const GET_SQL: &str = concat!("SELECT ", columns!(), from_transactions!(), " WHERE t.id = ?1");

const LIST_TRANSFER_CANDIDATES_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    from_transactions!(),
    " WHERE t.account_id <> ?1 AND t.amount_cents = ?2 AND t.transfer_counterpart_id IS NULL"
);

const CLEAR_COUNTERPART_SQL: &str =
    "UPDATE transactions SET transfer_counterpart_id = NULL WHERE transfer_counterpart_id = ?1";

const SET_CLASSIFICATION_SQL: &str = "UPDATE transactions
     SET category_id = ?1, transfer = ?2, transfer_counterpart_id = CASE WHEN ?2 THEN transfer_counterpart_id END
     WHERE id = ?3";

const COUNT_UNLINKED_SQL: &str =
    "SELECT count(*) FROM transactions WHERE id IN (?1, ?2) AND transfer_counterpart_id IS NULL";

const LINK_TRANSFER_SQL: &str = "UPDATE transactions
     SET transfer = 1, category_id = NULL, transfer_counterpart_id = ?2
     WHERE id = ?1";

macro_rules! not_fed_by_a_bank {
    () => {
        " AND NOT EXISTS (SELECT 1 FROM bank_accounts b
             WHERE b.id = transactions.bank_account_id AND b.account_id = transactions.account_id)"
    };
}

const UPDATE_SQL: &str = concat!(
    "UPDATE transactions
     SET date = ?2, description = ?3, merchant = ?4, amount_cents = ?5, status = ?6, category_id = ?7,
         category_hint = ?8, account_id = ?9, transfer = ?10,
         bank_account_id = CASE WHEN account_id = ?9 THEN bank_account_id END,
         external_id = CASE WHEN account_id = ?9 THEN external_id END,
         matched = CASE WHEN account_id = ?9 THEN matched ELSE 0 END
     WHERE id = ?1",
    not_fed_by_a_bank!()
);

const DELETE_SQL: &str = concat!("DELETE FROM transactions WHERE id = ?1", not_fed_by_a_bank!());

const UNLINK_TRANSFER_SQL: &str = "UPDATE transactions SET transfer_counterpart_id = NULL
     WHERE transfer_counterpart_id IS NOT NULL AND (id = ?1 OR transfer_counterpart_id = ?1)";

const LIST_IMPORTED_SQL: &str = "SELECT t.id, t.account_id, t.bank_account_id, t.external_id, t.date, t.description,
            t.merchant, t.amount_cents, t.status, t.source, t.matched
     FROM transactions t
     JOIN bank_accounts b ON b.id = t.bank_account_id
     WHERE b.connection_id = ?1";

type ImportedRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    String,
    String,
    bool,
);

type TransactionRow = (
    String,
    String,
    String,
    Option<String>,
    i64,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    bool,
    Option<String>,
    Option<String>,
    bool,
);

fn direction_str(direction: TransactionDirection) -> &'static str {
    match direction {
        TransactionDirection::In => "in",
        TransactionDirection::Out => "out",
    }
}

fn transaction(row: TransactionRow) -> AppResult<FinanceTransaction> {
    let (
        id,
        date,
        description,
        merchant,
        amount_cents,
        status,
        category_id,
        category_hint,
        account_id,
        source,
        transfer,
        counterpart_id,
        counterpart_account_id,
        bank_linked,
    ) = row;
    let transfer_counterpart = counterpart_id
        .zip(counterpart_account_id)
        .map(|(transaction_id, account_id)| TransferCounterpart {
            transaction_id,
            account_id,
        });

    Ok(FinanceTransaction {
        id,
        date,
        description,
        merchant,
        amount_cents,
        status: parsed(&status, TransactionStatus::parse, "status")?,
        category_id,
        category_hint,
        account_id,
        source: parsed(&source, TransactionSource::parse, "source")?,
        transfer,
        transfer_counterpart,
        bank_linked,
    })
}

fn category_filter_columns(filter: Option<&CategoryFilter>) -> (Option<&'static str>, Option<&str>) {
    match filter {
        None => (None, None),
        Some(CategoryFilter::Category(choice)) => (Some("category"), Some(&choice.category_id)),
        Some(CategoryFilter::Uncategorized) => (Some("uncategorized"), None),
        Some(CategoryFilter::Transfers) => (Some("transfers"), None),
    }
}

fn imported_transaction(row: ImportedRow) -> AppResult<ImportedTransaction> {
    let (
        id,
        account_id,
        bank_account_id,
        external_id,
        date,
        description,
        merchant,
        amount_cents,
        status,
        source,
        matched,
    ) = row;
    Ok(ImportedTransaction {
        id,
        account_id,
        bank_account_id,
        external_id,
        date,
        description,
        merchant,
        amount_cents,
        status: parsed(&status, TransactionStatus::parse, "status")?,
        source: parsed(&source, TransactionSource::parse, "source")?,
        matched,
    })
}

#[async_trait]
impl TransactionStore for SqliteStore {
    async fn list_transactions(&self, query: &TransactionQuery) -> AppResult<Vec<FinanceTransaction>> {
        let (category_kind, category_id) = category_filter_columns(query.category.as_ref());
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_MONTH_SQL)
            .bind(&query.month)
            .bind(query.direction.map(direction_str))
            .bind(query.source.map(TransactionSource::as_str))
            .bind(category_kind)
            .bind(category_id)
            .bind(query.query.trim())
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }

    async fn find_transaction(&self, id: &str) -> AppResult<Option<FinanceTransaction>> {
        let row = sqlx::query_as::<_, TransactionRow>(GET_SQL)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.map(transaction).transpose()
    }

    async fn list_imported_transactions(&self, connection_id: &str) -> AppResult<Vec<ImportedTransaction>> {
        let rows = sqlx::query_as::<_, ImportedRow>(LIST_IMPORTED_SQL)
            .bind(connection_id)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(imported_transaction).collect()
    }

    async fn newest_transaction_date(&self, account_id: &str, on_or_before: &str) -> AppResult<Option<String>> {
        let date = sqlx::query_scalar::<_, Option<String>>(
            "SELECT max(date) FROM transactions WHERE account_id = ?1 AND date <= ?2",
        )
        .bind(account_id)
        .bind(on_or_before)
        .fetch_one(&self.pool)
        .await?;
        Ok(date)
    }

    async fn list_match_candidates(
        &self,
        account_id: &str,
        bank_account_id: &str,
        from: &str,
    ) -> AppResult<Vec<MatchCandidate>> {
        let rows = sqlx::query_as::<_, (String, String, i64)>(
            "SELECT id, date, amount_cents FROM transactions
             WHERE account_id = ?1 AND bank_account_id IS NOT ?2 AND date >= ?3",
        )
        .bind(account_id)
        .bind(bank_account_id)
        .bind(from)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, date, amount_cents)| MatchCandidate { id, date, amount_cents })
            .collect())
    }

    async fn insert_transaction(&self, transaction: &FinanceTransaction) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO transactions
                (id, date, description, merchant, amount_cents, status, category_id, category_hint, account_id, source,
                 transfer)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&transaction.id)
        .bind(&transaction.date)
        .bind(&transaction.description)
        .bind(&transaction.merchant)
        .bind(transaction.amount_cents)
        .bind(transaction.status.as_str())
        .bind(&transaction.category_id)
        .bind(&transaction.category_hint)
        .bind(&transaction.account_id)
        .bind(transaction.source.as_str())
        .bind(transaction.transfer)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn set_transaction_classification(
        &self,
        id: &str,
        category_id: Option<&str>,
        transfer: bool,
    ) -> AppResult<Option<FinanceTransaction>> {
        let mut tx = self.pool.begin().await?;

        if !transfer {
            sqlx::query(CLEAR_COUNTERPART_SQL).bind(id).execute(&mut *tx).await?;
        }

        let updated = sqlx::query(SET_CLASSIFICATION_SQL)
            .bind(category_id)
            .bind(transfer)
            .bind(id)
            .execute(&mut *tx)
            .await?;

        if updated.rows_affected() == 0 {
            return Ok(None);
        }

        tx.commit().await?;
        self.find_transaction(id).await
    }

    async fn list_transfer_candidates(
        &self,
        account_id: &str,
        amount_cents: i64,
    ) -> AppResult<Vec<FinanceTransaction>> {
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_TRANSFER_CANDIDATES_SQL)
            .bind(account_id)
            .bind(amount_cents)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }

    async fn link_transfer(&self, id: &str, counterpart_id: &str) -> AppResult<bool> {
        let mut tx = self.pool.begin().await?;

        let unlinked = sqlx::query_scalar::<_, i64>(COUNT_UNLINKED_SQL)
            .bind(id)
            .bind(counterpart_id)
            .fetch_one(&mut *tx)
            .await?;
        if id == counterpart_id || unlinked != 2 {
            return Ok(false);
        }

        for (from, to) in [(id, counterpart_id), (counterpart_id, id)] {
            sqlx::query(LINK_TRANSFER_SQL)
                .bind(from)
                .bind(to)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(true)
    }

    async fn unlink_transfer(&self, id: &str) -> AppResult<bool> {
        let unlinked = sqlx::query(UNLINK_TRANSFER_SQL).bind(id).execute(&self.pool).await?;
        Ok(unlinked.rows_affected() > 0)
    }

    async fn update_transaction(&self, transaction: &FinanceTransaction, keep_link: bool) -> AppResult<bool> {
        let mut tx = self.pool.begin().await?;

        if !keep_link {
            sqlx::query(UNLINK_TRANSFER_SQL)
                .bind(&transaction.id)
                .execute(&mut *tx)
                .await?;
        }

        let updated = sqlx::query(UPDATE_SQL)
            .bind(&transaction.id)
            .bind(&transaction.date)
            .bind(&transaction.description)
            .bind(&transaction.merchant)
            .bind(transaction.amount_cents)
            .bind(transaction.status.as_str())
            .bind(&transaction.category_id)
            .bind(&transaction.category_hint)
            .bind(&transaction.account_id)
            .bind(transaction.transfer)
            .execute(&mut *tx)
            .await?;
        if updated.rows_affected() == 0 {
            return Ok(false);
        }

        tx.commit().await?;
        Ok(true)
    }

    async fn delete_transaction(&self, id: &str) -> AppResult<bool> {
        let deleted = sqlx::query(DELETE_SQL).bind(id).execute(&self.pool).await?;
        Ok(deleted.rows_affected() > 0)
    }
}

#[cfg(test)]
impl SqliteStore {
    pub(crate) async fn all_transactions(&self) -> AppResult<Vec<FinanceTransaction>> {
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_ALL_SQL)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountStore, CategoryStore};
    use crate::{Account, AccountType, BudgetCategory, CategoryKind};

    fn transaction(id: &str, date: &str, description: &str, category_id: Option<&str>) -> FinanceTransaction {
        FinanceTransaction {
            id: id.into(),
            date: date.into(),
            description: description.into(),
            merchant: None,
            amount_cents: -1_250,
            status: TransactionStatus::Posted,
            category_id: category_id.map(Into::into),
            category_hint: None,
            account_id: "wallet".into(),
            source: TransactionSource::Manual,
            transfer: false,
            transfer_counterpart: None,
            bank_linked: false,
        }
    }

    fn query(month: &str, text: &str) -> TransactionQuery {
        TransactionQuery {
            month: month.into(),
            query: text.into(),
            direction: None,
            source: None,
            category: None,
        }
    }

    async fn seeded_store() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let wallet = Account {
            id: "wallet".into(),
            name: "Wallet".into(),
            account_type: AccountType::Cash,
            link: None,
        };
        store.insert_account(&wallet).await.unwrap();

        let groceries = BudgetCategory {
            id: "groceries".into(),
            name: "Groceries".into(),
            kind: CategoryKind::Expense,
        };
        store.insert_category(&groceries).await.unwrap();

        store
            .insert_transaction(&transaction("1", "2026-12-03", "Lunch", Some("groceries")))
            .await
            .unwrap();
        store
            .insert_transaction(&transaction("2", "2026-12-10", "Bus pass", None))
            .await
            .unwrap();
        store
            .insert_transaction(&transaction("3", "2026-11-30", "Old", None))
            .await
            .unwrap();
        store
    }

    #[tokio::test]
    async fn lists_a_month_newest_first() {
        let store = seeded_store().await;

        let december = store.list_transactions(&query("2026-12", "")).await.unwrap();
        let descriptions: Vec<_> = december.iter().map(|t| t.description.as_str()).collect();
        assert_eq!(descriptions, ["Bus pass", "Lunch"]);
    }

    #[tokio::test]
    async fn searches_description_category_and_account_names_ignoring_case() {
        let store = seeded_store().await;

        let by_description = store.list_transactions(&query("2026-12", "bus")).await.unwrap();
        assert_eq!(by_description.len(), 1);

        let by_category_name = store.list_transactions(&query("2026-12", "GROCER")).await.unwrap();
        assert_eq!(by_category_name[0].description, "Lunch");

        let by_account_name = store.list_transactions(&query("2026-12", "wallet")).await.unwrap();
        assert_eq!(by_account_name.len(), 2);
    }

    #[tokio::test]
    async fn deleting_an_account_deletes_its_transactions() {
        let store = seeded_store().await;

        store.delete_account("wallet").await.unwrap();

        assert!(store.all_transactions().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn filters_by_direction_source_and_category() {
        let store = seeded_store().await;
        let mut refund = transaction("4", "2026-12-12", "Refund", Some("groceries"));
        refund.amount_cents = 500;
        store.insert_transaction(&refund).await.unwrap();

        let mut money_in = query("2026-12", "");
        money_in.direction = Some(TransactionDirection::In);
        let money_in = store.list_transactions(&money_in).await.unwrap();
        assert_eq!(money_in.len(), 1);
        assert_eq!(money_in[0].description, "Refund");

        let mut money_out = query("2026-12", "");
        money_out.direction = Some(TransactionDirection::Out);
        assert_eq!(store.list_transactions(&money_out).await.unwrap().len(), 2);

        let mut by_source = query("2026-12", "");
        by_source.source = Some(TransactionSource::Manual);
        assert_eq!(store.list_transactions(&by_source).await.unwrap().len(), 3);

        let mut by_category = query("2026-12", "");
        by_category.category = Some(CategoryFilter::Category(crate::CategoryChoice {
            category_id: "groceries".into(),
        }));
        assert_eq!(store.list_transactions(&by_category).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn filters_uncategorized_transactions_and_transfers() {
        let store = seeded_store().await;
        let mut transfer = transaction("4", "2026-12-12", "Card payment", None);
        transfer.transfer = true;
        store.insert_transaction(&transfer).await.unwrap();

        let mut uncategorized = query("2026-12", "");
        uncategorized.category = Some(CategoryFilter::Uncategorized);
        let uncategorized = store.list_transactions(&uncategorized).await.unwrap();
        let descriptions: Vec<_> = uncategorized.iter().map(|t| t.description.as_str()).collect();
        assert_eq!(descriptions, ["Bus pass"]);

        let mut transfers = query("2026-12", "");
        transfers.category = Some(CategoryFilter::Transfers);
        let transfers = store.list_transactions(&transfers).await.unwrap();
        let descriptions: Vec<_> = transfers.iter().map(|t| t.description.as_str()).collect();
        assert_eq!(descriptions, ["Card payment"]);
    }

    #[tokio::test]
    async fn updates_every_field_of_a_transaction() {
        let store = with_a_second_account().await;
        let mut changed = store.find_transaction("2").await.unwrap().unwrap();
        changed.date = "2026-12-11".into();
        changed.description = "Train pass".into();
        changed.merchant = Some("Transit".into());
        changed.amount_cents = -3_000;
        changed.status = TransactionStatus::Pending;
        changed.category_id = Some("groceries".into());
        changed.account_id = "visa".into();

        assert!(store.update_transaction(&changed, false).await.unwrap());

        let stored = store.find_transaction("2").await.unwrap().unwrap();
        assert_eq!(stored.date, "2026-12-11");
        assert_eq!(stored.description, "Train pass");
        assert_eq!(stored.merchant.as_deref(), Some("Transit"));
        assert_eq!(stored.amount_cents, -3_000);
        assert_eq!(stored.status, TransactionStatus::Pending);
        assert_eq!(stored.category_id.as_deref(), Some("groceries"));
        assert_eq!(stored.account_id, "visa");
        assert!(!stored.bank_linked);
    }

    #[tokio::test]
    async fn an_update_keeps_or_clears_the_transfer_link() {
        let store = with_a_second_account().await;
        store.link_transfer("2", "payment").await.unwrap();
        let mut renamed = store.find_transaction("2").await.unwrap().unwrap();
        renamed.description = "Card payment".into();

        assert!(store.update_transaction(&renamed, true).await.unwrap());
        assert_eq!(counterpart_of(&store, "payment").await.as_deref(), Some("2"));

        assert!(store.update_transaction(&renamed, false).await.unwrap());
        assert_eq!(counterpart_of(&store, "2").await, None);
        assert_eq!(counterpart_of(&store, "payment").await, None);
        assert!(store.find_transaction("payment").await.unwrap().unwrap().transfer);
    }

    #[tokio::test]
    async fn deleting_one_side_leaves_the_other_as_a_one_sided_transfer() {
        let store = with_a_second_account().await;
        store.link_transfer("2", "payment").await.unwrap();

        assert!(store.delete_transaction("2").await.unwrap());
        assert!(!store.delete_transaction("2").await.unwrap());

        assert!(store.find_transaction("2").await.unwrap().is_none());
        let left = store.find_transaction("payment").await.unwrap().unwrap();
        assert!(left.transfer);
        assert_eq!(left.transfer_counterpart, None);
    }

    #[tokio::test]
    async fn updating_or_deleting_an_unknown_transaction_changes_nothing() {
        let store = seeded_store().await;
        let missing = transaction("missing", "2026-12-03", "Missing", None);

        assert!(!store.update_transaction(&missing, false).await.unwrap());
        assert!(!store.delete_transaction("missing").await.unwrap());
    }

    #[tokio::test]
    async fn updates_a_category_and_clears_it_when_the_category_is_deleted() {
        let store = seeded_store().await;

        let updated = store
            .set_transaction_classification("2", Some("groceries"), false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.category_id.as_deref(), Some("groceries"));
        assert!(store
            .set_transaction_classification("missing", None, false)
            .await
            .unwrap()
            .is_none());

        store.delete_category("groceries").await.unwrap();
        let listed = store.list_transactions(&query("2026-12", "")).await.unwrap();
        assert!(listed.iter().all(|transaction| transaction.category_id.is_none()));
    }

    #[tokio::test]
    async fn finds_the_newest_transaction_date_of_an_account_up_to_a_day() {
        let store = seeded_store().await;
        store
            .insert_account(&Account {
                id: "empty".into(),
                name: "Empty".into(),
                account_type: AccountType::Cash,
                link: None,
            })
            .await
            .unwrap();

        let newest = store.newest_transaction_date("wallet", "2026-12-31").await.unwrap();
        let before_a_later_one = store.newest_transaction_date("wallet", "2026-12-05").await.unwrap();
        let none = store.newest_transaction_date("empty", "2026-12-31").await.unwrap();

        assert_eq!(newest.as_deref(), Some("2026-12-10"));
        assert_eq!(before_a_later_one.as_deref(), Some("2026-12-03"));
        assert_eq!(none, None);
    }

    async fn with_a_second_account() -> SqliteStore {
        let store = seeded_store().await;
        store
            .insert_account(&Account {
                id: "visa".into(),
                name: "Visa".into(),
                account_type: AccountType::CreditCard,
                link: None,
            })
            .await
            .unwrap();

        let mut payment = transaction("payment", "2026-12-12", "Card payment", None);
        payment.account_id = "visa".into();
        payment.amount_cents = 1_250;
        store.insert_transaction(&payment).await.unwrap();
        store
    }

    async fn counterpart_of(store: &SqliteStore, id: &str) -> Option<String> {
        let transaction = store.find_transaction(id).await.unwrap().unwrap();
        transaction
            .transfer_counterpart
            .map(|counterpart| counterpart.transaction_id)
    }

    #[tokio::test]
    async fn a_transfer_cannot_have_a_category() {
        let store = seeded_store().await;

        let mut categorized_transfer = transaction("4", "2026-12-12", "Transfer", Some("groceries"));
        categorized_transfer.transfer = true;
        assert!(store.insert_transaction(&categorized_transfer).await.is_err());
        assert!(store
            .set_transaction_classification("1", Some("groceries"), true)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn links_both_sides_once_and_lists_them_with_the_other_account() {
        let store = with_a_second_account().await;

        assert!(store.link_transfer("2", "payment").await.unwrap());
        assert!(!store.link_transfer("1", "payment").await.unwrap());

        let linked = store.find_transaction("2").await.unwrap().unwrap();
        assert!(linked.transfer);
        assert_eq!(
            linked.transfer_counterpart,
            Some(TransferCounterpart {
                transaction_id: "payment".into(),
                account_id: "visa".into(),
            })
        );
        assert_eq!(counterpart_of(&store, "payment").await.as_deref(), Some("2"));
        assert_eq!(counterpart_of(&store, "1").await, None);

        let listed = store.list_transactions(&query("2026-12", "")).await.unwrap();
        let payment = listed.iter().find(|transaction| transaction.id == "payment").unwrap();
        assert_eq!(payment.transfer_counterpart.as_ref().unwrap().account_id, "wallet");
    }

    #[tokio::test]
    async fn linking_clears_the_category_and_a_category_unlinks_both_sides() {
        let store = with_a_second_account().await;

        assert!(store.link_transfer("1", "payment").await.unwrap());
        let linked = store.find_transaction("1").await.unwrap().unwrap();
        assert_eq!(linked.category_id, None);

        store
            .set_transaction_classification("1", Some("groceries"), false)
            .await
            .unwrap();
        assert_eq!(counterpart_of(&store, "1").await, None);
        assert_eq!(counterpart_of(&store, "payment").await, None);
        assert!(store.find_transaction("payment").await.unwrap().unwrap().transfer);
    }

    #[tokio::test]
    async fn unlinking_or_deleting_one_side_leaves_the_other_as_a_one_sided_transfer() {
        let store = with_a_second_account().await;

        store.link_transfer("2", "payment").await.unwrap();
        assert!(store.unlink_transfer("payment").await.unwrap());
        assert!(!store.unlink_transfer("payment").await.unwrap());
        assert_eq!(counterpart_of(&store, "2").await, None);

        store.link_transfer("2", "payment").await.unwrap();
        store.delete_account("wallet").await.unwrap();
        let left = store.find_transaction("payment").await.unwrap().unwrap();
        assert!(left.transfer);
        assert_eq!(left.transfer_counterpart, None);
    }

    #[tokio::test]
    async fn lists_unlinked_transfer_candidates_in_other_accounts() {
        let store = with_a_second_account().await;

        let candidates = store.list_transfer_candidates("visa", -1_250).await.unwrap();
        let ids: Vec<_> = candidates.iter().map(|transaction| transaction.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
        assert!(store
            .list_transfer_candidates("wallet", -1_250)
            .await
            .unwrap()
            .is_empty());

        store.link_transfer("2", "payment").await.unwrap();
        assert_eq!(store.list_transfer_candidates("visa", -1_250).await.unwrap().len(), 2);
    }
}
