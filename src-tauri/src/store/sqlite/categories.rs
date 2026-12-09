use async_trait::async_trait;

use super::{parsed, SqliteStore};
use crate::store::CategoryStore;
use crate::{AppResult, BudgetCategory, CategoryKind};

type CategoryRow = (String, String, String);

fn category((id, name, kind): CategoryRow) -> AppResult<BudgetCategory> {
    Ok(BudgetCategory {
        id,
        name,
        kind: parsed(&kind, CategoryKind::parse, "kind")?,
    })
}

#[async_trait]
impl CategoryStore for SqliteStore {
    async fn list_categories(&self) -> AppResult<Vec<BudgetCategory>> {
        let rows = sqlx::query_as::<_, CategoryRow>(
            "SELECT id, name, kind FROM categories ORDER BY rowid",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(category).collect()
    }

    async fn find_category(&self, id: &str) -> AppResult<Option<BudgetCategory>> {
        let row =
            sqlx::query_as::<_, CategoryRow>("SELECT id, name, kind FROM categories WHERE id = ?1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        row.map(category).transpose()
    }

    async fn find_category_by_name(
        &self,
        kind: CategoryKind,
        name: &str,
    ) -> AppResult<Option<BudgetCategory>> {
        let row = sqlx::query_as::<_, CategoryRow>(
            "SELECT id, name, kind FROM categories WHERE kind = ?1 AND name = ?2",
        )
        .bind(kind.as_str())
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        row.map(category).transpose()
    }

    async fn insert_category(&self, category: &BudgetCategory) -> AppResult<()> {
        sqlx::query("INSERT INTO categories (id, name, kind) VALUES (?1, ?2, ?3)")
            .bind(&category.id)
            .bind(&category.name)
            .bind(category.kind.as_str())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn rename_category(&self, id: &str, name: &str) -> AppResult<()> {
        sqlx::query("UPDATE categories SET name = ?1 WHERE id = ?2")
            .bind(name)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_category(&self, id: &str) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM categories WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_category(id: &str, name: &str) -> BudgetCategory {
        BudgetCategory {
            id: id.into(),
            name: name.into(),
            kind: CategoryKind::Expense,
        }
    }

    async fn store_with(categories: &[(&str, &str)]) -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        for (id, name) in categories {
            store
                .insert_category(&new_category(id, name))
                .await
                .unwrap();
        }
        store
    }

    #[tokio::test]
    async fn starts_empty_and_lists_in_creation_order() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        assert!(store.list_categories().await.unwrap().is_empty());

        for (id, name) in [("rent", "Rent"), ("gas", "Gas"), ("car", "Car Maintenance")] {
            store
                .insert_category(&new_category(id, name))
                .await
                .unwrap();
        }
        let names: Vec<_> = store
            .list_categories()
            .await
            .unwrap()
            .into_iter()
            .map(|category| category.name)
            .collect();
        assert_eq!(names, ["Rent", "Gas", "Car Maintenance"]);
    }

    #[tokio::test]
    async fn finds_categories_by_id_and_by_kind_and_name_ignoring_case() {
        let store = store_with(&[("rent", "Rent")]).await;

        assert_eq!(
            store.find_category("rent").await.unwrap().unwrap().name,
            "Rent"
        );
        assert_eq!(
            store
                .find_category_by_name(CategoryKind::Expense, "RENT")
                .await
                .unwrap()
                .unwrap()
                .id,
            "rent"
        );
        assert!(store
            .find_category_by_name(CategoryKind::Income, "Rent")
            .await
            .unwrap()
            .is_none());
        assert!(store.find_category("gas").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn enforces_unique_names_per_kind_ignoring_case() {
        let store = store_with(&[("other", "Other")]).await;
        let mut other_income = new_category("other-2", "other");
        other_income.kind = CategoryKind::Income;

        assert!(store
            .insert_category(&new_category("other-3", "other"))
            .await
            .is_err());
        store.insert_category(&other_income).await.unwrap();
    }

    #[tokio::test]
    async fn renames_and_deletes_categories() {
        let store = store_with(&[("rent", "Rent")]).await;

        store.rename_category("rent", "Housing").await.unwrap();
        assert_eq!(
            store.find_category("rent").await.unwrap().unwrap().name,
            "Housing"
        );

        assert!(store.delete_category("rent").await.unwrap());
        assert!(!store.delete_category("rent").await.unwrap());
    }
}
