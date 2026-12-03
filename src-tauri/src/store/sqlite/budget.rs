use crate::BudgetCategory;

pub(super) type CategoryRow = (String, String);

pub(super) fn category((id, name): CategoryRow) -> BudgetCategory {
    BudgetCategory { id, name }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SqliteStore, Store};

    fn new_category(id: &str, name: &str) -> BudgetCategory {
        BudgetCategory {
            id: id.into(),
            name: name.into(),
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
    async fn finds_categories_by_id_and_by_name_ignoring_case() {
        let store = store_with(&[("rent", "Rent")]).await;

        assert_eq!(
            store.find_category("rent").await.unwrap().unwrap().name,
            "Rent"
        );
        assert_eq!(
            store
                .find_category_by_name("RENT")
                .await
                .unwrap()
                .unwrap()
                .id,
            "rent"
        );
        assert!(store.find_category("gas").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn enforces_unique_names_ignoring_case() {
        let store = store_with(&[("rent", "Rent")]).await;

        assert!(store
            .insert_category(&new_category("rent-2", "rent"))
            .await
            .is_err());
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

    #[tokio::test]
    async fn deleting_a_category_removes_its_plans() {
        let store = store_with(&[("rent", "Rent")]).await;
        store
            .set_category_plan("2026-12", "rent", 150_000)
            .await
            .unwrap();
        store.set_income_plan("2026-12", 400_000).await.unwrap();

        store.delete_category("rent").await.unwrap();

        let plan = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(plan.income_cents, 400_000);
        assert!(plan.category_cents.is_empty());
    }

    #[tokio::test]
    async fn stores_and_overwrites_plans_per_month() {
        let store = store_with(&[("rent", "Rent")]).await;
        store
            .set_category_plan("2026-11", "rent", 100)
            .await
            .unwrap();
        store
            .set_category_plan("2026-11", "rent", 200)
            .await
            .unwrap();
        store
            .set_category_plan("2026-12", "rent", 300)
            .await
            .unwrap();

        let november = store.get_monthly_plan("2026-11").await.unwrap();
        assert_eq!(november.category_cents.get("rent"), Some(&200));
        let december = store.get_monthly_plan("2026-12").await.unwrap();
        assert_eq!(december.category_cents.get("rent"), Some(&300));
        assert_eq!(
            store
                .get_monthly_plan("2027-01")
                .await
                .unwrap()
                .income_cents,
            0
        );
    }
}
