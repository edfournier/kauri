mod accounts;
mod bank_connections;
mod bank_sync;
mod categories;
mod migrations;
mod plans;
mod settings;
mod transactions;

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;

use crate::{AppError, AppResult};

pub struct SqliteStore {
    pool: SqlitePool,
}

fn parsed<T>(text: &str, parse: fn(&str) -> Option<T>, column: &str) -> AppResult<T> {
    parse(text).ok_or_else(|| AppError::internal(format!("unknown {column} value: {text}")))
}

impl SqliteStore {
    pub async fn open(path: &Path) -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        Self::connect(SqlitePoolOptions::new(), options, Some(&migrations::backup_path(path))).await
    }

    #[cfg(test)]
    pub async fn open_in_memory() -> AppResult<Self> {
        let options = SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
        let pool_options = SqlitePoolOptions::new()
            .max_connections(1)
            .min_connections(1)
            .idle_timeout(None)
            .max_lifetime(None);
        Self::connect(pool_options, options, None).await
    }

    async fn connect(
        pool_options: SqlitePoolOptions,
        options: SqliteConnectOptions,
        backup: Option<&Path>,
    ) -> AppResult<Self> {
        let pool = pool_options.connect_with(options).await?;

        let mut connection = pool.acquire().await?;
        migrations::run(&mut connection, &migrations::MIGRATOR, backup).await?;
        drop(connection);

        Ok(Self { pool })
    }
}
