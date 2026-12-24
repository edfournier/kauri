use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sqlx::migrate::{Migrate, Migrator};
use sqlx::{Connection, SqliteConnection};

use crate::{AppError, AppResult};

pub(super) static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

pub(super) async fn run(
    connection: &mut SqliteConnection,
    migrator: &Migrator,
    backup: Option<&Path>,
) -> AppResult<()> {
    let pending = Pending::read(connection, migrator).await?;
    if let (Some(backup), true) = (backup, pending.any && pending.has_schema) {
        write_backup(connection, backup).await?;
    }

    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *connection)
        .await?;
    let migrated = migrate(connection, migrator, pending.any).await;
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut *connection)
        .await?;
    migrated
}

async fn migrate(connection: &mut SqliteConnection, migrator: &Migrator, check: bool) -> AppResult<()> {
    let mut transaction = connection.begin().await?;

    let result = apply(&mut transaction, migrator, check).await;
    match result {
        Ok(()) => transaction.commit().await?,
        Err(_) => transaction.rollback().await?,
    }
    result
}

async fn apply(connection: &mut SqliteConnection, migrator: &Migrator, check: bool) -> AppResult<()> {
    migrator.run_direct(None, &mut *connection, false).await?;
    if !check {
        return Ok(());
    }

    let broken: Option<(String,)> = sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1")
        .fetch_optional(&mut *connection)
        .await?;
    match broken {
        Some((table,)) => Err(AppError::internal(format!(
            "a database migration left rows in {table} pointing at rows that don't exist"
        ))),
        None => Ok(()),
    }
}

pub(super) fn backup_path(database: &Path) -> PathBuf {
    let mut name = database.file_name().unwrap_or_default().to_os_string();
    name.push(".backup");
    database.with_file_name(name)
}

struct Pending {
    any: bool,
    has_schema: bool,
}

impl Pending {
    async fn read(connection: &mut SqliteConnection, migrator: &Migrator) -> AppResult<Self> {
        connection.ensure_migrations_table(&migrator.table_name).await?;
        let applied: HashSet<i64> = connection
            .list_applied_migrations(&migrator.table_name)
            .await?
            .into_iter()
            .map(|migration| migration.version)
            .collect();

        let any = migrator
            .iter()
            .any(|migration| migration.migration_type.is_up_migration() && !applied.contains(&migration.version));
        Ok(Self {
            any,
            has_schema: !applied.is_empty(),
        })
    }
}

async fn write_backup(connection: &mut SqliteConnection, backup: &Path) -> AppResult<()> {
    let mut partial = backup.as_os_str().to_os_string();
    partial.push(".partial");
    let partial = PathBuf::from(partial);

    remove_if_present(&partial)?;
    let target = partial
        .to_str()
        .ok_or_else(|| AppError::internal(format!("backup path isn't valid UTF-8: {}", partial.display())))?;
    sqlx::query("VACUUM INTO ?")
        .bind(target)
        .execute(&mut *connection)
        .await?;

    std::fs::rename(&partial, backup).map_err(AppError::internal)
}

