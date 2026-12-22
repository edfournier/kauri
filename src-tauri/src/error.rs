use std::fmt;

use serde::Serialize;
use specta::Type;
use sqlx::migrate::MigrateError;

#[derive(Debug, Serialize, Type)]
pub struct AppError {
    pub message: String,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn internal(source: impl fmt::Display) -> Self {
        eprintln!("internal error: {source}");
        Self::new("Something went wrong with your data.")
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::internal(error)
    }
}

impl From<MigrateError> for AppError {
    fn from(error: MigrateError) -> Self {
        let message = match error {
            MigrateError::VersionMismatch(version) => {
                format!("Database migration {version} was changed after it ran on this database.")
            }
            MigrateError::VersionMissing(version) => {
                format!("This database was updated by a newer version of Kauri (migration {version}).")
            }
            MigrateError::Dirty(version) => format!("Database migration {version} didn't finish."),
            error => return Self::internal(error),
        };

        eprintln!("database error: {message}");
        Self::new(message)
    }
}
