//! Repository operations on the shared `PgPool`.
//!
//! Storage owns every transaction and SQL statement. Callers see domain types and
//! [`StoreError`] only. Writes run in `READ COMMITTED` transactions; cached-resource lists run
//! in `REPEATABLE READ READ ONLY` so the connection, the data and the retrieval state come
//! from one snapshot.
//!
//! Every resource write locks rows in the same order: the `connections` row `FOR KEY SHARE`,
//! then the `resource_states` row `FOR UPDATE`, then the data, held until `COMMIT`. Writes to
//! one resource of one connection are serialized; other resources and connections proceed
//! in parallel. Deleting a connection needs a stronger lock on its row and waits for running
//! resource writes, which then find no connection.

mod api_keys;
mod connections;
mod resource_states;
mod todoist_projects;
mod todoist_tasks;

use std::{collections::HashSet, str::FromStr, time::Duration};

use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};
use thiserror::Error;
use tokio::time::Instant;
use uuid::Uuid;

use super::{
    StorageError, classify,
    commit::{CommitOutcome, TransactionId, commit_outcome},
    pooled::{PooledConnection, check_pool},
};
use crate::domain::{ConnectionId, DomainError, Provider, Resource, ResourceState, time};

pub use api_keys::{ACCESS_TIMEOUT, AccessError, Revocation};

/// How long a write waits for PostgreSQL's answer to the one status query after COMMIT. After
/// that the outcome is unknown and the connection is closed. Only this query has the limit;
/// the write's other statements keep the pool's and PostgreSQL's limits.
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

/// Repository failures. Messages never contain stored values, inputs or driver messages.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum StoreError {
    #[error("the connection does not exist")]
    NotFound,
    #[error("the connection already exists")]
    AlreadyExists,
    #[error("the API key does not exist")]
    ApiKeyNotFound,
    #[error("the API key ID or hash already exists")]
    ApiKeyAlreadyExists,
    #[error("the API key is revoked or expired")]
    ApiKeyInactive,
    #[error("the connection's provider does not hold this resource")]
    ProviderMismatch,
    #[error("invalid input: {0}")]
    InvalidInput(&'static str),
    #[error("stored {table} data is invalid")]
    InvalidStoredData {
        table: &'static str,
        #[source]
        reason: Option<DomainError>,
    },
    #[error("stored data violates an invariant: {0}")]
    InvariantViolation(&'static str),
    #[error("database operation failed")]
    Database(#[source] StorageError),
    /// PostgreSQL reports the transaction as aborted, whether `COMMIT` returned an error or
    /// SQLx reported success: no change was applied.
    #[error("PostgreSQL rejected COMMIT; no change was applied")]
    CommitRejected,
    /// `COMMIT` returned an error, but PostgreSQL reports the transaction as committed: the
    /// change was applied. Callers must not retry it or record a refresh failure on top of it.
    #[error("COMMIT returned an error, but the change was applied")]
    CommitAppliedWithError,
    /// `COMMIT` was sent but its outcome is unknown. The change may or may not be applied.
    /// Callers must not retry blindly or record a refresh failure on top of it.
    #[error("the COMMIT outcome is unknown")]
    CommitOutcomeUnknown,
}

impl StoreError {
    fn database(error: sqlx::Error) -> Self {
        Self::Database(classify(error))
    }

    fn stored(table: &'static str) -> impl FnOnce(DomainError) -> Self {
        move |reason| Self::InvalidStoredData {
            table,
            reason: Some(reason),
        }
    }

    /// Maps a read error. Values PostgreSQL holds but Rust cannot decode, such as `infinity`
    /// timestamps, are stored-data errors rather than database failures.
    fn read(table: &'static str) -> impl FnOnce(sqlx::Error) -> Self {
        move |error| match error {
            sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_) => Self::InvalidStoredData {
                table,
                reason: None,
            },
            error => Self::database(error),
        }
    }
}

/// Cached data of one resource with its retrieval state, read from one snapshot.
///
/// A resource never retrieved has no success time and no items. A successful retrieval of zero
/// items has a success time and no items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceSnapshot<T> {
    state: ResourceState,
    items: Vec<T>,
}

impl<T> ResourceSnapshot<T> {
    pub fn state(&self) -> &ResourceState {
        &self.state
    }

    pub fn items(&self) -> &[T] {
        &self.items
    }

    pub fn into_items(self) -> Vec<T> {
        self.items
    }
}

/// PostgreSQL repository. Cloning shares the pool.
#[derive(Clone, Debug)]
pub struct PostgresStore {
    pool: PgPool,
}

