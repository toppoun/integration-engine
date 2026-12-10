//! Database migrations: the embedded set, `ie migrate`, and the read-only history check that
//! `serve` and `doctor` share.
//!
//! SQLx provides the embedded migration list, its checksums, the history table format and the
//! session advisory lock. IE applies each file itself instead of calling `Migrator::run`:
//!
//! - SQLx 0.9.1 compares checksums inside its apply loop, so a mismatch in a later history row
//!   is found only after earlier pending files ran. IE checks the whole history first.
//! - SQLx's `Migrate::apply` returns the same error for a failed statement, a failed `COMMIT`
//!   and a failed execution-time update. IE needs to tell these apart to report whether the
//!   file was applied.
//!
//! Every wait has a limit ([`MigrationLimits`]). PostgreSQL bounds the work of the migration
//! session with its own timeouts, which also end a session the client stops using, so a client
//! that is gone cannot keep the migration lock for long. IE waits a margin longer than the
//! PostgreSQL limit that bounds each step, so that PostgreSQL's own error, which says what
//! happened, normally arrives first. When IE's deadline expires instead, the session is in an
//! unknown state: IE sends nothing more on it and closes the connection.
//!
//! These timeouts do not bound everything `COMMIT` does. PostgreSQL 18 disables
//! `statement_timeout` before it processes `COMMIT` (`finish_xact_command` in postgres.c), and
//! `transaction_timeout` before it writes the commit record (`CommitTransaction` in xact.c).
//! The wait for synchronous standbys that follows the commit record has no limit and continues
//! after IE closes its connection, with the migration lock held. `ie migrate` therefore runs
//! only when `synchronous_standby_names` is empty, and the setting must not change during a
//! run.

use std::{cmp::Ordering, fmt, time::Duration};

use sqlx::{
    Connection, Executor, PgConnection, PgPool,
    migrate::{Migrate, MigrateError, Migration, MigrationType, Migrator},
    postgres::PgConnectOptions,
};
use thiserror::Error;
use tokio::time::{Instant, timeout, timeout_at};

use super::{
    ACQUIRE_TIMEOUT, DatabaseConfig, StorageError, classify,
    commit::{CommitOutcome, TransactionId, Unconfirmed, commit_outcome},
    pooled::PooledConnection,
    session_continues, sqlstate,
};

static MIGRATOR: Migrator = sqlx::migrate!();

/// SQLx's default history table. IE keeps SQLx's name and columns.
const HISTORY_TABLE: &str = "_sqlx_migrations";

/// Limit for opening the dedicated connection. No session exists yet to apply PostgreSQL's
/// limits to.
const CONNECT_TIMEOUT: Duration = ACQUIRE_TIMEOUT;

/// Limit for closing the dedicated connection: sending `Terminate` and shutting down the socket.
/// PostgreSQL does not answer, so there is no PostgreSQL limit to wait for.
const CLOSE_TIMEOUT: Duration = ACQUIRE_TIMEOUT;

/// The migrations embedded in this build from `migrations/`.
pub fn embedded() -> &'static Migrator {
    &MIGRATOR
}

/// Time limits of one `ie migrate` run.
///
/// The five PostgreSQL settings are sent when the dedicated session starts, before the
/// migration lock is requested. They apply to that session only, never to the Repository pool
/// or to the database. [`MigrationLimits::DEFAULT`] holds the approved values; tests may use
/// shorter ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MigrationLimits {
    /// `lock_timeout`: the longest wait for one lock, the migration lock included. PostgreSQL
    /// cancels the statement with `ERROR` 55P03.
    pub lock_timeout: Duration,
    /// `statement_timeout`: the longest run of one statement. PostgreSQL cancels it with
    /// `ERROR` 57014. In a multi-statement migration file it applies to each statement. It
    /// does not apply to the processing of `COMMIT`.
    pub statement_timeout: Duration,
    /// `transaction_timeout`: the longest transaction, including the implicit one of a single
    /// statement. PostgreSQL ends the session with `FATAL` 25P04. At `COMMIT` it bounds the
    /// deferred triggers, not what follows the commit record.
    pub transaction_timeout: Duration,
    /// `idle_in_transaction_session_timeout`: PostgreSQL ends a session that waits for the
    /// client inside a transaction this long, with `FATAL` 25P03.
    pub idle_in_transaction_session_timeout: Duration,
    /// `idle_session_timeout`: PostgreSQL ends a session that waits for the client outside a
    /// transaction this long, with `FATAL` 57P05. A session holding the migration lock for a
    /// client that is gone ends after this time.
    pub idle_session_timeout: Duration,
    /// How much longer than the PostgreSQL limit of a step IE waits for its answer.
    pub margin: Duration,
}

impl MigrationLimits {
    /// The approved limits.
    pub const DEFAULT: Self = Self {
        lock_timeout: Duration::from_secs(10),
        statement_timeout: Duration::from_secs(60),
        transaction_timeout: Duration::from_secs(120),
        idle_in_transaction_session_timeout: Duration::from_secs(30),
        idle_session_timeout: Duration::from_secs(30),
        margin: Duration::from_secs(5),
    };

    /// Adds the PostgreSQL settings to the startup parameters of the dedicated session.
    fn session_settings(&self, options: PgConnectOptions) -> PgConnectOptions {
        let milliseconds = |limit: Duration| format!("{}ms", limit.as_millis());
        options.options([
            ("lock_timeout", milliseconds(self.lock_timeout)),
            ("statement_timeout", milliseconds(self.statement_timeout)),
            (
                "transaction_timeout",
                milliseconds(self.transaction_timeout),
            ),
            (
                "idle_in_transaction_session_timeout",
                milliseconds(self.idle_in_transaction_session_timeout),
            ),
            (
                "idle_session_timeout",
                milliseconds(self.idle_session_timeout),
            ),
        ])
    }

