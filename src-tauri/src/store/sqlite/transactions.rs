use crate::{
    AppError, AppResult, FinanceTransaction, TransactionKind, TransactionSource, TransactionStatus,
};

macro_rules! columns {
    () => {
        "t.id, t.date, t.description, t.merchant, t.amount_cents, t.kind, t.status, t.category_id, t.category_hint, t.account_label, t.source"
    };
}

pub(super) const LIST_MONTH_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM transactions t
      LEFT JOIN categories c ON c.id = t.category_id
      WHERE t.date >= ?1 AND t.date < ?1 || '~'
        AND (?2 IS NULL OR t.kind = ?2)
        AND (?3 IS NULL OR t.source = ?3)
        AND (?4 IS NULL OR t.category_id = ?4)
        AND (?5 = '' OR instr(
             lower(t.description || ' ' || coalesce(t.merchant, '') || ' ' || t.account_label || ' ' || coalesce(c.name, '')),
             lower(?5)) > 0)
      ORDER BY t.date DESC, t.rowid DESC"
);

pub(super) const LIST_YEAR_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM transactions t
      WHERE t.date >= ?1 AND t.date < ?1 || '~'
      ORDER BY t.date DESC, t.rowid DESC"
);

pub(super) const GET_SQL: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM transactions t WHERE t.id = ?1"
);

pub(super) type TransactionRow = (
    String,
    String,
    String,
    Option<String>,
    i64,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
);

fn parsed<T>(text: &str, parse: fn(&str) -> Option<T>, column: &str) -> AppResult<T> {
    parse(text).ok_or_else(|| AppError::internal(format!("unknown {column} value: {text}")))
}

pub(super) fn transaction(row: TransactionRow) -> AppResult<FinanceTransaction> {
    let (
        id,
        date,
        description,
        merchant,
        amount_cents,
        kind,
        status,
        category_id,
        category_hint,
        account_label,
        source,
    ) = row;
    Ok(FinanceTransaction {
        id,
        date,
        description,
        merchant,
        amount_cents,
        kind: parsed(&kind, TransactionKind::parse, "kind")?,
        status: parsed(&status, TransactionStatus::parse, "status")?,
        category_id,
        category_hint,
        account_label,
        source: parsed(&source, TransactionSource::parse, "source")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BudgetCategory, SqliteStore, Store, TransactionQuery};

    fn transaction(
        id: &str,
        date: &str,
        description: &str,
        category_id: Option<&str>,
    ) -> FinanceTransaction {
        FinanceTransaction {
            id: id.into(),
            date: date.into(),
            description: description.into(),
            merchant: None,
            amount_cents: 1_250,
            kind: TransactionKind::Expense,
            status: TransactionStatus::Posted,
            category_id: category_id.map(Into::into),
            category_hint: None,
            account_label: "Manual".into(),
            source: TransactionSource::Manual,
        }
    }

    fn query(month: &str, text: &str) -> TransactionQuery {
        TransactionQuery {
            month: month.into(),
            query: text.into(),
            kind: None,
            source: None,
            category_id: None,
        }
    }

    async fn seeded_store() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let groceries = BudgetCategory {
            id: "groceries".into(),
            name: "Groceries".into(),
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

        let december = store
            .list_transactions(&query("2026-12", ""))
            .await
            .unwrap();
        let descriptions: Vec<_> = december.iter().map(|t| t.description.as_str()).collect();
        assert_eq!(descriptions, ["Bus pass", "Lunch"]);
    }

    #[tokio::test]
    async fn searches_description_and_category_name_ignoring_case() {
        let store = seeded_store().await;

        let by_description = store
            .list_transactions(&query("2026-12", "bus"))
            .await
            .unwrap();
        assert_eq!(by_description.len(), 1);

        let by_category_name = store
            .list_transactions(&query("2026-12", "GROCER"))
            .await
            .unwrap();
        assert_eq!(by_category_name[0].description, "Lunch");
    }

    #[tokio::test]
    async fn filters_by_kind_source_and_category() {
        let store = seeded_store().await;

        let mut by_kind = query("2026-12", "");
        by_kind.kind = Some(TransactionKind::Income);
        assert!(store.list_transactions(&by_kind).await.unwrap().is_empty());

        let mut by_source = query("2026-12", "");
        by_source.source = Some(TransactionSource::Manual);
        assert_eq!(store.list_transactions(&by_source).await.unwrap().len(), 2);

        let mut by_category = query("2026-12", "");
        by_category.category_id = Some("groceries".into());
        assert_eq!(
            store.list_transactions(&by_category).await.unwrap().len(),
            1
        );
    }

    #[tokio::test]
    async fn lists_a_whole_year() {
        let store = seeded_store().await;
        store
            .insert_transaction(&transaction("4", "2025-12-31", "Last year", None))
            .await
            .unwrap();

        assert_eq!(
            store.list_transactions_for_year(2026).await.unwrap().len(),
            3
        );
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
        assert!(store
            .set_transaction_category("missing", None)
            .await
            .unwrap()
            .is_none());

        store.delete_category("groceries").await.unwrap();
        let listed = store
            .list_transactions(&query("2026-12", ""))
            .await
            .unwrap();
        assert!(listed
            .iter()
            .all(|transaction| transaction.category_id.is_none()));
    }
}