impl PostgresStore {
    /// A repository on `pool`, which must have `min_connections` set to 0, as the pools of
    /// [`connect`](super::connect) have; any other pool is refused with
    /// [`StorageError::PoolMinConnections`] (R2-N02). IE closes a connection that is dropped
    /// outside a Tokio runtime without a task, and SQLx spawns one for a pool that keeps
    /// connections open on its own.
    pub fn new(pool: PgPool) -> Result<Self, StorageError> {
        check_pool(&pool)?;
        Ok(Self { pool })
    }

    /// Checks out a connection for one write or one access check. A write keeps it until the
    /// outcome of COMMIT is known, so that the outcome can be asked on the same session.
    async fn acquire(&self) -> Result<PooledConnection, StoreError> {
        PooledConnection::acquire(&self.pool)
            .await
            .map_err(StoreError::Database)
    }

    async fn begin_snapshot(&self) -> Result<Transaction<'static, Postgres>, StoreError> {
        // Set before the first query, which takes the snapshot.
        self.pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await
            .map_err(StoreError::database)
    }

    /// Starts reading a cached resource: checks the connection and reads the state in a new
    /// snapshot. The caller reads the items in the same transaction and calls
    /// [`finish_snapshot`].
    async fn open_snapshot(
        &self,
        id: ConnectionId,
        resource: Resource,
    ) -> Result<(Transaction<'static, Postgres>, ResourceState), StoreError> {
        let mut tx = self.begin_snapshot().await?;
        let provider = connection_provider(&mut tx, id)
            .await?
            .ok_or(StoreError::NotFound)?;
        check_provider(provider, resource)?;
        let state = resource_states::read(&mut tx, id, resource)
            .await?
            .ok_or(StoreError::InvariantViolation("resource state is missing"))?;
        Ok((tx, state))
    }
}

async fn finish_snapshot<T>(
    tx: Transaction<'static, Postgres>,
    state: ResourceState,
    items: Vec<T>,
) -> Result<ResourceSnapshot<T>, StoreError> {
    if state.last_success_at().is_none() && !items.is_empty() {
        return Err(StoreError::InvariantViolation(
            "cached data exists without a successful retrieval",
        ));
    }
    tx.commit().await.map_err(StoreError::database)?;
    Ok(ResourceSnapshot { state, items })
}

/// Marks the connection of a write transaction unsettled when its COMMIT is sent.
///
/// From just before COMMIT is sent until its outcome is decided, the connection is unsettled:
/// its session may still owe answers or be in an unknown state. Dropped while unsettled, for
/// an error, a deadline or because the caller dropped the future, it is closed instead of
/// returned to the pool (see [`PooledConnection`]). It is settled again only after PostgreSQL
/// answered the status query on it.
struct PendingCommit<'c>(&'c mut bool);

/// Starts the write transaction. Before COMMIT, a dropped transaction queues a `ROLLBACK`
/// that SQLx sends before the connection is used again.
async fn begin_write(
    conn: &mut PooledConnection,
) -> Result<(Transaction<'_, Postgres>, PendingCommit<'_>), StoreError> {
    let PooledConnection { conn, unsettled } = conn;
    let tx = conn
        .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await
        .map_err(StoreError::database)?;
    Ok((tx, PendingCommit(unsettled)))
}

/// A COMMIT that was sent once, with the ID of its transaction.
struct SentCommit {
    xid: TransactionId,
    result: Result<(), sqlx::Error>,
}

/// Reads the transaction ID, then sends COMMIT once. If reading the ID fails, COMMIT is not
/// sent and dropping the transaction rolls it back.
async fn send_commit(
    mut tx: Transaction<'_, Postgres>,
    pending: PendingCommit<'_>,
) -> Result<SentCommit, StoreError> {
    let xid = TransactionId::current(&mut tx)
        .await
        .map_err(StoreError::database)?;
    *pending.0 = true;
    let result = tx.commit().await;
    Ok(SentCommit { xid, result })
}

/// Decides what a sent COMMIT did, asking once on the connection the transaction ran on, and
/// returns the connection to the pool only when PostgreSQL answered. Never retried.
async fn finish_commit(conn: &mut PooledConnection, sent: SentCommit) -> Result<(), StoreError> {
    let deadline = Instant::now() + STATUS_TIMEOUT;
    let outcome = commit_outcome(&mut conn.conn, &sent.xid, sent.result, deadline).await;
    let result = match outcome {
        CommitOutcome::Committed => Ok(()),
        CommitOutcome::NotApplied(_) => Err(StoreError::CommitRejected),
        CommitOutcome::AppliedWithError(_) => Err(StoreError::CommitAppliedWithError),
        // The session stays unsettled and is closed when `conn` is dropped.
        CommitOutcome::Unknown(_) => return Err(StoreError::CommitOutcomeUnknown),
    };
    conn.unsettled = false;
    result
}