    /// For one statement outside a migration transaction. `statement_timeout` bounds it, and
    /// `lock_timeout` bounds any lock wait within it.
    fn statement(&self) -> Deadline {
        Deadline::after(Instant::now(), self.statement_timeout + self.margin)
    }

    /// For every step of the transaction of one migration file, from `BEGIN` to `COMMIT`.
    /// `transaction_timeout` counts from `BEGIN`.
    fn transaction(&self, started: Instant) -> Deadline {
        Deadline::after(started, self.transaction_timeout + self.margin)
    }

    /// For `COMMIT`. `transaction_timeout` bounds the deferred triggers that run inside
    /// `COMMIT`; nothing in PostgreSQL bounds the local commit that follows. IE waits until the
    /// transaction deadline, and at least as long as for one statement after sending `COMMIT`.
    fn commit(&self, transaction: Deadline) -> Deadline {
        let statement = self.statement();
        if statement.at > transaction.at {
            statement
        } else {
            transaction
        }
    }
}

/// When IE stops waiting for a step, and the limit that set it.
#[derive(Clone, Copy, Debug)]
struct Deadline {
    at: Instant,
    limit: Duration,
}

impl Deadline {
    fn after(start: Instant, limit: Duration) -> Self {
        Self {
            at: start + limit,
            limit,
        }
    }
}

/// Why the applied history does not match the migrations of this build.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HistoryError {
    #[error("the migration history table does not exist; run `ie migrate`")]
    MissingTable,
    #[error("{0} migration(s) are not applied; run `ie migrate`")]
    Pending(usize),
    #[error("migration {0} is recorded as failed")]
    Failed(i64),
    #[error("migration {0} is applied but unknown to this build")]
    Unknown(i64),
    #[error("migration {0} is missing from the applied history")]
    Gap(i64),
    #[error("migration {0} was changed after it was applied")]
    ChecksumMismatch(i64),
    #[error("migration {0} is not a simple transactional migration in version order")]
    Unsupported(i64),
    #[error("migration {0} is recorded as applied, but this run did not apply it")]
    Unexpected(i64),
}

#[derive(Debug, Error)]
pub enum HistoryCheckError {
    #[error("could not read the migration history")]
    Database(#[source] StorageError),
    #[error("database migrations do not match this build")]
    Incompatible(#[source] HistoryError),
}

/// A PostgreSQL error code for diagnostics. It carries no data from the statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlState(pub Option<String>);

impl fmt::Display for SqlState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(code) => write!(f, " (SQLSTATE {code})"),
            None => Ok(()),
        }
    }
}

/// Why one step on the migration session failed. It carries no data from the statement.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum StepError {
    /// PostgreSQL answered with an `ERROR`, such as a lock or statement timeout. The session
    /// continues.
    #[error("PostgreSQL returned an error{0}")]
    Rejected(SqlState),
    /// The session ended (`FATAL`, `PANIC`), the connection failed, or SQLx could not process
    /// the answer. The session is not used again.
    #[error("the PostgreSQL session failed or ended{0}")]
    Unusable(SqlState),
    /// IE's deadline expired first. The session is in an unknown state and is not used again.
    #[error("PostgreSQL did not answer within {0:?}")]
    TimedOut(Duration),
    /// PostgreSQL reported the status of the transaction as neither committed nor aborted.
    #[error("PostgreSQL did not report the transaction as committed or aborted")]
    NoFinalStatus,
}

impl StepError {
    fn session_usable(&self) -> bool {
        matches!(self, Self::Rejected(_))
    }
}

impl From<sqlx::Error> for StepError {
    fn from(error: sqlx::Error) -> Self {
        let code = SqlState(sqlstate(&error));
        if session_continues(&error) {
            Self::Rejected(code)
        } else {
            Self::Unusable(code)
        }
    }
}

impl From<MigrateError> for StepError {
    fn from(error: MigrateError) -> Self {
        match error {
            MigrateError::Execute(error) => error.into(),
            // SQLx's PostgreSQL lock, unlock and history table creation report nothing else.
            _ => Self::Unusable(SqlState(None)),
        }
    }
}

/// Runs one step until `deadline`.
async fn step<T, E: Into<StepError>>(
    deadline: Deadline,
    step: impl Future<Output = Result<T, E>>,
) -> Result<T, StepError> {
    match timeout_at(deadline.at, step).await {
        Ok(result) => result.map_err(Into::into),
        Err(_) => Err(StepError::TimedOut(deadline.limit)),
    }
}