fn remove_if_present(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(AppError::internal(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use sqlx::migrate::{Migration, MigrationType};
    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::SqlSafeStr;

    use super::*;
    use crate::store::sqlite::SqliteStore;

    fn with_extra(sql: &'static str) -> Migrator {
        with_extras(&[sql])
    }

    fn with_extras(sqls: &[&'static str]) -> Migrator {
        let mut migrations = MIGRATOR.migrations.to_vec();
        for (index, sql) in sqls.iter().enumerate() {
            migrations.push(Migration::new(
                9000 + index as i64,
                Cow::Borrowed("test"),
                MigrationType::Simple,
                sql.into_sql_str(),
                false,
            ));
        }
        Migrator::with_migrations(migrations)
    }

    async fn applied(connection: &mut SqliteConnection) -> usize {
        connection
            .list_applied_migrations(&MIGRATOR.table_name)
            .await
            .unwrap()
            .len()
    }

    async fn seed(connection: &mut SqliteConnection) {
        sqlx::query("INSERT INTO accounts (id, name, account_type) VALUES ('a', 'Checking', 'checking')")
            .execute(&mut *connection)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO transactions (id, date, description, amount_cents, status, account_id, source)
             VALUES ('t', '2026-12-01', 'Coffee', -450, 'posted', 'a', 'manual')",
        )
        .execute(&mut *connection)
        .await
        .unwrap();
    }

    async fn count(connection: &mut SqliteConnection, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&mut *connection).await.unwrap()
    }

    fn temp_database() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kauri-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("kauri.db")
    }

    #[tokio::test]
    async fn applies_every_migration_with_foreign_keys_left_on() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = store.pool.acquire().await.unwrap();

        let enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&mut *connection)
            .await
            .unwrap();
        assert_eq!(enabled, 1);
        let applied = connection.list_applied_migrations(&MIGRATOR.table_name).await.unwrap();
        assert_eq!(applied.len(), MIGRATOR.iter().count());
    }

    #[tokio::test]
    async fn rebuilding_a_parent_table_keeps_its_child_rows() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = store.pool.acquire().await.unwrap();
        seed(&mut connection).await;

        let migrator = with_extra(
            "DROP VIEW account_view;
             CREATE TABLE accounts_new (
                 id TEXT PRIMARY KEY NOT NULL,
                 name TEXT NOT NULL COLLATE NOCASE,
                 account_type TEXT NOT NULL,
                 notes TEXT
             );
             INSERT INTO accounts_new (id, name, account_type) SELECT id, name, account_type FROM accounts;
             DROP TABLE accounts;
             ALTER TABLE accounts_new RENAME TO accounts;
             CREATE VIEW account_view AS SELECT id, name, account_type, notes FROM accounts;",
        );
        run(&mut connection, &migrator, None).await.unwrap();

        assert_eq!(count(&mut connection, "SELECT COUNT(*) FROM accounts").await, 1);
        assert_eq!(count(&mut connection, "SELECT COUNT(*) FROM transactions").await, 1);
    }

    #[tokio::test]
    async fn rolls_back_a_migration_that_breaks_a_reference() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = store.pool.acquire().await.unwrap();
        seed(&mut connection).await;

        let migrator = with_extra("UPDATE transactions SET account_id = 'missing';");
        assert!(run(&mut connection, &migrator, None).await.is_err());
        assert!(run(&mut connection, &migrator, None).await.is_err());

        let account: String = sqlx::query_scalar("SELECT account_id FROM transactions")
            .fetch_one(&mut *connection)
            .await
            .unwrap();
        assert_eq!(account, "a");
        assert_eq!(applied(&mut connection).await, MIGRATOR.iter().count());
    }

    #[tokio::test]
    async fn rolls_back_every_migration_when_a_later_one_fails() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = store.pool.acquire().await.unwrap();

        let migrator = with_extras(&["CREATE TABLE notes (id TEXT);", "NOT VALID SQL;"]);
        assert!(run(&mut connection, &migrator, None).await.is_err());

        let notes = count(
            &mut connection,
            "SELECT COUNT(*) FROM sqlite_schema WHERE name = 'notes'",
        )
        .await;
        assert_eq!(notes, 0);
        assert_eq!(applied(&mut connection).await, MIGRATOR.iter().count());
        let enabled = count(&mut connection, "PRAGMA foreign_keys").await;
        assert_eq!(enabled, 1);
    }

    #[tokio::test]
    async fn reports_a_changed_migration() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = store.pool.acquire().await.unwrap();

        let mut migrations = MIGRATOR.migrations.to_vec();
        migrations[0] = Migration::new(
            migrations[0].version,
            migrations[0].description.clone(),
            MigrationType::Simple,
            "SELECT 1;".into_sql_str(),
            false,
        );
        let error = run(&mut connection, &Migrator::with_migrations(migrations), None)
            .await
            .unwrap_err();
        assert!(error.message.contains("was changed after it ran"));
    }

    #[tokio::test]
    async fn backs_up_only_a_database_with_pending_migrations() {
        let database = temp_database();
        let backup = backup_path(&database);
        let options = SqliteConnectOptions::new().filename(&database).create_if_missing(true);

        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        run(&mut connection, &MIGRATOR, Some(&backup)).await.unwrap();
        assert!(!backup.exists());

        seed(&mut connection).await;
        run(&mut connection, &MIGRATOR, Some(&backup)).await.unwrap();
        assert!(!backup.exists());

        std::fs::write(&backup, "older backup").unwrap();
        run(
            &mut connection,
            &with_extra("CREATE TABLE notes (id TEXT);"),
            Some(&backup),
        )
        .await
        .unwrap();
        connection.close().await.unwrap();

        let mut copy = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&backup))
            .await
            .unwrap();
        assert_eq!(count(&mut copy, "SELECT COUNT(*) FROM transactions").await, 1);
        let notes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema WHERE name = 'notes'")
            .fetch_one(&mut copy)
            .await
            .unwrap();
        assert_eq!(notes, 0);
        copy.close().await.unwrap();

        std::fs::remove_dir_all(database.parent().unwrap()).unwrap();
    }
}
