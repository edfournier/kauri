use async_trait::async_trait;

use super::{parsed, SqliteStore};
use crate::store::{ImportedTransaction, MatchCandidate, TransactionStore};
use crate::{
    AppResult, FinanceTransaction, TransactionDirection, TransactionQuery, TransactionSource, TransactionStatus,
};

macro_rules! columns {
    () => {
        "t.id, t.date, t.description, t.merchant, t.amount_cents, t.status, t.category_id, t.category_hint, t.account_id, t.source"
    };
}

const LIST_MONTH_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM transactions t
      LEFT JOIN categories c ON c.id = t.category_id
      JOIN accounts a ON a.id = t.account_id
      WHERE t.date >= ?1 AND t.date < ?1 || '~'
        AND (?2 IS NULL OR (?2 = 'in' AND t.amount_cents > 0) OR (?2 = 'out' AND t.amount_cents < 0))
        AND (?3 IS NULL OR t.source = ?3)
        AND (?4 IS NULL OR t.category_id = ?4)
        AND (?5 = '' OR instr(
             lower(t.description || ' ' || coalesce(t.merchant, '') || ' ' || a.name || ' ' || coalesce(c.name, '')),
             lower(?5)) > 0)
      ORDER BY t.date DESC, t.rowid DESC"
);

const LIST_YEAR_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM transactions t
      WHERE t.date >= ?1 AND t.date < ?1 || '~'
      ORDER BY t.date DESC, t.rowid DESC"
);

const GET_SQL: &str = concat!("SELECT ", columns!(), " FROM transactions t WHERE t.id = ?1");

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
);

fn direction_str(direction: TransactionDirection) -> &'static str {
    match direction {
        TransactionDirection::In => "in",
        TransactionDirection::Out => "out",
    }
}

fn transaction(row: TransactionRow) -> AppResult<FinanceTransaction> {
    let (id, date, description, merchant, amount_cents, status, category_id, category_hint, account_id, source) = row;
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
    })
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
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_MONTH_SQL)
            .bind(&query.month)
            .bind(query.direction.map(direction_str))
            .bind(query.source.map(TransactionSource::as_str))
            .bind(query.category_id.as_deref())
            .bind(query.query.trim())
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter().map(transaction).collect()
    }

    async fn list_transactions_for_year(&self, year: i32) -> AppResult<Vec<FinanceTransaction>> {
        let rows = sqlx::query_as::<_, TransactionRow>(LIST_YEAR_SQL)
            .bind(format!("{year}-"))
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
                (id, date, description, merchant, amount_cents, status, category_id, category_hint, account_id, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn set_transaction_category(
        &self,
        id: &str,
        category_id: Option<&str>,
    ) -> AppResult<Option<FinanceTransaction>> {
        let updated = sqlx::query("UPDATE transactions SET category_id = ?1 WHERE id = ?2")
            .bind(category_id)
            .bind(id)
            .execute(&self.pool)
            .await?;

        if updated.rows_affected() == 0 {
            return Ok(None);
        }

        self.find_transaction(id).await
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
        }
    }

    fn query(month: &str, text: &str) -> TransactionQuery {
        TransactionQuery {
            month: month.into(),
            query: text.into(),
            direction: None,
            source: None,
            category_id: None,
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

        assert!(store.list_transactions_for_year(2026).await.unwrap().is_empty());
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
        by_category.category_id = Some("groceries".into());
        assert_eq!(store.list_transactions(&by_category).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn lists_a_whole_year() {
        let store = seeded_store().await;
        store
            .insert_transaction(&transaction("4", "2025-12-31", "Last year", None))
            .await
            .unwrap();

        assert_eq!(store.list_transactions_for_year(2026).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn updates_a_category_and_clears_it_when_the_category_is_deleted() {
        let store = seeded_store().await;

        let updated = store
            .set_transaction_category("2", Some("groceries"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.category_id.as_deref(), Some("groceries"));
        assert!(store.set_transaction_category("missing", None).await.unwrap().is_none());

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
}