/// A failed `ie migrate` run. Each variant states what it means for the database.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum MigrationError {
    // Failures before any file of this run was applied.
    #[error("could not connect to PostgreSQL")]
    Connect(#[source] StorageError),
    #[error("could not check the replication setting; no migration was applied")]
    ReplicationCheck(#[source] StepError),
    #[error(
        "synchronous replication is configured (synchronous_standby_names is not empty), and \
         `ie migrate` does not support it; no migration was applied"
    )]
    SynchronousReplication,
    #[error("could not acquire the migration lock; no migration was applied")]
    Lock(#[source] StepError),
    #[error("could not read the migration history; no migration was applied")]
    ReadHistory(#[source] StepError),
    #[error("the migration history is incompatible; no migration was applied")]
    History(#[source] HistoryError),
    #[error("could not create the migration history table; no migration was applied")]
    CreateHistory(#[source] StepError),

    // The failing file is not applied. Files applied before it stay applied.
    #[error("migration {version} was not applied: it failed before COMMIT")]
    NotApplied {
        version: i64,
        #[source]
        cause: StepError,
    },
    #[error("migration {version} was not applied: its success record was not written as expected")]
    NotRecorded { version: i64 },
    /// PostgreSQL reports the transaction as aborted. `sqlstate` is the code of COMMIT's error;
    /// it is absent when SQLx reported success for a COMMIT that PostgreSQL rolled back.
    #[error("migration {version} was not applied: PostgreSQL rejected COMMIT{sqlstate}")]
    CommitRejected { version: i64, sqlstate: SqlState },

    // Whether the failing file is applied cannot be determined.
    #[error(
        "the outcome of migration {version} is unknown: COMMIT was sent but not confirmed; \
         check the migration history before running `ie migrate` again"
    )]
    CommitOutcomeUnknown {
        version: i64,
        #[source]
        cause: StepError,
    },

    // Everything up to this point is applied; a later step failed.
    #[error("migration {version} was applied, but COMMIT returned an error{sqlstate}")]
    CommitAppliedWithError { version: i64, sqlstate: SqlState },
    #[error("migration {version} was applied, but recording its execution time failed")]
    ExecutionTime {
        version: i64,
        #[source]
        cause: StepError,
    },
    #[error("migration {version} was applied, but no history row took its execution time")]
    ExecutionTimeNotRecorded { version: i64 },
    #[error("could not read the migration history after applying")]
    VerifyRead(#[source] StepError),
    #[error("the migration history does not match this build after applying")]
    VerifyHistory(#[source] HistoryError),
    #[error("every migration is applied, but the migration session did not end cleanly")]
    Cleanup(#[source] CleanupError),
}

impl MigrationError {
    /// Whether the session may still be used to release the migration lock after this failure.
    fn session_usable(&self) -> bool {
        match self {
            Self::ReplicationCheck(cause)
            | Self::Lock(cause)
            | Self::ReadHistory(cause)
            | Self::CreateHistory(cause)
            | Self::NotApplied { cause, .. }
            | Self::ExecutionTime { cause, .. }
            | Self::VerifyRead(cause) => cause.session_usable(),
            // An unknown COMMIT outcome never leaves a session IE trusts.
            Self::CommitOutcomeUnknown { .. } => false,
            Self::Connect(_)
            | Self::SynchronousReplication
            | Self::History(_)
            | Self::NotRecorded { .. }
            | Self::CommitRejected { .. }
            | Self::CommitAppliedWithError { .. }
            | Self::ExecutionTimeNotRecorded { .. }
            | Self::VerifyHistory(_)
            | Self::Cleanup(_) => true,
        }
    }
}

/// How ending the migration session failed. The explicit unlock, the end of IE's connection and
/// PostgreSQL's release of the lock are separate: PostgreSQL releases a session's advisory
/// locks when the session ends, and after closing its connection IE cannot confirm when that
/// happens.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CleanupError {
    /// IE sent nothing more on the session because its state was unknown.
    #[error(
        "the migration lock was not released explicitly because the session could not be used; \
         IE closed its connection, and PostgreSQL releases the lock when it ends the session"
    )]
    SessionUnusable,
    #[error(
        "could not release the migration lock explicitly; IE closed its connection, and \
         PostgreSQL releases the lock when it ends the session"
    )]
    Unlock(#[source] StepError),
    /// SQLx's unlock ignores the result of `pg_advisory_unlock`, so IE checks `pg_locks`.
    #[error(
        "PostgreSQL still lists the migration lock for the migration session after unlocking; \
         IE closed its connection, and PostgreSQL releases the lock when it ends the session"
    )]
    StillHeld,
    /// The unlock succeeded, but checking `pg_locks` failed.
    #[error(
        "could not confirm that the migration lock was released; IE closed its connection, and \
         PostgreSQL releases the lock when it ends the session"
    )]
    Unconfirmed(#[source] StepError),
    #[error("could not close the migration connection cleanly; IE dropped it")]
    Close,
}

/// A failed run, with the versions this run applied before the failure. They stay applied.
#[derive(Debug, PartialEq, Eq)]
pub struct MigrationFailure {
    pub applied: Vec<i64>,
    pub error: MigrationError,
    /// How ending the session failed after `error`. When only ending the session failed,
    /// `error` is [`MigrationError::Cleanup`] and this is `None`.
    pub cleanup: Option<CleanupError>,
}

/// Read-only check shared by `serve` and `doctor`: every migration of `migrator` is applied
/// and the history holds nothing else. It never creates, changes or locks anything. A pool
/// whose `min_connections` is not 0 is refused with [`StorageError::PoolMinConnections`].
pub async fn check_history(pool: &PgPool, migrator: &Migrator) -> Result<(), HistoryCheckError> {
    let migrations = supported(migrator).map_err(HistoryCheckError::Incompatible)?;
    let history = read_history_read_only(pool)
        .await
        .map_err(HistoryCheckError::Database)?
        .ok_or(HistoryCheckError::Incompatible(HistoryError::MissingTable))?;
    complete(migrations, &history).map_err(HistoryCheckError::Incompatible)
}

/// Applies the pending migrations of `migrator` with the approved limits. See
/// [`migrate_with_limits`].
pub async fn migrate(
    database: &DatabaseConfig,
    migrator: &Migrator,
) -> Result<Vec<i64>, MigrationFailure> {
    migrate_with_limits(database, migrator, &MigrationLimits::DEFAULT).await
}

