use std::{io, time::Duration};

use sqlx::{
    PgPool,
    postgres::{PgDatabaseError, PgPoolOptions, PgSeverity},
};
use thiserror::Error;

pub const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) const MAX_POOL_CONNECTIONS: u32 = 100;

mod commit;
mod connection;
pub mod migration;
pub mod store;
pub use connection::DatabaseConfig;
pub(crate) use connection::SQLX_PG_ENV;
pub use store::{PostgresStore, ResourceSnapshot, StoreError};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StorageError {
    #[error("{0} conflicts with IE_DATABASE_URL")]
    DatabaseEnvironment(&'static str),
    #[error("PostgreSQL pool size must be from 1 to 100")]
    PoolSize,
    #[error("effective PostgreSQL endpoint does not match IE_DATABASE_URL")]
    Endpoint,
    #[error("timed out acquiring a PostgreSQL connection")]
    AcquireTimeout,
    #[error("PostgreSQL connection pool is closed")]
    PoolClosed,
    #[error("PostgreSQL connection I/O error ({0:?})")]
    Io(io::ErrorKind),
    #[error("PostgreSQL authentication failed")]
    Authentication,
    #[error("the configured PostgreSQL database does not exist")]
    DatabaseMissing,
    #[error("PostgreSQL connection or query failed")]
    Failed,
}

pub async fn connect(
    database: &DatabaseConfig,
    max_connections: u32,
) -> Result<PgPool, StorageError> {
    if !(1..=MAX_POOL_CONNECTIONS).contains(&max_connections) {
        return Err(StorageError::PoolSize);
    }
    let options = database.connect_options()?;
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_with(options)
        .await
        .map_err(classify)
}

pub async fn check(pool: &PgPool) -> Result<(), StorageError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map_err(classify)?;
    Ok(())
}

/// Whether PostgreSQL answered the statement with an `ERROR` and keeps the session. After
/// `FATAL` or `PANIC` the session ends; after an I/O, protocol or decoding error the state of
/// the connection is unknown. Only this says that the session may be used again; it says
/// nothing about what a failed COMMIT did (see [`commit`]).
pub(crate) fn session_continues(error: &sqlx::Error) -> bool {
    let severity = error
        .as_database_error()
        .and_then(|error| error.try_downcast_ref::<PgDatabaseError>())
        .map(PgDatabaseError::severity);
    matches!(severity, Some(PgSeverity::Error))
}

/// The SQLSTATE of a PostgreSQL error. Unlike the error message, the code carries no data.
pub(crate) fn sqlstate(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|error| error.code())
        .map(|code| code.into_owned())
}

pub(crate) fn classify(error: sqlx::Error) -> StorageError {
    // Keep driver messages out of error chains. They may include connection details.
    match error {
        sqlx::Error::PoolTimedOut => StorageError::AcquireTimeout,
        sqlx::Error::PoolClosed => StorageError::PoolClosed,
        sqlx::Error::Io(error) => StorageError::Io(error.kind()),
        sqlx::Error::Database(error) => match error.code().as_deref() {
            Some("28000" | "28P01") => StorageError::Authentication,
            Some("3D000") => StorageError::DatabaseMissing,
            _ => StorageError::Failed,
        },
        _ => StorageError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    /// A PostgreSQL `ERROR` needs a live server and is covered by the PostgreSQL tests.
    #[test]
    fn errors_without_a_postgres_error_never_count_as_a_continuing_session() {
        for error in [
            sqlx::Error::Io(io::Error::from(io::ErrorKind::ConnectionReset)),
            sqlx::Error::Io(io::Error::from(io::ErrorKind::UnexpectedEof)),
            sqlx::Error::Protocol("unexpected message".into()),
            sqlx::Error::PoolTimedOut,
            sqlx::Error::PoolClosed,
            sqlx::Error::RowNotFound,
            sqlx::Error::WorkerCrashed,
        ] {
            assert!(!session_continues(&error), "{error:?}");
        }
    }
}