fn parse<T: FromStr<Err = DomainError>>(table: &'static str, value: &str) -> Result<T, StoreError> {
    value.parse().map_err(StoreError::stored(table))
}

fn connection_id(table: &'static str, uuid: Uuid) -> Result<ConnectionId, StoreError> {
    ConnectionId::from_uuid(uuid).map_err(StoreError::stored(table))
}

fn check_provider(provider: Provider, resource: Resource) -> Result<(), StoreError> {
    if !provider.resources().contains(&resource) {
        return Err(StoreError::ProviderMismatch);
    }
    Ok(())
}

async fn connection_provider(
    conn: &mut PgConnection,
    id: ConnectionId,
) -> Result<Option<Provider>, StoreError> {
    let provider: Option<String> =
        sqlx::query_scalar("SELECT provider FROM connections WHERE connection_id = $1")
            .bind(id.as_uuid())
            .fetch_optional(conn)
            .await
            .map_err(StoreError::database)?;
    provider
        .map(|provider| parse("connections", &provider))
        .transpose()
}

/// Takes the resource write locks in the fixed order and checks the provider.
async fn lock_resource(
    conn: &mut PgConnection,
    id: ConnectionId,
    resource: Resource,
) -> Result<(), StoreError> {
    let provider: Option<String> = sqlx::query_scalar(
        "SELECT provider FROM connections WHERE connection_id = $1 FOR KEY SHARE",
    )
    .bind(id.as_uuid())
    .fetch_optional(&mut *conn)
    .await
    .map_err(StoreError::database)?;
    let provider: Provider = parse("connections", &provider.ok_or(StoreError::NotFound)?)?;
    check_provider(provider, resource)?;
    let locked: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM resource_states WHERE connection_id = $1 AND resource = $2 FOR UPDATE",
    )
    .bind(id.as_uuid())
    .bind(resource.as_str())
    .fetch_optional(&mut *conn)
    .await
    .map_err(StoreError::database)?;
    locked
        .map(|_| ())
        .ok_or(StoreError::InvariantViolation("resource state is missing"))
}

/// Records a successful retrieval in the transaction that replaced the data.
async fn mark_success(
    conn: &mut PgConnection,
    id: ConnectionId,
    resource: Resource,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE resource_states \
         SET last_success_at = $3, last_error_code = NULL, last_error_message = NULL \
         WHERE connection_id = $1 AND resource = $2",
    )
    .bind(id.as_uuid())
    .bind(resource.as_str())
    .bind(time::now())
    .execute(conn)
    .await
    .map_err(StoreError::database)?;
    Ok(())
}

fn check_unique_ids<'a>(ids: impl Iterator<Item = &'a str>) -> Result<(), StoreError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(StoreError::InvalidInput("duplicate ID in replacement data"));
        }
    }
    Ok(())
}

/// `VALUES ($1, ..., $n), (...)` for a multi-row INSERT. Only placeholders, never values.
fn values_clause(columns: usize, rows: usize) -> String {
    let mut sql = String::from(" VALUES ");
    for row in 0..rows {
        if row > 0 {
            sql.push_str(", ");
        }
        sql.push('(');
        for column in 0..columns {
            if column > 0 {
                sql.push_str(", ");
            }
            sql.push('$');
            sql.push_str(&(row * columns + column + 1).to_string());
        }
        sql.push(')');
    }
    sql
}

/// PostgreSQL's wire protocol counts bind parameters in an unsigned 16-bit integer.
const MAX_BIND_PARAMETERS: usize = u16::MAX as usize;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_clause_numbers_placeholders_by_row() {
        assert_eq!(values_clause(2, 1), " VALUES ($1, $2)");
        assert_eq!(values_clause(3, 2), " VALUES ($1, $2, $3), ($4, $5, $6)");
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        assert_eq!(check_unique_ids(["a", "b", "c"].into_iter()), Ok(()));
        assert_eq!(check_unique_ids([].into_iter()), Ok(()));
        assert_eq!(
            check_unique_ids(["a", "b", "a"].into_iter()),
            Err(StoreError::InvalidInput("duplicate ID in replacement data"))
        );
    }

    #[test]
    fn column_lists_match_column_counts() {
        assert_eq!(
            todoist_projects::COLUMNS.split(',').count(),
            todoist_projects::COLUMN_COUNT
        );
        assert_eq!(
            todoist_tasks::COLUMNS.split(',').count(),
            todoist_tasks::COLUMN_COUNT
        );
        assert_eq!(todoist_projects::COLUMN_COUNT, 20);
        assert_eq!(todoist_tasks::COLUMN_COUNT, 31);
    }
}