/// Applies the pending migrations of `migrator` on a dedicated connection and returns the
/// versions applied by this run.
///
/// The steps run in one session: refuse a setup with synchronous standbys, take SQLx's
/// migration lock, check the whole history, create the history table on first use, apply each
/// pending file in its own transaction and check the history after it, check the history
/// again, release the lock and close the connection. Any failure stops the run without
/// retrying; files applied before it stay applied.
pub async fn migrate_with_limits(
    database: &DatabaseConfig,
    migrator: &Migrator,
    limits: &MigrationLimits,
) -> Result<Vec<i64>, MigrationFailure> {
    let mut applied = Vec::new();
    let (result, cleanup) = run(database, migrator, limits, &mut applied).await;
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(applied),
        (Ok(()), Err(cleanup)) => Err(MigrationFailure {
            applied,
            error: MigrationError::Cleanup(cleanup),
            cleanup: None,
        }),
        (Err(error), cleanup) => Err(MigrationFailure {
            applied,
            error,
            cleanup: cleanup.err(),
        }),
    }
}

/// Returns the result of the run and the result of ending the session.
async fn run(
    database: &DatabaseConfig,
    migrator: &Migrator,
    limits: &MigrationLimits,
    applied: &mut Vec<i64>,
) -> (Result<(), MigrationError>, Result<(), CleanupError>) {
    let migrations = match supported(migrator) {
        Ok(migrations) => migrations,
        Err(error) => return (Err(MigrationError::History(error)), Ok(())),
    };
    let mut conn = match connect(database, limits).await {
        Ok(conn) => conn,
        Err(error) => return (Err(error), Ok(())),
    };
    // Checked before the lock: a refused setup never takes or waits for the lock, so a backend
    // of an earlier run that still waits for a standby with the lock cannot hide the reason.
    if let Err(error) = check_replication(&mut conn, limits).await {
        if !error.session_usable() {
            // The lock was never requested, so there is nothing to release or report: dropping
            // the connection closes it.
            drop(conn);
            return (Err(error), Ok(()));
        }
        let ended = end_session(conn, limits, true, false).await;
        return (Err(error), ended);
    }
    // SQLx's session advisory lock, keyed on the database name. It is taken exactly once and
    // waits for any other `ie migrate` on the same database, at most `lock_timeout`.
    if let Err(cause) = step(limits.statement(), conn.lock()).await {
        // After an `ERROR` the lock was not granted. Otherwise it may or may not be held.
        let ended = end_session(conn, limits, cause.session_usable(), false).await;
        return (Err(MigrationError::Lock(cause)), ended);
    }
    let result = apply_pending(&mut conn, migrations, limits, applied).await;
    let usable = result
        .as_ref()
        .err()
        .is_none_or(MigrationError::session_usable);
    let ended = end_session(conn, limits, usable, true).await;
    (result, ended)
}

/// Opens the dedicated connection. It never joins a pool.
async fn connect(
    database: &DatabaseConfig,
    limits: &MigrationLimits,
) -> Result<PgConnection, MigrationError> {
    let options = database
        .connect_options()
        .map_err(MigrationError::Connect)?;
    let options = limits.session_settings(options);
    match timeout(CONNECT_TIMEOUT, PgConnection::connect_with(&options)).await {
        Ok(Ok(conn)) => Ok(conn),
        Ok(Err(error)) => Err(MigrationError::Connect(classify(error))),
        Err(_) => Err(MigrationError::Connect(StorageError::AcquireTimeout)),
    }
}

/// Allows a run only when PostgreSQL commits without waiting for synchronous standbys:
/// `synchronous_standby_names` is empty. The setting can change only through the server
/// configuration (`sighup`), so it holds for the whole run unless an administrator reloads a
/// changed configuration meanwhile, which the operating rules forbid. Checking again later in
/// the run would not close that gap.
async fn check_replication(
    conn: &mut PgConnection,
    limits: &MigrationLimits,
) -> Result<(), MigrationError> {
    let names: String = step(
        limits.statement(),
        sqlx::query_scalar("SHOW synchronous_standby_names").fetch_one(&mut *conn),
    )
    .await
    .map_err(MigrationError::ReplicationCheck)?;
    if names.is_empty() {
        Ok(())
    } else {
        Err(MigrationError::SynchronousReplication)
    }
}

async fn apply_pending(
    conn: &mut PgConnection,
    migrations: &[Migration],
    limits: &MigrationLimits,
    applied: &mut Vec<i64>,
) -> Result<(), MigrationError> {
    // A missing or empty history means a first run. Otherwise the history must be a valid
    // prefix of this build's migrations before any file is applied.
    let history = step(limits.statement(), read_history(conn))
        .await
        .map_err(MigrationError::ReadHistory)?;
    let done = match &history {
        Some(history) => inspect(migrations, history).map_err(MigrationError::History)?,
        None => {
            step(
                limits.statement(),
                conn.ensure_migrations_table(HISTORY_TABLE),
            )
            .await
            .map_err(MigrationError::CreateHistory)?;
            0
        }
    };
    for (index, migration) in migrations.iter().enumerate().skip(done) {
        apply(conn, migration, limits, applied).await?;
        // A deferred trigger or a later statement may have changed the history after the
        // checks inside the transaction. Stop before the next file if it did.
        let history = read_verified_history(conn, limits).await?;
        applied_exactly(migrations, &history, index + 1).map_err(MigrationError::VerifyHistory)?;
    }
    let history = read_verified_history(conn, limits).await?;
    complete(migrations, &history).map_err(MigrationError::VerifyHistory)
}

/// Reads the history after a file was applied.
async fn read_verified_history(
    conn: &mut PgConnection,
    limits: &MigrationLimits,
) -> Result<Vec<AppliedRow>, MigrationError> {
    step(limits.statement(), read_history(conn))
        .await
        .map_err(MigrationError::VerifyRead)?
        .ok_or(MigrationError::VerifyHistory(HistoryError::MissingTable))
}

/// Applies one file and records it in the same transaction, like SQLx. The version is added to
/// `applied` as soon as it is known to be committed, so a later failure still reports it as
/// applied.
async fn apply(
    conn: &mut PgConnection,
    migration: &Migration,
    limits: &MigrationLimits,
    applied: &mut Vec<i64>,
) -> Result<(), MigrationError> {
    let version = migration.version;
    let not_applied = |cause| MigrationError::NotApplied { version, cause };
    let started = Instant::now();
    let deadline = limits.transaction(started);
    // Until COMMIT is sent, every failure leaves the file unapplied: PostgreSQL never commits
    // without COMMIT. Dropping the transaction queues a ROLLBACK that SQLx sends before the
    // next statement on this session; a session that cannot be used is closed instead.
    let mut tx = step(deadline, conn.begin()).await.map_err(not_applied)?;
    step(deadline, (&mut *tx).execute(migration.sql.clone()))
        .await
        .map_err(not_applied)?;
    let inserted = step(
        deadline,
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES ($1, $2, TRUE, $3, -1)",
        )
        .bind(version)
        .bind(migration.description.as_ref())
        .bind(migration.checksum.as_ref())
        .execute(&mut *tx),
    )
    .await
    .map_err(not_applied)?;
    // Deferred constraint checks and constraint triggers would otherwise run inside COMMIT,
    // after the read-back below. Run the ones queued so far now: a failure here leaves the file
    // unapplied, and a change they make to the history is read back. A trigger can still queue
    // new deferred work that runs inside COMMIT; the history check after COMMIT finds what it
    // changes in the history.
    step(
        deadline,
        (&mut *tx).execute("SET CONSTRAINTS ALL IMMEDIATE"),
    )
    .await
    .map_err(not_applied)?;
    // A trigger or rule can suppress or change the success record. COMMIT only a file whose
    // record reads back exactly as written.
    let recorded: Option<(Vec<u8>, bool)> = step(
        deadline,
        sqlx::query_as("SELECT checksum, success FROM _sqlx_migrations WHERE version = $1")
            .bind(version)
            .fetch_optional(&mut *tx),
    )
    .await
    .map_err(not_applied)?;
    let expected = (migration.checksum.as_ref(), true);
    if inserted.rows_affected() != 1
        || recorded
            .as_ref()
            .map(|(checksum, success)| (checksum.as_slice(), *success))
            != Some(expected)
    {
        return Err(MigrationError::NotRecorded { version });
    }
    let xid = step(deadline, TransactionId::current(&mut tx))
        .await
        .map_err(not_applied)?;

    let commit = limits.commit(deadline);
    let Ok(result) = timeout_at(commit.at, tx.commit()).await else {
        return Err(MigrationError::CommitOutcomeUnknown {
            version,
            cause: StepError::TimedOut(commit.limit),
        });
    };
    // Asked whether COMMIT succeeded or not: SQLx's success does not prove that PostgreSQL
    // committed.
    let status = limits.statement();
    match commit_outcome(conn, &xid, result, status.at).await {
        CommitOutcome::Committed => {}
        CommitOutcome::NotApplied(error) => {
            return Err(MigrationError::CommitRejected {
                version,
                sqlstate: SqlState(error.as_ref().and_then(sqlstate)),
            });
        }
        CommitOutcome::AppliedWithError(error) => {
            applied.push(version);
            return Err(MigrationError::CommitAppliedWithError {
                version,
                sqlstate: SqlState(sqlstate(&error)),
            });
        }
        CommitOutcome::Unknown(reason) => {
            let cause = match reason {
                Unconfirmed::Commit(error) | Unconfirmed::Status(error) => error.into(),
                Unconfirmed::StatusTimedOut => StepError::TimedOut(status.limit),
                Unconfirmed::NotFinal => StepError::NoFinalStatus,
            };
            return Err(MigrationError::CommitOutcomeUnknown { version, cause });
        }
    }
    applied.push(version);

    // As in SQLx, the execution time is recorded after the commit. A failure here leaves the
    // file applied.
    let nanos = i64::try_from(started.elapsed().as_nanos()).unwrap_or(i64::MAX);
    let updated = step(
        limits.statement(),
        sqlx::query("UPDATE _sqlx_migrations SET execution_time = $1 WHERE version = $2")
            .bind(nanos)
            .bind(version)
            .execute(&mut *conn),
    )
    .await
    .map_err(|cause| MigrationError::ExecutionTime { version, cause })?;
    if updated.rows_affected() != 1 {
        return Err(MigrationError::ExecutionTimeNotRecorded { version });
    }
    Ok(())
}

/// Ends the migration session. `usable` says whether the session may still be used, and
/// `locked` whether it holds the migration lock.
///
/// A usable session that holds the lock releases it with SQLx's `unlock`. SQLx ignores the
/// result of `pg_advisory_unlock`, so IE then checks in `pg_locks` that the session no longer
/// holds the migration lock ([`holds_migration_lock`]); only then is the release confirmed. A
/// lock still listed and a check that fails are reported apart. Otherwise IE sends nothing more
/// and closes its connection: PostgreSQL releases the session's advisory locks when it ends the
/// session, which it does when it next reads from or writes to the closed socket, or at the
/// latest when one of the session's timeouts expires. IE cannot observe that release.
async fn end_session(
    mut conn: PgConnection,
    limits: &MigrationLimits,
    usable: bool,
    locked: bool,
) -> Result<(), CleanupError> {
    if !usable {
        drop(conn);
        return Err(CleanupError::SessionUnusable);
    }
    if locked {
        if let Err(cause) = step(limits.statement(), conn.unlock()).await {
            close(conn, cause.session_usable()).await;
            return Err(CleanupError::Unlock(cause));
        }
        match step(limits.statement(), holds_migration_lock(&mut conn)).await {
            Ok(false) => {}
            Ok(true) => {
                close(conn, true).await;
                return Err(CleanupError::StillHeld);
            }
            Err(cause) => {
                close(conn, cause.session_usable()).await;
                return Err(CleanupError::Unconfirmed(cause));
            }
        }
    }
    match timeout(CLOSE_TIMEOUT, conn.close()).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(_)) | Err(_) => Err(CleanupError::Close),
    }
}

/// Closes the connection after a cleanup failure that is already reported. A usable session is
/// told to terminate; otherwise, or if that fails, dropping the connection closes the socket.
async fn close(conn: PgConnection, usable: bool) {
    if usable && let Ok(Err(error)) = timeout(CLOSE_TIMEOUT, conn.close()).await {
        tracing::debug!(
            sqlstate = sqlstate(&error),
            "closing the migration connection failed"
        );
    }
}

/// Whether this session still holds SQLx's migration lock, as `pg_locks` lists it.
///
/// SQLx 0.9.1 (`generate_lock_id` in sqlx-postgres `migrate.rs`) locks with
/// `pg_advisory_lock(key)`, where `key` is `0x3d32ad9e` times the CRC-32/ISO-HDLC of the
/// UTF-8 bytes of `current_database()` as SQLx receives them (its sessions use UTF-8), as a
/// positive `i64`. PostgreSQL 18's `crc32(bytea)` computes the same CRC, and `convert_to` gives
/// the same UTF-8 bytes, so the key is derived here exactly as SQLx derives it. `pg_locks` lists
/// a `bigint` advisory key with its high half in `classid`, its low half in `objid` and
/// `objsubid` 1, in the database it was taken in; `pg_advisory_lock` takes it in
/// `ExclusiveLock` mode. Any other advisory lock of the session, such as one a migration file
/// took, is not the migration lock: IE neither counts nor releases it, and PostgreSQL releases
/// it when the session ends.
async fn holds_migration_lock(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "WITH migration_lock AS ( \
             SELECT 0x3d32ad9e * crc32(convert_to(current_database(), 'UTF8')) AS key \
         ) \
         SELECT EXISTS ( \
             SELECT 1 FROM pg_locks, migration_lock \
             WHERE locktype = 'advisory' \
               AND database = (SELECT oid FROM pg_database WHERE datname = current_database()) \
               AND pid = pg_backend_pid() \
               AND classid::bigint = key >> 32 \
               AND objid::bigint = key & 4294967295 \
               AND objsubid = 1 \
               AND mode = 'ExclusiveLock' \
               AND granted \
         )",
    )
    .fetch_one(conn)
    .await
}

#[derive(Debug)]
struct AppliedRow {
    version: i64,
    checksum: Vec<u8>,
    success: bool,
}

/// Reads the history in version order, or `None` when the history table does not exist.
async fn read_history(conn: &mut PgConnection) -> Result<Option<Vec<AppliedRow>>, sqlx::Error> {
    // to_regclass resolves the unqualified name through search_path, as SQLx does.
    let exists: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(&mut *conn)
        .await?;
    if !exists {
        return Ok(None);
    }
    let rows: Vec<(i64, Vec<u8>, bool)> =
        sqlx::query_as("SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut *conn)
            .await?;
    Ok(Some(
        rows.into_iter()
            .map(|(version, checksum, success)| AppliedRow {
                version,
                checksum,
                success,
            })
            .collect(),
    ))
}

/// A pool whose `min_connections` is not 0 is refused, as by `PostgresStore::new` (R2-N02).
async fn read_history_read_only(pool: &PgPool) -> Result<Option<Vec<AppliedRow>>, StorageError> {
    let mut conn = PooledConnection::acquire(pool).await?;
    // The transaction mode makes PostgreSQL refuse any write from this check.
    let mut tx = conn
        .conn
        .begin_with("BEGIN READ ONLY")
        .await
        .map_err(classify)?;
    let history = read_history(&mut tx).await.map_err(classify)?;
    tx.rollback().await.map_err(classify)?;
    Ok(history)
}

/// IE applies only plain `.sql` files that run in a transaction, in increasing version order.
fn supported(migrator: &Migrator) -> Result<&[Migration], HistoryError> {
    let migrations = migrator.iter().as_slice();
    let mut previous = 0;
    for migration in migrations {
        if migration.migration_type != MigrationType::Simple
            || migration.no_tx
            || migration.version <= previous
        {
            return Err(HistoryError::Unsupported(migration.version));
        }
        previous = migration.version;
    }
    Ok(migrations)
}

/// Checks that the history, in version order, matches the first `history.len()` migrations by
/// version, checksum and success, and returns how many are applied.
fn inspect(migrations: &[Migration], history: &[AppliedRow]) -> Result<usize, HistoryError> {
    for (index, row) in history.iter().enumerate() {
        // History rows past the last migration have versions beyond every known one.
        let Some(expected) = migrations.get(index) else {
            return Err(HistoryError::Unknown(row.version));
        };
        if row.version != expected.version {
            let known = migrations.iter().any(|m| m.version == row.version);
            return Err(if known {
                HistoryError::Gap(expected.version)
            } else {
                HistoryError::Unknown(row.version)
            });
        }
        if !row.success {
            return Err(HistoryError::Failed(row.version));
        }
        if row.checksum != *expected.checksum {
            return Err(HistoryError::ChecksumMismatch(row.version));
        }
    }
    Ok(history.len())
}

/// Checks that the history holds exactly the first `count` migrations: those applied before this
/// run and those this run applied, and nothing more.
fn applied_exactly(
    migrations: &[Migration],
    history: &[AppliedRow],
    count: usize,
) -> Result<(), HistoryError> {
    let recorded = inspect(migrations, history)?;
    // `inspect` accepts only a prefix of `migrations`, so `recorded` and `count` both index into
    // it where they are used: `recorded < count <= migrations.len()`, or
    // `count < recorded <= migrations.len()`.
    match recorded.cmp(&count) {
        Ordering::Equal => Ok(()),
        Ordering::Less => Err(HistoryError::Gap(migrations[recorded].version)),
        Ordering::Greater => Err(HistoryError::Unexpected(migrations[count].version)),
    }
}

fn complete(migrations: &[Migration], history: &[AppliedRow]) -> Result<(), HistoryError> {
    match migrations.len() - inspect(migrations, history)? {
        0 => Ok(()),
        pending => Err(HistoryError::Pending(pending)),
    }
}

#[cfg(test)]
mod tests {
    use sqlx::SqlSafeStr;

    use super::*;

    fn migration(version: i64, sql: &'static str) -> Migration {
        Migration::new(
            version,
            "test".into(),
            MigrationType::Simple,
            sql.into_sql_str(),
            false,
        )
    }

    fn set() -> Vec<Migration> {
        vec![
            migration(1, "SELECT 1"),
            migration(2, "SELECT 2"),
            migration(3, "SELECT 3"),
        ]
    }

    fn row(migration: &Migration) -> AppliedRow {
        AppliedRow {
            version: migration.version,
            checksum: migration.checksum.to_vec(),
            success: true,
        }
    }

    #[test]
    fn valid_prefixes_are_accepted() {
        let migrations = set();
        for applied in 0..=migrations.len() {
            let history: Vec<_> = migrations[..applied].iter().map(row).collect();
            assert_eq!(inspect(&migrations, &history), Ok(applied));
        }
        let history: Vec<_> = migrations.iter().map(row).collect();
        assert_eq!(complete(&migrations, &history), Ok(()));
        assert_eq!(
            complete(&migrations, &history[..1]),
            Err(HistoryError::Pending(2))
        );
    }

    #[test]
    fn invalid_histories_are_rejected() {
        let migrations = set();
        let unknown = migration(4, "SELECT 4");
        let mut changed = row(&migrations[2]);
        changed.checksum[0] ^= 1;
        let mut failed = row(&migrations[1]);
        failed.success = false;

        let cases = [
            (
                vec![row(&migrations[0]), row(&migrations[2])],
                HistoryError::Gap(2),
            ),
            (vec![row(&migrations[1])], HistoryError::Gap(1)),
            (vec![row(&migrations[0]), changed], HistoryError::Gap(2)),
            (
                vec![row(&migrations[0]), row(&migrations[1]), {
                    let mut changed = row(&migrations[2]);
                    changed.checksum.pop();
                    changed
                }],
                HistoryError::ChecksumMismatch(3),
            ),
            (vec![row(&migrations[0]), failed], HistoryError::Failed(2)),
            (vec![row(&unknown)], HistoryError::Unknown(4)),
            (
                migrations.iter().chain([&unknown]).map(row).collect(),
                HistoryError::Unknown(4),
            ),
            (
                vec![AppliedRow {
                    version: 0,
                    checksum: Vec::new(),
                    success: true,
                }],
                HistoryError::Unknown(0),
            ),
        ];
        for (history, error) in cases {
            assert_eq!(inspect(&migrations, &history), Err(error.clone()));
            assert_eq!(complete(&migrations, &history), Err(error));
        }
    }

    /// After each file, the history must hold exactly the files applied so far.
    #[test]
    fn the_history_after_a_file_must_end_at_that_file() {
        let migrations = set();
        let history: Vec<_> = migrations.iter().map(row).collect();
        for count in 1..=migrations.len() {
            assert_eq!(
                applied_exactly(&migrations, &history[..count], count),
                Ok(())
            );
        }
        // The row of the file just applied is gone.
        assert_eq!(
            applied_exactly(&migrations, &history[..1], 2),
            Err(HistoryError::Gap(2))
        );
        assert_eq!(
            applied_exactly(&migrations, &[], 1),
            Err(HistoryError::Gap(1))
        );
        // A row for a file this run has not applied yet.
        assert_eq!(
            applied_exactly(&migrations, &history[..3], 2),
            Err(HistoryError::Unexpected(3))
        );
        // The row of the file just applied was changed.
        let mut failed = row(&migrations[1]);
        failed.success = false;
        assert_eq!(
            applied_exactly(&migrations, &[row(&migrations[0]), failed], 2),
            Err(HistoryError::Failed(2))
        );
        let mut changed = row(&migrations[1]);
        changed.checksum[0] ^= 1;
        assert_eq!(
            applied_exactly(&migrations, &[row(&migrations[0]), changed], 2),
            Err(HistoryError::ChecksumMismatch(2))
        );
        let mut moved = row(&migrations[1]);
        moved.version = 20;
        assert_eq!(
            applied_exactly(&migrations, &[row(&migrations[0]), moved], 2),
            Err(HistoryError::Unknown(20))
        );
    }

    #[test]
    fn unsupported_migration_sets_are_rejected() {
        let no_tx = Migration::new(
            2,
            "test".into(),
            MigrationType::Simple,
            "SELECT 1".into_sql_str(),
            true,
        );
        let reversible = Migration::new(
            2,
            "test".into(),
            MigrationType::ReversibleUp,
            "SELECT 1".into_sql_str(),
            false,
        );
        for (migrations, version) in [
            (vec![migration(1, "SELECT 1"), no_tx], 2),
            (vec![migration(1, "SELECT 1"), reversible], 2),
            (vec![migration(0, "SELECT 1")], 0),
        ] {
            let migrator = Migrator::with_migrations(migrations);
            assert_eq!(
                supported(&migrator),
                Err(HistoryError::Unsupported(version))
            );
        }
    }

    #[test]
    fn embedded_migrations_are_supported_and_platform_independent() {
        let migrations = supported(embedded()).unwrap();
        let versions: Vec<_> = migrations.iter().map(|m| m.version).collect();
        assert_eq!(versions, [1, 2, 3, 4, 5]);
        for migration in migrations {
            // SQLx checksums the bytes. A CRLF checkout would change every checksum.
            assert!(
                !migration.sql.as_str().contains('\r'),
                "{}",
                migration.version
            );
        }
    }

    #[test]
    fn errors_do_not_include_statement_details() {
        let error = MigrationError::NotApplied {
            version: 2,
            cause: StepError::Rejected(SqlState(Some("42601".into()))),
        };
        assert_eq!(
            error.to_string(),
            "migration 2 was not applied: it failed before COMMIT"
        );
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "PostgreSQL returned an error (SQLSTATE 42601)"
        );
        assert_eq!(
            StepError::TimedOut(Duration::from_secs(65)).to_string(),
            "PostgreSQL did not answer within 65s"
        );
        assert_eq!(
            MigrationError::SynchronousReplication.to_string(),
            "synchronous replication is configured (synchronous_standby_names is not empty), \
             and `ie migrate` does not support it; no migration was applied"
        );
        assert_eq!(
            MigrationError::ReplicationCheck(StepError::TimedOut(Duration::from_secs(65)))
                .to_string(),
            "could not check the replication setting; no migration was applied"
        );
        assert_eq!(
            MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: StepError::NoFinalStatus
            }
            .to_string(),
            "the outcome of migration 2 is unknown: COMMIT was sent but not confirmed; \
             check the migration history before running `ie migrate` again"
        );
        assert_eq!(
            MigrationError::CommitRejected {
                version: 2,
                sqlstate: SqlState(None)
            }
            .to_string(),
            "migration 2 was not applied: PostgreSQL rejected COMMIT"
        );
        assert_eq!(
            HistoryError::Unexpected(3).to_string(),
            "migration 3 is recorded as applied, but this run did not apply it"
        );
    }

    #[test]
    fn the_approved_limits_are_sent_to_the_migration_session_only() {
        assert_eq!(
            MigrationLimits::DEFAULT,
            MigrationLimits {
                lock_timeout: Duration::from_secs(10),
                statement_timeout: Duration::from_secs(60),
                transaction_timeout: Duration::from_secs(120),
                idle_in_transaction_session_timeout: Duration::from_secs(30),
                idle_session_timeout: Duration::from_secs(30),
                margin: Duration::from_secs(5),
            }
        );
        let options =
            MigrationLimits::DEFAULT.session_settings(PgConnectOptions::new_without_pgpass());
        assert_eq!(
            options.get_options(),
            Some(
                "-c lock_timeout=10000ms -c statement_timeout=60000ms \
                 -c transaction_timeout=120000ms -c idle_in_transaction_session_timeout=30000ms \
                 -c idle_session_timeout=30000ms"
            )
        );
    }

    /// IE waits longer than the PostgreSQL limit that bounds each step.
    #[test]
    fn client_deadlines_follow_the_postgres_limits() {
        let limits = MigrationLimits::DEFAULT;
        let before = Instant::now();
        let statement = limits.statement();
        assert_eq!(statement.limit, Duration::from_secs(65));
        assert!(statement.at >= before + Duration::from_secs(65));

        let started = Instant::now();
        let transaction = limits.transaction(started);
        assert_eq!(transaction.limit, Duration::from_secs(125));
        assert_eq!(transaction.at, started + Duration::from_secs(125));
        // Early in the transaction, its own deadline is the later one.
        assert_eq!(limits.commit(transaction).limit, Duration::from_secs(125));
        // Late in it, `statement_timeout` of COMMIT itself ends later.
        let late = limits.transaction(started - Duration::from_secs(100));
        assert_eq!(limits.commit(late).limit, Duration::from_secs(65));
    }

    #[test]
    fn only_a_postgres_error_leaves_the_session_usable() {
        let rejected = StepError::Rejected(SqlState(Some("55P03".into())));
        assert!(rejected.session_usable());
        assert!(!StepError::Unusable(SqlState(Some("57P01".into()))).session_usable());
        assert!(!StepError::TimedOut(Duration::from_secs(65)).session_usable());
        assert!(
            !StepError::from(sqlx::Error::Io(std::io::ErrorKind::ConnectionReset.into()))
                .session_usable()
        );
        assert!(
            MigrationError::NotApplied {
                version: 2,
                cause: rejected.clone()
            }
            .session_usable()
        );
        // Even after an `ERROR`, an unknown COMMIT outcome retires the session.
        assert!(
            !MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: rejected
            }
            .session_usable()
        );
        assert!(
            MigrationError::CommitRejected {
                version: 2,
                sqlstate: SqlState(None)
            }
            .session_usable()
        );
        assert!(!StepError::NoFinalStatus.session_usable());
        // A refused replication setup leaves a session that can still be closed cleanly; a
        // failed check follows the session state of its cause.
        assert!(MigrationError::SynchronousReplication.session_usable());
        assert!(
            MigrationError::ReplicationCheck(StepError::Rejected(SqlState(None))).session_usable()
        );
        assert!(
            !MigrationError::ReplicationCheck(StepError::TimedOut(Duration::from_secs(65)))
                .session_usable()
        );
        assert!(MigrationError::VerifyHistory(HistoryError::Unexpected(3)).session_usable());
    }
}
