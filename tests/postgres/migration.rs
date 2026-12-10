//! `ie migrate` on a real PostgreSQL: the history checks, the COMMIT outcome classes, the
//! history write checks and the time limits of the migration session.

use integration_engine::storage::migration::{
    self, CleanupError, HistoryCheckError, HistoryError, MigrationError, MigrationFailure,
    MigrationLimits, SqlState, StepError,
};
use sqlx::{
    Connection, PgConnection, PgPool, SqlSafeStr,
    migrate::{Migrate, Migration, MigrationType, Migrator},
    postgres::PgConnectOptions,
};

use super::*;
use crate::{
    proxy::{CommitFault, StatementFault},
    support::{
        GATE, Gate, admin_pool, advisory_waiter, at_commit, blocked_by, database_config,
        database_url, execute, exists, is_waiting, poll, scalar_i64, set_synchronous_standby_names,
        terminate,
    },
};

const FIRST: &str = "CREATE TABLE first_probe (id integer)";
const SECOND: &str = "CREATE TABLE second_probe (id integer)";
const THIRD: &str = "CREATE TABLE third_probe (id integer)";
/// The statement that asks PostgreSQL for the status of a transaction after COMMIT.
pub(crate) const STATUS_QUERY: &str = "SELECT pg_xact_status";
/// SQLx 0.9.1's migration lock key for the session's database, in SQL.
const MIGRATION_LOCK_KEY: &str = "0x3d32ad9e * crc32(convert_to(current_database(), 'UTF8'))";
/// Waits for the lock that [`hold_first_probe`] holds.
const ALTER_FIRST: &str = "ALTER TABLE first_probe ADD COLUMN extra integer";

fn embedded(count: usize) -> Vec<Migration> {
    migration::embedded().iter().take(count).cloned().collect()
}

pub(crate) fn custom(version: i64, sql: &'static str) -> Migration {
    Migration::new(
        version,
        "test".into(),
        MigrationType::Simple,
        sql.into_sql_str(),
        false,
    )
}

pub(crate) fn migrator(migrations: Vec<Migration>) -> Migrator {
    Migrator::with_migrations(migrations)
}

fn first_only() -> Migrator {
    migrator(vec![custom(1, FIRST)])
}

/// The first and third probe files around `second`.
fn probes(second: &'static str) -> Migrator {
    migrator(vec![custom(1, FIRST), custom(2, second), custom(3, THIRD)])
}

pub(crate) fn sqlstate(code: &str) -> SqlState {
    SqlState(Some(code.into()))
}

fn rejected(code: &str) -> StepError {
    StepError::Rejected(sqlstate(code))
}

/// Limits for runs that a test holds at a gate for as long as it needs. Only the lock wait is
/// longer than approved.
pub(crate) fn patient() -> MigrationLimits {
    MigrationLimits {
        lock_timeout: Duration::from_secs(60),
        ..MigrationLimits::DEFAULT
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HistoryRow {
    pub(crate) version: i64,
    pub(crate) success: bool,
    pub(crate) checksum: Vec<u8>,
    pub(crate) execution_time: i64,
}

pub(crate) async fn history(pool: &PgPool) -> Vec<HistoryRow> {
    let rows: Vec<(i64, bool, Vec<u8>, i64)> = sqlx::query_as(
        "SELECT version, success, checksum, execution_time FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter()
        .map(|(version, success, checksum, execution_time)| HistoryRow {
            version,
            success,
            checksum,
            execution_time,
        })
        .collect()
}

pub(crate) async fn versions(pool: &PgPool) -> Vec<i64> {
    history(pool).await.iter().map(|row| row.version).collect()
}

async fn advisory_locks(pool: &PgPool) -> i64 {
    scalar_i64(
        pool,
        "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND granted",
    )
    .await
}

/// No session holds an advisory lock, so the migration lock is free. After a run that
/// released its lock explicitly, this holds at once.
pub(crate) async fn assert_no_advisory_locks(pool: &PgPool) {
    assert_eq!(
        advisory_locks(pool).await,
        0,
        "an advisory lock is still held"
    );
}

/// Waits until PostgreSQL has ended a migration session that IE closed without unlocking, and
/// with it released the migration lock.
pub(crate) async fn wait_for_lock_release(pool: &PgPool) {
    poll(
        "PostgreSQL to end the session and release its lock",
        || async { (advisory_locks(pool).await == 0).then_some(()) },
    )
    .await;
}

/// Holds a lock on `first_probe` in a transaction of the admin pool, so that [`ALTER_FIRST`]
/// waits. Returns the transaction and the PID of its backend.
async fn hold_first_probe(admin: &PgPool) -> (sqlx::Transaction<'static, sqlx::Postgres>, i32) {
    let mut holder = admin.begin().await.unwrap();
    sqlx::query("LOCK TABLE first_probe IN ACCESS SHARE MODE")
        .execute(&mut *holder)
        .await
        .unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    (holder, pid)
}

async fn has_column(pool: &PgPool, table: &str, column: &str) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
         WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2)",
    )
    .bind(table)
    .bind(column)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn run(db: &Cluster, migrator: &Migrator) -> Result<Vec<i64>, MigrationFailure> {
    migration::migrate(&db.config(PASSWORD), migrator).await
}

async fn run_with(
    db: &Cluster,
    migrator: &Migrator,
    limits: MigrationLimits,
) -> Result<Vec<i64>, MigrationFailure> {
    migration::migrate_with_limits(&db.config(PASSWORD), migrator, &limits).await
}

/// A new database `name` with the first probe file applied, and a pool on it.
async fn first_applied_in(db: &Cluster, admin: &PgPool, name: &str) -> PgPool {
    execute(
        admin,
        sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")),
    )
    .await;
    let config = database_config(db, name);
    assert_eq!(
        migration::migrate(&config, &first_only()).await,
        Ok(vec![1])
    );
    storage::connect(&config, 1).await.unwrap()
}

/// Limits under which a stalled answer ends IE's wait after two seconds.
fn short() -> MigrationLimits {
    MigrationLimits {
        statement_timeout: Duration::from_secs(1),
        margin: Duration::from_secs(1),
        ..MigrationLimits::DEFAULT
    }
}

/// Whether another session can take the migration lock of the pool's database now. The lock is
/// taken for the statement's transaction only and released at its end.
async fn migration_lock_free(pool: &PgPool) -> bool {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT pg_try_advisory_xact_lock({MIGRATION_LOCK_KEY})"
    )))
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn migrate_applies_every_file_once_and_matches_the_schema() {
    if reexec_without_pg_environment(
        "migration::migrate_applies_every_file_once_and_matches_the_schema",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert!(!exists(&admin, "_sqlx_migrations").await);

    assert_eq!(
        run(&db, migration::embedded()).await,
        Ok(vec![1, 2, 3, 4, 5])
    );
    let first = history(&admin).await;
    assert_eq!(first.len(), 5);
    for (row, expected) in first.iter().zip(migration::embedded().iter()) {
        assert_eq!(row.version, expected.version);
        assert!(row.success);
        assert_eq!(row.checksum, *expected.checksum);
        assert!(row.execution_time >= 0, "execution time was not recorded");
    }
    migration::check_history(&admin, migration::embedded())
        .await
        .unwrap();

    // Re-running changes nothing, including the recorded execution times.
    assert_eq!(run(&db, migration::embedded()).await, Ok(vec![]));
    assert_eq!(history(&admin).await, first);
    assert_no_advisory_locks(&admin).await;

    // 71 columns in six tables, with the approved types and nullability.
    let columns: Vec<(String, String, String, String, Option<i32>)> = sqlx::query_as(
        "SELECT c.table_name::text, c.column_name::text, c.data_type::text, c.is_nullable::text, \
         c.datetime_precision \
         FROM information_schema.columns c \
         WHERE c.table_schema = 'public' AND c.table_name <> '_sqlx_migrations' \
         ORDER BY c.table_name, c.ordinal_position",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    let count = |table: &str| columns.iter().filter(|c| c.0 == table).count();
    assert_eq!(
        [
            count("connections"),
            count("resource_states"),
            count("todoist_projects"),
            count("todoist_tasks"),
            count("api_keys"),
            count("api_key_permissions")
        ],
        [5, 6, 20, 31, 6, 3]
    );
    assert_eq!(columns.len(), 71);
    let timestamps: Vec<_> = columns
        .iter()
        .filter(|c| c.2.starts_with("timestamp"))
        .collect();
    assert_eq!(timestamps.len(), 13);
    assert!(timestamps.iter().all(|c| c.4 == Some(6)));
    assert_eq!(
        timestamps
            .iter()
            .filter(|c| c.2 == "timestamp without time zone")
            .map(|c| c.1.as_str())
            .collect::<Vec<_>>(),
        ["due_local_datetime"]
    );
    let not_null = |table: &str| {
        columns
            .iter()
            .filter(|c| c.0 == table && c.3 == "NO")
            .map(|c| c.1.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        not_null("connections"),
        [
            "connection_id",
            "provider",
            "display_name",
            "created_at",
            "updated_at"
        ]
    );
    assert_eq!(not_null("resource_states"), ["connection_id", "resource"]);
    assert_eq!(
        not_null("api_keys"),
        ["api_key_id", "name", "key_hash", "created_at"]
    );
    assert_eq!(
        not_null("api_key_permissions"),
        ["api_key_id", "connection_id", "permission"]
    );
    assert_eq!(
        not_null("todoist_projects"),
        [
            "connection_id",
            "project_id",
            "name",
            "description",
            "color",
            "child_order",
            "default_order",
            "is_collapsed",
            "is_favorite",
            "is_shared",
            "is_inbox",
            "is_frozen",
            "view_style"
        ]
    );
    assert_eq!(
        not_null("todoist_tasks"),
        [
            "connection_id",
            "task_id",
            "content",
            "description",
            "priority",
            "labels",
            "project_id",
            "child_order",
            "day_order",
            "is_collapsed",
            "user_id"
        ]
    );

    // Only primary key indexes and the unique key hash, and no ENUM types for provider,
    // resource or permission.
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT indexname::text FROM pg_indexes WHERE schemaname = 'public' \
         AND tablename <> '_sqlx_migrations' ORDER BY indexname",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(
        indexes,
        [
            "api_key_permissions_pkey",
            "api_keys_key_hash_key",
            "api_keys_pkey",
            "connections_pkey",
            "resource_states_pkey",
            "todoist_projects_pkey",
            "todoist_tasks_pkey"
        ]
    );
    assert_eq!(
        scalar_i64(&admin, "SELECT count(*) FROM pg_type WHERE typtype = 'e'").await,
        0
    );
    // Every dependent table references connections with ON DELETE CASCADE.
    let cascades: Vec<String> = sqlx::query_scalar(
        "SELECT conrelid::regclass::text FROM pg_constraint \
         WHERE contype = 'f' AND confrelid = 'connections'::regclass AND confdeltype = 'c' \
         ORDER BY 1",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(
        cascades,
        [
            "api_key_permissions",
            "resource_states",
            "todoist_projects",
            "todoist_tasks"
        ]
    );
    // The permissions also cascade from their API key.
    let key_cascades: Vec<String> = sqlx::query_scalar(
        "SELECT conrelid::regclass::text FROM pg_constraint \
         WHERE contype = 'f' AND confrelid = 'api_keys'::regclass AND confdeltype = 'c'",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(key_cascades, ["api_key_permissions"]);
    assert_eq!(
        scalar_i64(
            &admin,
            "SELECT count(*) FROM pg_constraint WHERE contype = 'f'"
        )
        .await,
        5
    );
}

#[tokio::test]
async fn migrate_continues_from_a_valid_prefix_and_from_an_empty_history() {
    if reexec_without_pg_environment(
        "migration::migrate_continues_from_a_valid_prefix_and_from_an_empty_history",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &migrator(embedded(1))).await, Ok(vec![1]));
    assert!(exists(&admin, "connections").await);
    assert!(!exists(&admin, "resource_states").await);
    assert_eq!(run(&db, migration::embedded()).await, Ok(vec![2, 3, 4, 5]));
    assert_eq!(versions(&admin).await, [1, 2, 3, 4, 5]);

    // An existing but empty history table is a first run.
    execute(&admin, "CREATE DATABASE empty_history").await;
    let empty = storage::connect(&database_config(&db, "empty_history"), 1)
        .await
        .unwrap();
    execute(
        &empty,
        "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, \
         installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, \
         checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL)",
    )
    .await;
    assert_eq!(
        migration::migrate(
            &database_config(&db, "empty_history"),
            migration::embedded()
        )
        .await,
        Ok(vec![1, 2, 3, 4, 5])
    );
    assert_eq!(versions(&empty).await, [1, 2, 3, 4, 5]);
}

/// A database at the end of Phase 2 (0001 to 0003, with data) gets 0004 and 0005 only. The
/// recorded files keep their history rows and checksums, the data stays as it was, and the
/// result passes the check `serve` runs.
#[tokio::test]
async fn migrate_adds_the_api_key_tables_to_a_phase_2_database() {
    if reexec_without_pg_environment(
        "migration::migrate_adds_the_api_key_tables_to_a_phase_2_database",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &migrator(embedded(3))).await, Ok(vec![1, 2, 3]));
    let store =
        storage::PostgresStore::new(storage::connect(&db.config(PASSWORD), 2).await.unwrap())
            .unwrap();
    let connection = crate::support::add_connection(&store, "Personal").await;
    store
        .replace_todoist_tasks(connection, &crate::support::task_variants())
        .await
        .unwrap();
    store
        .replace_todoist_projects(connection, &[crate::support::full_project("p1")])
        .await
        .unwrap();
    let connections = store.list_connections().await.unwrap();
    let tasks = store.list_todoist_tasks(connection).await.unwrap();
    let projects = store.list_todoist_projects(connection).await.unwrap();
    let recorded = history(&admin).await;
    assert!(!exists(&admin, "api_keys").await);

    assert_eq!(run(&db, migration::embedded()).await, Ok(vec![4, 5]));
    let after = history(&admin).await;
    assert_eq!(after[..3], recorded[..]);
    assert_eq!(versions(&admin).await, [1, 2, 3, 4, 5]);
    for (row, file) in after.iter().zip(migration::embedded().iter()) {
        assert_eq!(row.checksum, file.checksum.as_ref(), "{}", row.version);
        assert!(row.success);
    }
    assert_eq!(store.list_connections().await, Ok(connections));
    assert_eq!(store.list_todoist_tasks(connection).await, Ok(tasks));
    assert_eq!(store.list_todoist_projects(connection).await, Ok(projects));
    assert_eq!(scalar_i64(&admin, "SELECT count(*) FROM api_keys").await, 0);
    migration::check_history(&admin, migration::embedded())
        .await
        .unwrap();
    // The new tables work with the data that was there.
    let key = crate::support::issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(
            key.id(),
            connection,
            &crate::support::permissions(&[integration_engine::domain::Permission::Read]),
        )
        .await
        .unwrap();
    let subject = crate::support::authenticated(&store, &key).await;
    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Ok(connections_first(&store).await)
    );
}

async fn connections_first(
    store: &storage::PostgresStore,
) -> integration_engine::domain::Connection {
    store.list_connections().await.unwrap().remove(0)
}

/// Each case damages a fresh database's history, then checks that `migrate` rejects it before
/// applying anything and that the history and schema stay as they were.
#[tokio::test]
async fn incompatible_histories_are_rejected_before_any_file_runs() {
    if reexec_without_pg_environment(
        "migration::incompatible_histories_are_rejected_before_any_file_runs",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let cases: [(&str, usize, &'static str, HistoryError, &str); 5] = [
        (
            // A later version has a different checksum while version 2 is pending. SQLx's own
            // loop would apply version 2 before it reached version 3.
            "later_checksum_mismatch",
            1,
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES (3, 'tampered', TRUE, '\\x00', 0)",
            HistoryError::Gap(2),
            "resource_states",
        ),
        (
            "checksum_mismatch",
            2,
            "UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 2",
            HistoryError::ChecksumMismatch(2),
            "todoist_tasks",
        ),
        (
            "gap",
            3,
            "DELETE FROM _sqlx_migrations WHERE version = 2",
            HistoryError::Gap(2),
            "",
        ),
        (
            "unknown_version",
            3,
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES (99, 'future', TRUE, '\\x00', 0)",
            HistoryError::Unknown(99),
            "",
        ),
        (
            "failed_record",
            2,
            "UPDATE _sqlx_migrations SET success = FALSE WHERE version = 2",
            HistoryError::Failed(2),
            "todoist_tasks",
        ),
    ];
    for (name, applied, damage, expected, pending_table) in cases {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")),
        )
        .await;
        let config = database_config(&db, name);
        let pool = storage::connect(&config, 1).await.unwrap();
        migration::migrate(&config, &migrator(embedded(applied)))
            .await
            .unwrap();
        execute(&pool, damage).await;
        let before = history(&pool).await;

        let failure = migration::migrate(&config, migration::embedded())
            .await
            .unwrap_err();
        assert_eq!(
            failure,
            MigrationFailure {
                applied: vec![],
                error: MigrationError::History(expected.clone()),
                cleanup: None,
            },
            "{name}"
        );
        assert_eq!(history(&pool).await, before, "{name}");
        if !pending_table.is_empty() {
            assert!(!exists(&pool, pending_table).await, "{name}");
        }
        assert!(matches!(
            migration::check_history(&pool, migration::embedded()).await,
            Err(HistoryCheckError::Incompatible(error)) if error == expected
        ));
        assert_no_advisory_locks(&pool).await;
        pool.close().await;
    }
}

#[tokio::test]
async fn a_failing_file_is_rolled_back_and_stops_the_run() {
    if reexec_without_pg_environment("migration::a_failing_file_is_rolled_back_and_stops_the_run") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let failing = probes(
        "CREATE TABLE second_probe (id integer); \
         INSERT INTO second_probe VALUES (1); \
         SELECT 1 / 0",
    );
    assert_eq!(
        run(&db, &failing).await,
        Err(MigrationFailure {
            applied: vec![1],
            error: MigrationError::NotApplied {
                version: 2,
                cause: rejected("22012"),
            },
            cleanup: None,
        })
    );
    assert!(exists(&admin, "first_probe").await);
    assert!(!exists(&admin, "second_probe").await);
    assert!(!exists(&admin, "third_probe").await);
    assert_eq!(versions(&admin).await, [1]);
    assert_no_advisory_locks(&admin).await;

    // The lock is free and the history is a valid prefix, so a corrected set continues.
    let fixed = probes("CREATE TABLE second_probe (id integer)");
    assert_eq!(run(&db, &fixed).await, Ok(vec![2, 3]));
}

/// A deferred trigger that rejects the file's transaction fires at `SET CONSTRAINTS ALL
/// IMMEDIATE`, before IE reads its success record back and before COMMIT: the file is not
/// applied, and COMMIT is never sent for it.
#[tokio::test]
async fn a_deferred_rejection_fails_the_file_before_commit() {
    if reexec_without_pg_environment("migration::a_deferred_rejection_fails_the_file_before_commit")
    {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    // Sequences are not transactional, so this counts the trigger's runs across rollbacks.
    execute(&admin, "CREATE SEQUENCE commit_attempts").await;
    let set = probes(
        "CREATE TABLE commit_probe (id integer); \
         CREATE FUNCTION reject_commit() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('commit_attempts'); RAISE EXCEPTION 'rejected at commit'; END $$; \
         CREATE CONSTRAINT TRIGGER reject_commit AFTER INSERT ON commit_probe \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION reject_commit(); \
         INSERT INTO commit_probe VALUES (1)",
    );
    let commits = db.proxy.executed("COMMIT");
    assert_eq!(
        run(&db, &set).await,
        Err(MigrationFailure {
            applied: vec![1],
            error: MigrationError::NotApplied {
                version: 2,
                cause: rejected("P0001"),
            },
            cleanup: None,
        })
    );
    // Only the first file was committed; the trigger ran once.
    assert_eq!(db.proxy.executed("COMMIT") - commits, 1);
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM commit_attempts").await,
        1
    );
    assert!(exists(&admin, "first_probe").await);
    assert!(!exists(&admin, "commit_probe").await);
    assert!(!exists(&admin, "third_probe").await);
    assert_eq!(versions(&admin).await, [1]);
    assert_no_advisory_locks(&admin).await;
}

/// A deferred trigger that `SET CONSTRAINTS ALL IMMEDIATE` cannot reach (it is queued again for
/// COMMIT, see `at_commit`) rejects COMMIT before the commit record. PostgreSQL answers with an
/// `ERROR` and reports the transaction as aborted, so the file is reported as not applied.
#[tokio::test]
async fn an_explicit_commit_rejection_is_a_definite_failure() {
    if reexec_without_pg_environment(
        "migration::an_explicit_commit_rejection_is_a_definite_failure",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    execute(&admin, "CREATE SEQUENCE commit_attempts").await;
    execute(
        &admin,
        at_commit(
            "reject_commit",
            "_sqlx_migrations",
            "NEW.version = 2",
            "PERFORM nextval('commit_attempts'); RAISE EXCEPTION 'rejected at commit';",
        ),
    )
    .await;
    let (commits, statuses) = (db.proxy.executed("COMMIT"), db.proxy.executed(STATUS_QUERY));
    assert_eq!(
        run(&db, &probes(SECOND)).await,
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::CommitRejected {
                version: 2,
                sqlstate: sqlstate("P0001"),
            },
            cleanup: None,
        })
    );
    // COMMIT was sent once and PostgreSQL was asked once: no retry.
    assert_eq!(db.proxy.executed("COMMIT") - commits, 1);
    assert_eq!(db.proxy.executed(STATUS_QUERY) - statuses, 1);
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM commit_attempts").await,
        1
    );
    assert!(!exists(&admin, "second_probe").await);
    assert!(!exists(&admin, "third_probe").await);
    assert_eq!(versions(&admin).await, [1]);
    // The session stayed usable after the rejection and released the lock explicitly.
    assert_no_advisory_locks(&admin).await;
}

/// The test proxy drops the `COMMIT` response after PostgreSQL committed and closes the
/// connection. IE has no session left to ask, so it reports the outcome as unknown, not as
/// rolled back. A real response lost after the commit record, such as that of a backend
/// terminated while it waits for a synchronous standby, cannot happen in a run that IE allows:
/// see `synchronous_replication_is_refused_before_anything_runs`.
#[tokio::test]
async fn an_unconfirmed_commit_is_reported_as_unknown() {
    if reexec_without_pg_environment("migration::an_unconfirmed_commit_is_reported_as_unknown") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    db.proxy.inject_commit_fault(CommitFault::Close);
    let statuses = db.proxy.executed(STATUS_QUERY);

    assert_eq!(
        run(&db, &probes(SECOND)).await,
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: StepError::Unusable(SqlState(None)),
            },
            cleanup: Some(CleanupError::SessionUnusable),
        })
    );
    assert!(!db.proxy.commit_fault_pending());
    assert_eq!(db.proxy.executed(STATUS_QUERY), statuses);
    // The file was in fact committed. IE reported "unknown", not "rolled back", and did not
    // reach the execution-time update or the next file.
    assert!(exists(&admin, "second_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    wait_for_lock_release(&admin).await;
}

/// The backend is terminated while a deferred trigger runs inside COMMIT, before the commit
/// record: PostgreSQL aborts the transaction and ends the session with `FATAL`. Nobody is left
/// to ask, so IE reports the outcome as unknown although nothing was applied.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_lost_before_the_commit_record_is_reported_as_unknown() {
    if reexec_without_pg_environment(
        "migration::a_session_lost_before_the_commit_record_is_reported_as_unknown",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    execute(&admin, "CREATE SEQUENCE commit_attempts").await;
    execute(
        &admin,
        at_commit(
            "wait_at_commit",
            "_sqlx_migrations",
            "NEW.version = 2",
            "PERFORM nextval('commit_attempts'); PERFORM pg_advisory_xact_lock_shared(4242);",
        ),
    )
    .await;
    let gate = Gate::close(&db, GATE).await;
    let config = db.config(PASSWORD);
    let task = tokio::spawn(async move {
        migration::migrate_with_limits(&config, &probes(SECOND), &patient()).await
    });
    let pid = advisory_waiter(&admin, "COMMIT").await;
    terminate(&admin, pid).await;

    assert_eq!(
        task.await.unwrap(),
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: StepError::Unusable(sqlstate("57P01")),
            },
            cleanup: Some(CleanupError::SessionUnusable),
        })
    );
    gate.open().await;
    // Nothing of the file was applied, COMMIT was sent once, and the run stopped.
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM commit_attempts").await,
        1
    );
    assert!(!exists(&admin, "second_probe").await);
    assert_eq!(versions(&admin).await, [1]);
    assert!(!exists(&admin, "third_probe").await);
    wait_for_lock_release(&admin).await;
}

/// What a sent COMMIT did is decided by PostgreSQL's final status of the transaction, asked once
/// on the same session (cases from the test proxy, each in a new database):
///
/// - COMMIT is replaced with ROLLBACK: SQLx reports success, PostgreSQL reports the
///   transaction as aborted, and the file is not applied.
/// - COMMIT never reaches PostgreSQL: nothing is applied, but IE cannot know.
/// - The status query is lost or its answer is held after a successful COMMIT: the file is
///   applied, but IE cannot know.
/// - The status query's answer is held after an `ERROR` for a committed file: the outcome is
///   unknown, reported with COMMIT's error.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn commit_outcomes_follow_the_final_status() {
    if reexec_without_pg_environment("migration::commit_outcomes_follow_the_final_status") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let unknown = |cause| MigrationError::CommitOutcomeUnknown { version: 2, cause };
    let lost = StepError::Unusable(SqlState(None));
    let cases = [
        (
            "rollback_tag",
            None,
            Some(("COMMIT", StatementFault::Rollback)),
            MigrationError::CommitRejected {
                version: 2,
                sqlstate: SqlState(None),
            },
            None,
            false,
            1,
        ),
        (
            "commit_request_lost",
            None,
            Some(("COMMIT", StatementFault::Close)),
            unknown(lost.clone()),
            Some(CleanupError::SessionUnusable),
            false,
            0,
        ),
        (
            "status_query_lost",
            None,
            Some((STATUS_QUERY, StatementFault::Close)),
            unknown(lost),
            Some(CleanupError::SessionUnusable),
            true,
            1,
        ),
        (
            "status_query_stalled",
            None,
            Some((STATUS_QUERY, StatementFault::StallResponses)),
            unknown(StepError::TimedOut(Duration::from_secs(2))),
            Some(CleanupError::SessionUnusable),
            true,
            1,
        ),
        (
            "error_then_status_stalled",
            Some(CommitFault::Error),
            Some((STATUS_QUERY, StatementFault::StallResponses)),
            unknown(rejected("XX000")),
            Some(CleanupError::SessionUnusable),
            true,
            1,
        ),
    ];
    for (name, commit_fault, statement_fault, error, cleanup, applied, status_queries) in cases {
        let pool = first_applied_in(&db, &admin, name).await;
        if let Some(fault) = commit_fault {
            db.proxy.inject_commit_fault(fault);
        }
        if let Some((prefix, fault)) = statement_fault {
            db.proxy.inject_statement_fault(prefix, fault);
        }
        let (commits, statuses) = (db.proxy.executed("COMMIT"), db.proxy.executed(STATUS_QUERY));
        let explicit = cleanup.is_none();
        let started = Instant::now();
        assert_eq!(
            migration::migrate_with_limits(&database_config(&db, name), &probes(SECOND), &short())
                .await,
            Err(MigrationFailure {
                applied: vec![],
                error,
                cleanup,
            }),
            "{name}"
        );
        let elapsed = started.elapsed();
        assert!(!db.proxy.commit_fault_pending(), "{name}");
        assert!(!db.proxy.statement_fault_pending(), "{name}");
        db.proxy.resume_responses();
        // One COMMIT and at most one status query: nothing was retried.
        assert_eq!(db.proxy.executed("COMMIT") - commits, 1, "{name}");
        assert_eq!(
            db.proxy.executed(STATUS_QUERY) - statuses,
            status_queries,
            "{name}"
        );
        assert_eq!(exists(&pool, "second_probe").await, applied, "{name}");
        let rows = history(&pool).await;
        if applied {
            assert_eq!(versions(&pool).await, [1, 2], "{name}");
            assert_eq!(rows[1].execution_time, -1, "{name}");
        } else {
            assert_eq!(versions(&pool).await, [1], "{name}");
        }
        assert!(!exists(&pool, "third_probe").await, "{name}");
        if explicit {
            assert_no_advisory_locks(&pool).await;
        } else {
            wait_for_lock_release(&pool).await;
        }
        eprintln!("{name}: reported in {elapsed:?}");
        pool.close().await;
    }
}

/// `ie migrate` refuses a cluster with synchronous standbys configured: before it takes the
/// migration lock, creates the history table or runs any file, and without changing any
/// setting. An empty setting allows the run.
#[tokio::test]
async fn synchronous_replication_is_refused_before_anything_runs() {
    if reexec_without_pg_environment(
        "migration::synchronous_replication_is_refused_before_anything_runs",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let refused = Err(MigrationFailure {
        applied: vec![],
        error: MigrationError::SynchronousReplication,
        cleanup: None,
    });
    let settings = |pool: PgPool| async move {
        let row: (String, String, i64) = sqlx::query_as(
            "SELECT current_setting('synchronous_standby_names'), \
             current_setting('synchronous_commit'), \
             (SELECT count(*) FROM pg_db_role_setting)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        pool.close().await;
        row
    };

    // A database without a history.
    set_synchronous_standby_names(&admin, "ie_test_absent_standby").await;
    let locks = db.proxy.executed("SELECT pg_advisory_lock");
    assert_eq!(run(&db, &probes(SECOND)).await, refused);
    assert!(!exists(&admin, "_sqlx_migrations").await);
    assert!(!exists(&admin, "first_probe").await);
    assert_eq!(db.proxy.executed("SELECT pg_advisory_lock"), locks);
    assert_no_advisory_locks(&admin).await;
    // The check changed no setting: a new Repository pool session sees the cluster's values.
    let store_pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    assert_eq!(
        settings(store_pool).await,
        ("ie_test_absent_standby".into(), "on".into(), 0)
    );

    // A database with a history; every form of the setting that names a standby is refused.
    set_synchronous_standby_names(&admin, "").await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let before = history(&admin).await;
    for names in ["FIRST 1 (ie_test_absent_standby)", "ANY 1 (a, b)", "*"] {
        set_synchronous_standby_names(&admin, names).await;
        let locks = db.proxy.executed("SELECT pg_advisory_lock");
        assert_eq!(run(&db, &probes(SECOND)).await, refused, "{names}");
        assert_eq!(history(&admin).await, before, "{names}");
        assert!(!exists(&admin, "second_probe").await, "{names}");
        assert_eq!(db.proxy.executed("SELECT pg_advisory_lock"), locks);
        assert_no_advisory_locks(&admin).await;
    }

    set_synchronous_standby_names(&admin, "").await;
    let store_pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    assert_eq!(settings(store_pool).await, (String::new(), "on".into(), 0));
    assert_eq!(run(&db, &probes(SECOND)).await, Ok(vec![2, 3]));
}

/// The replication setting cannot be read: the session is lost, or its answer does not arrive
/// in time. The run stops before the migration lock, and nothing is applied.
#[tokio::test]
async fn a_failed_replication_check_applies_nothing() {
    if reexec_without_pg_environment("migration::a_failed_replication_check_applies_nothing") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    for (fault, cause) in [
        (StatementFault::Close, StepError::Unusable(SqlState(None))),
        (
            StatementFault::StallResponses,
            StepError::TimedOut(Duration::from_secs(2)),
        ),
    ] {
        db.proxy
            .inject_statement_fault("SHOW synchronous_standby_names", fault);
        let locks = db.proxy.executed("SELECT pg_advisory_lock");
        assert_eq!(
            run_with(&db, &probes(SECOND), short()).await,
            Err(MigrationFailure {
                applied: vec![],
                error: MigrationError::ReplicationCheck(cause.clone()),
                // The lock was never requested, so the dropped session holds nothing.
                cleanup: None,
            }),
            "{fault:?}"
        );
        assert!(!db.proxy.statement_fault_pending());
        db.proxy.resume_responses();
        assert_eq!(db.proxy.executed("SELECT pg_advisory_lock"), locks);
        assert!(!exists(&admin, "_sqlx_migrations").await, "{fault:?}");
        assert!(!exists(&admin, "first_probe").await, "{fault:?}");
        assert_no_advisory_locks(&admin).await;
    }
    assert_eq!(run(&db, &probes(SECOND)).await, Ok(vec![1, 2, 3]));
}

/// The test proxy replaces the `COMMIT` response with an `ERROR` after PostgreSQL committed,
/// as PostgreSQL itself does for an error raised after the commit record. IE asks PostgreSQL
/// on the same session and reports the file as applied, not as rejected.
#[tokio::test]
async fn an_error_for_a_committed_file_reports_it_as_applied() {
    if reexec_without_pg_environment(
        "migration::an_error_for_a_committed_file_reports_it_as_applied",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let set = probes("CREATE TABLE second_probe (id integer)");
    db.proxy.inject_commit_fault(CommitFault::Error);

    assert_eq!(
        run(&db, &set).await,
        Err(MigrationFailure {
            applied: vec![2],
            error: MigrationError::CommitAppliedWithError {
                version: 2,
                sqlstate: sqlstate("XX000"),
            },
            cleanup: None,
        })
    );
    assert!(!db.proxy.commit_fault_pending());
    assert!(exists(&admin, "second_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert!(rows.iter().all(|row| row.success));
    // The run stopped before the execution-time update and the next file.
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    // The session answered the status query, so it was usable and released the lock.
    assert_no_advisory_locks(&admin).await;
    assert_eq!(run(&db, &set).await, Ok(vec![3]));
}

/// The `COMMIT` response is an `ERROR`, and the connection closes before the status query can
/// be answered. PostgreSQL had committed, but IE cannot know, so the outcome is unknown.
#[tokio::test]
async fn a_failed_status_query_leaves_the_outcome_unknown() {
    if reexec_without_pg_environment("migration::a_failed_status_query_leaves_the_outcome_unknown")
    {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let set = probes("CREATE TABLE second_probe (id integer)");
    db.proxy.inject_commit_fault(CommitFault::ErrorThenClose);

    assert_eq!(
        run(&db, &set).await,
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: rejected("XX000"),
            },
            cleanup: Some(CleanupError::SessionUnusable),
        })
    );
    assert!(!db.proxy.commit_fault_pending());
    assert!(exists(&admin, "second_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    wait_for_lock_release(&admin).await;
}

/// The execution-time update after COMMIT fails with an `ERROR`. The file stays applied.
#[tokio::test]
async fn a_failure_after_commit_reports_the_file_as_applied() {
    if reexec_without_pg_environment(
        "migration::a_failure_after_commit_reports_the_file_as_applied",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let post_commit = probes(
        "CREATE TABLE after_commit_probe (id integer); \
         CREATE FUNCTION refuse_history_update() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.version = 2 THEN RAISE EXCEPTION 'history update refused'; END IF; \
         RETURN NEW; END $$; \
         CREATE TRIGGER refuse_history_update BEFORE UPDATE ON _sqlx_migrations \
         FOR EACH ROW EXECUTE FUNCTION refuse_history_update()",
    );
    assert_eq!(
        run(&db, &post_commit).await,
        Err(MigrationFailure {
            applied: vec![1, 2],
            error: MigrationError::ExecutionTime {
                version: 2,
                cause: rejected("P0001"),
            },
            cleanup: None,
        })
    );
    assert!(exists(&admin, "after_commit_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert!(rows.iter().all(|row| row.success));
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    assert_no_advisory_locks(&admin).await;
}

/// A trigger on the history table suppresses or changes the success record before IE reads it
/// back. The file must not be committed: its schema change and the record are rolled back
/// together, and COMMIT is never sent.
#[tokio::test]
async fn a_success_record_that_does_not_read_back_is_not_committed() {
    if reexec_without_pg_environment(
        "migration::a_success_record_that_does_not_read_back_is_not_committed",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let set = probes(SECOND);
    let before = "TRIGGER {} BEFORE INSERT ON _sqlx_migrations";
    let mark_failed = "UPDATE _sqlx_migrations SET success = FALSE WHERE version = NEW.version; \
                       RETURN NULL;";
    for (name, body, trigger) in [
        // The INSERT reports 0 rows.
        ("suppress_record", "RETURN NULL;", before),
        // The INSERT reports 1 row, but not the row IE wrote.
        (
            "alter_checksum",
            "NEW.checksum := '\\x00'::bytea; RETURN NEW;",
            before,
        ),
        ("alter_version", "NEW.version := 20; RETURN NEW;", before),
        // The row is changed after the INSERT, within the INSERT statement.
        (
            "mark_failed_after_insert",
            mark_failed,
            "TRIGGER {} AFTER INSERT ON _sqlx_migrations",
        ),
        // A deferred trigger changes the row; `SET CONSTRAINTS ALL IMMEDIATE` runs it before
        // the read-back.
        (
            "mark_failed_deferred",
            mark_failed,
            "CONSTRAINT TRIGGER {} AFTER INSERT ON _sqlx_migrations \
             DEFERRABLE INITIALLY DEFERRED",
        ),
    ] {
        let trigger = trigger.replace("{}", name);
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "CREATE FUNCTION {name}() RETURNS trigger LANGUAGE plpgsql AS $$ \
                 BEGIN {body} END $$; \
                 CREATE {trigger} FOR EACH ROW WHEN (NEW.version = 2) \
                 EXECUTE FUNCTION {name}()"
            )),
        )
        .await;
        let commits = db.proxy.executed("COMMIT");
        assert_eq!(
            run(&db, &set).await,
            Err(MigrationFailure {
                applied: vec![],
                error: MigrationError::NotRecorded { version: 2 },
                cleanup: None,
            }),
            "{name}"
        );
        assert_eq!(db.proxy.executed("COMMIT"), commits, "{name}");
        assert!(exists(&admin, "first_probe").await, "{name}");
        assert!(!exists(&admin, "second_probe").await, "{name}");
        assert!(!exists(&admin, "third_probe").await, "{name}");
        assert_eq!(versions(&admin).await, [1], "{name}");
        assert_no_advisory_locks(&admin).await;
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!("DROP TRIGGER {name} ON _sqlx_migrations")),
        )
        .await;
    }
    assert_eq!(run(&db, &set).await, Ok(vec![2, 3]));
}

/// A trigger suppresses the execution-time update after COMMIT. The file is applied, and the
/// run stops with that fact.
#[tokio::test]
async fn a_suppressed_execution_time_update_reports_the_file_as_applied() {
    if reexec_without_pg_environment(
        "migration::a_suppressed_execution_time_update_reports_the_file_as_applied",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    execute(
        &admin,
        "CREATE FUNCTION suppress_update() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN RETURN NULL; END $$; \
         CREATE TRIGGER suppress_update BEFORE UPDATE ON _sqlx_migrations \
         FOR EACH ROW WHEN (NEW.version = 2) EXECUTE FUNCTION suppress_update()",
    )
    .await;
    let set = probes("CREATE TABLE second_probe (id integer)");
    assert_eq!(
        run(&db, &set).await,
        Err(MigrationFailure {
            applied: vec![2],
            error: MigrationError::ExecutionTimeNotRecorded { version: 2 },
            cleanup: None,
        })
    );
    assert!(exists(&admin, "second_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert!(rows.iter().all(|row| row.success));
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    assert_no_advisory_locks(&admin).await;
}

/// A deferred trigger that runs inside COMMIT (see `at_commit`), after IE read its success
/// record back, changes the history. The file is committed and stays reported as applied; the
/// history check after it finds the change and stops the run before the next file. Nothing is
/// repaired or reported as rolled back. Each case runs in a new database.
#[tokio::test]
async fn a_history_changed_at_commit_stops_the_run() {
    if reexec_without_pg_environment("migration::a_history_changed_at_commit_stops_the_run") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let changed = |error| MigrationError::VerifyHistory(error);
    for (name, action, error) in [
        (
            "mark_failed",
            "UPDATE _sqlx_migrations SET success = FALSE WHERE version = 2;",
            changed(HistoryError::Failed(2)),
        ),
        (
            "change_earlier",
            "UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 1;",
            changed(HistoryError::ChecksumMismatch(1)),
        ),
        // A valid record of the next file, which this run has not applied.
        (
            "record_next",
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, \
             execution_time) VALUES (3, 'test', TRUE, \
             sha384(convert_to('CREATE TABLE third_probe (id integer)', 'UTF8')), 0);",
            changed(HistoryError::Unexpected(3)),
        ),
        // Without its row, the execution-time update finds nothing to update first.
        (
            "drop_record",
            "DELETE FROM _sqlx_migrations WHERE version = 2;",
            MigrationError::ExecutionTimeNotRecorded { version: 2 },
        ),
    ] {
        let pool = first_applied_in(&db, &admin, name).await;
        execute(
            &pool,
            at_commit(name, "_sqlx_migrations", "NEW.version = 2", action),
        )
        .await;
        let (commits, statuses) = (db.proxy.executed("COMMIT"), db.proxy.executed(STATUS_QUERY));
        assert_eq!(
            migration::migrate(&database_config(&db, name), &probes(SECOND)).await,
            Err(MigrationFailure {
                applied: vec![2],
                error,
                cleanup: None,
            }),
            "{name}"
        );
        assert_eq!(db.proxy.executed("COMMIT") - commits, 1, "{name}");
        assert_eq!(db.proxy.executed(STATUS_QUERY) - statuses, 1, "{name}");
        // The earlier file and the committed file stay; the next file never ran.
        assert!(exists(&pool, "first_probe").await, "{name}");
        assert!(exists(&pool, "second_probe").await, "{name}");
        assert!(!exists(&pool, "third_probe").await, "{name}");
        // The session stayed usable and released the lock explicitly.
        assert_no_advisory_locks(&pool).await;
        // A new run refuses an invalid history before running any file. A valid record of the
        // next file cannot be told from an applied file: only the check in the run that did
        // not apply it finds it.
        // Without the record, a new run applies the second file again, which fails here; this is
        // why a failed run is not simply retried.
        let rerun = migration::migrate(&database_config(&db, name), &probes(SECOND)).await;
        match name {
            "record_next" => assert_eq!(rerun, Ok(vec![]), "{name}"),
            "drop_record" => assert_eq!(
                rerun,
                Err(MigrationFailure {
                    applied: vec![],
                    error: MigrationError::NotApplied {
                        version: 2,
                        cause: rejected("42P07"),
                    },
                    cleanup: None,
                }),
                "{name}"
            ),
            _ => assert!(
                matches!(
                    rerun,
                    Err(MigrationFailure {
                        ref applied,
                        error: MigrationError::History(_),
                        cleanup: None,
                    }) if applied.is_empty()
                ),
                "{name}: {rerun:?}"
            ),
        }
        assert!(!exists(&pool, "third_probe").await, "{name}");
        pool.close().await;
    }
}

/// SQLx's migration lock is the advisory lock that IE checks after unlocking: its key, as
/// `pg_locks` shows it, is the one IE derives in SQL. PostgreSQL's `crc32` is the CRC that SQLx
/// uses (CRC-32/ISO-HDLC, check value `0xCBF43926`).
#[tokio::test]
async fn the_migration_lock_key_matches_sqlx() {
    if reexec_without_pg_environment("migration::the_migration_lock_key_matches_sqlx") {
        return;
    }
    let db = Cluster::start_new();
    let options: PgConnectOptions = database_url(&db, "ie_test", PASSWORD, "postgres")
        .parse()
        .unwrap();
    let mut conn = PgConnection::connect_with(&options).await.unwrap();
    let check: i64 = sqlx::query_scalar("SELECT crc32('123456789'::bytea)")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(check, 0xCBF4_3926);

    conn.lock().await.unwrap();
    let (key, classid, objid, objsubid, mode, granted, own_database): (
        i64,
        i64,
        i64,
        i16,
        String,
        bool,
        bool,
    ) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MIGRATION_LOCK_KEY}, classid::bigint, objid::bigint, objsubid, mode, granted, \
         database = (SELECT oid FROM pg_database WHERE datname = current_database()) \
         FROM pg_locks WHERE locktype = 'advisory' AND pid = pg_backend_pid()"
    )))
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert!(key > 0);
    assert_eq!((classid << 32) | objid, key);
    assert_eq!(
        (objsubid, mode.as_str(), granted, own_database),
        (1, "ExclusiveLock", true, true)
    );

    conn.unlock().await.unwrap();
    let held: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = pg_backend_pid()",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert_eq!(held, 0);
    conn.close().await.unwrap();
}

/// After unlocking, IE checks only SQLx's migration lock of its own session. Another advisory
/// lock of the session, locks of other sessions and the same key in another database are not
/// the migration lock, and IE releases none of them. The migration lock still held, and a check
/// that fails, are reported apart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_migration_lock_decides_the_release() {
    if reexec_without_pg_environment("migration::only_the_migration_lock_decides_the_release") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let held = |pool: PgPool, pid_filter: &'static str| async move {
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND granted AND {pid_filter}"
        )))
        .fetch_one(&pool)
        .await
        .unwrap();
        count
    };

    // Another session holds the gate key in this database, and another database's session
    // holds the numeric key of this database's migration lock.
    let key: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT {MIGRATION_LOCK_KEY}")))
        .fetch_one(&admin)
        .await
        .unwrap();
    execute(&admin, "CREATE DATABASE other").await;
    let other_options: PgConnectOptions = database_url(&db, "ie_test", PASSWORD, "other")
        .parse()
        .unwrap();
    let mut other = PgConnection::connect_with(&other_options).await.unwrap();
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(key)
        .execute(&mut other)
        .await
        .unwrap();
    let gate = Gate::close(&db, GATE).await;

    // A file takes another session-level advisory lock and keeps it.
    let other_lock = probes("SELECT pg_advisory_lock(777); CREATE TABLE second_probe (id integer)");
    assert_eq!(run(&db, &other_lock).await, Ok(vec![1, 2, 3]));
    // The run's session ended and PostgreSQL released its lock on key 777.
    poll("the run's session to end", || async {
        (held(admin.clone(), "objid = 777").await == 0).then_some(())
    })
    .await;
    // The other sessions' locks are untouched, and the migration lock is free.
    assert_eq!(held(admin.clone(), "objid = 4242").await, 1);
    assert_eq!(
        held(
            admin.clone(),
            "database = (SELECT oid FROM pg_database WHERE datname = 'other')"
        )
        .await,
        1
    );
    assert!(migration_lock_free(&admin).await);
    gate.open().await;
    other.close().await.unwrap();

    // A file takes the migration lock a second time: one unlock leaves it held.
    let mut set = migrations_of(&other_lock);
    set.push(custom(
        4,
        "SELECT pg_advisory_lock(0x3d32ad9e * crc32(convert_to(current_database(), 'UTF8')))",
    ));
    assert_eq!(
        run(&db, &migrator(set.clone())).await,
        Err(MigrationFailure {
            applied: vec![4],
            error: MigrationError::Cleanup(CleanupError::StillHeld),
            cleanup: None,
        })
    );
    wait_for_lock_release(&admin).await;
    assert!(migration_lock_free(&admin).await);

    // The check itself fails: the release is unconfirmed, not "still held".
    set.push(custom(5, "CREATE TABLE fifth_probe (id integer)"));
    db.proxy
        .inject_statement_fault("WITH migration_lock", StatementFault::Close);
    assert_eq!(
        run(&db, &migrator(set)).await,
        Err(MigrationFailure {
            applied: vec![5],
            error: MigrationError::Cleanup(CleanupError::Unconfirmed(StepError::Unusable(
                SqlState(None)
            ))),
            cleanup: None,
        })
    );
    assert!(!db.proxy.statement_fault_pending());
    wait_for_lock_release(&admin).await;
    assert!(migration_lock_free(&admin).await);
}

/// The migrations of `set`, as a list to extend.
fn migrations_of(set: &Migrator) -> Vec<Migration> {
    set.iter().cloned().collect()
}

/// The approved limits reach the migration session as session settings, and only it: a
/// Repository pool connection and the database and role settings keep PostgreSQL's defaults.
#[tokio::test]
async fn the_limits_apply_to_the_migration_session_only() {
    if reexec_without_pg_environment("migration::the_limits_apply_to_the_migration_session_only") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    const SETTINGS: &str = "SELECT name::text, setting FROM pg_settings WHERE name IN \
         ('lock_timeout', 'statement_timeout', 'transaction_timeout', \
         'idle_in_transaction_session_timeout', 'idle_session_timeout') ORDER BY name";
    let probe = migrator(vec![custom(
        1,
        "CREATE TABLE settings_probe AS SELECT name::text, setting FROM pg_settings WHERE name IN \
         ('lock_timeout', 'statement_timeout', 'transaction_timeout', \
         'idle_in_transaction_session_timeout', 'idle_session_timeout')",
    )]);
    assert_eq!(run(&db, &probe).await, Ok(vec![1]));
    let seen: Vec<(String, String)> =
        sqlx::query_as("SELECT name, setting FROM settings_probe ORDER BY name")
            .fetch_all(&admin)
            .await
            .unwrap();
    let expected = |values: [&str; 5]| -> Vec<(String, String)> {
        [
            "idle_in_transaction_session_timeout",
            "idle_session_timeout",
            "lock_timeout",
            "statement_timeout",
            "transaction_timeout",
        ]
        .into_iter()
        .zip(values)
        .map(|(name, value)| (name.into(), value.into()))
        .collect()
    };
    // pg_settings reports these in milliseconds.
    assert_eq!(
        seen,
        expected(["30000", "30000", "10000", "60000", "120000"])
    );

    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let repository: Vec<(String, String)> =
        sqlx::query_as(SETTINGS).fetch_all(&pool).await.unwrap();
    assert_eq!(repository, expected(["0"; 5]));
    assert_eq!(
        scalar_i64(&admin, "SELECT count(*) FROM pg_db_role_setting").await,
        0
    );
}

/// Another run holds SQLx's migration lock. The waiting run gives up after `lock_timeout`
/// with PostgreSQL's `ERROR`, before IE's own deadline, and changes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn waiting_for_the_migration_lock_ends_at_lock_timeout() {
    if reexec_without_pg_environment(
        "migration::waiting_for_the_migration_lock_ends_at_lock_timeout",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let gated = migrator(vec![custom(
        1,
        "SELECT pg_advisory_xact_lock_shared(4242); CREATE TABLE first_probe (id integer)",
    )]);
    let gate = Gate::close(&db, GATE).await;
    let config = db.config(PASSWORD);
    let holder =
        tokio::spawn(
            async move { migration::migrate_with_limits(&config, &gated, &patient()).await },
        );
    let holder_pid = advisory_waiter(&admin, "%pg_advisory_xact_lock_shared%").await;

    let config = db.config(PASSWORD);
    let started = Instant::now();
    let waiter =
        tokio::spawn(async move { migration::migrate(&config, migration::embedded()).await });
    let (_, query) = blocked_by(&admin, holder_pid).await;
    assert_eq!(query, "SELECT pg_advisory_lock($1)");
    assert_eq!(
        waiter.await.unwrap(),
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::Lock(rejected("55P03")),
            cleanup: None,
        })
    );
    let waited = started.elapsed();
    assert!(
        waited >= MigrationLimits::DEFAULT.lock_timeout,
        "{waited:?}"
    );
    assert!(!exists(&admin, "connections").await);

    gate.open().await;
    assert_eq!(holder.await.unwrap(), Ok(vec![1]));
    assert_no_advisory_locks(&admin).await;
}

/// A file waits for a table lock that another session holds. `lock_timeout` ends the wait;
/// the file is not applied and the next file does not start.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ddl_lock_wait_ends_at_lock_timeout() {
    if reexec_without_pg_environment("migration::a_ddl_lock_wait_ends_at_lock_timeout") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let (holder, holder_pid) = hold_first_probe(&admin).await;
    let config = db.config(PASSWORD);
    let started = Instant::now();
    let task = tokio::spawn(async move { migration::migrate(&config, &probes(ALTER_FIRST)).await });
    let (_, query) = blocked_by(&admin, holder_pid).await;
    assert_eq!(query, ALTER_FIRST);

    assert_eq!(
        task.await.unwrap(),
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::NotApplied {
                version: 2,
                cause: rejected("55P03"),
            },
            cleanup: None,
        })
    );
    let waited = started.elapsed();
    assert!(
        waited >= MigrationLimits::DEFAULT.lock_timeout,
        "{waited:?}"
    );
    holder.rollback().await.unwrap();
    assert!(!has_column(&admin, "first_probe", "extra").await);
    assert_eq!(versions(&admin).await, [1]);
    assert!(!exists(&admin, "third_probe").await);
    assert_no_advisory_locks(&admin).await;
}

/// A statement of a file runs longer than `statement_timeout`. PostgreSQL cancels it; the file
/// is not applied and the next file does not start. The limit is shortened for the test.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_statement_ends_at_statement_timeout() {
    if reexec_without_pg_environment("migration::a_long_statement_ends_at_statement_timeout") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let limits = MigrationLimits {
        statement_timeout: Duration::from_secs(3),
        ..MigrationLimits::DEFAULT
    };
    let config = db.config(PASSWORD);
    let started = Instant::now();
    let task = tokio::spawn(async move {
        let set = probes("CREATE TABLE second_probe (id integer); SELECT pg_sleep(30)");
        migration::migrate_with_limits(&config, &set, &limits).await
    });
    poll("the file to run pg_sleep", || async {
        sqlx::query_scalar::<_, i32>(
            "SELECT pid FROM pg_stat_activity WHERE wait_event = 'PgSleep'",
        )
        .fetch_optional(&admin)
        .await
        .unwrap()
    })
    .await;

    assert_eq!(
        task.await.unwrap(),
        Err(MigrationFailure {
            applied: vec![1],
            error: MigrationError::NotApplied {
                version: 2,
                cause: rejected("57014"),
            },
            cleanup: None,
        })
    );
    let waited = started.elapsed();
    assert!(waited >= limits.statement_timeout, "{waited:?}");
    assert!(waited < Duration::from_secs(30), "{waited:?}");
    assert!(!exists(&admin, "second_probe").await);
    assert_eq!(versions(&admin).await, [1]);
    assert!(!exists(&admin, "third_probe").await);
    assert_no_advisory_locks(&admin).await;
}

/// The `COMMIT` response never arrives (the test proxy holds it). IE stops waiting at its own
/// deadline, reports the outcome as unknown and closes the connection without unlocking.
/// PostgreSQL had committed. It ends the session when it finds the client gone, and a new run
/// takes the lock again. The limits are shortened for the test.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_commit_response_is_reported_as_unknown() {
    if reexec_without_pg_environment("migration::a_stalled_commit_response_is_reported_as_unknown")
    {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let limits = MigrationLimits {
        statement_timeout: Duration::from_secs(2),
        transaction_timeout: Duration::from_secs(4),
        margin: Duration::from_secs(1),
        ..MigrationLimits::DEFAULT
    };
    let set = probes("CREATE TABLE second_probe (id integer)");
    db.proxy.inject_commit_fault(CommitFault::Stall);

    // COMMIT is sent within the transaction's first two seconds, so the transaction deadline
    // (transaction_timeout + margin from BEGIN) is later than the statement deadline.
    assert_eq!(
        run_with(&db, &set, limits).await,
        Err(MigrationFailure {
            applied: vec![],
            error: MigrationError::CommitOutcomeUnknown {
                version: 2,
                cause: StepError::TimedOut(Duration::from_secs(5)),
            },
            cleanup: Some(CleanupError::SessionUnusable),
        })
    );
    assert!(db.proxy.response_blocked());
    db.proxy.resume_responses();

    assert!(exists(&admin, "second_probe").await);
    let rows = history(&admin).await;
    assert_eq!(rows.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(rows[1].execution_time, -1);
    assert!(!exists(&admin, "third_probe").await);
    wait_for_lock_release(&admin).await;
    assert_eq!(run(&db, &set).await, Ok(vec![3]));
}

/// PostgreSQL cancels or terminates a file's statement while it waits for a lock. A cancel is
/// an `ERROR`: the session continues and releases the lock explicitly. A termination ends the
/// session: IE closes the connection and PostgreSQL has already released the lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_or_terminated_step_stops_the_run() {
    if reexec_without_pg_environment("migration::a_cancelled_or_terminated_step_stops_the_run") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    for (signal, cause, cleanup) in [
        ("pg_cancel_backend", rejected("57014"), None),
        (
            "pg_terminate_backend",
            StepError::Unusable(sqlstate("57P01")),
            Some(CleanupError::SessionUnusable),
        ),
    ] {
        let (holder, holder_pid) = hold_first_probe(&admin).await;
        let config = db.config(PASSWORD);
        let task = tokio::spawn(async move {
            migration::migrate_with_limits(&config, &probes(ALTER_FIRST), &patient()).await
        });
        let (pid, _) = blocked_by(&admin, holder_pid).await;
        let signalled: bool =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT {signal}($1)")))
                .bind(pid)
                .fetch_one(&admin)
                .await
                .unwrap();
        assert!(signalled, "{signal}");

        let explicit = cleanup.is_none();
        assert_eq!(
            task.await.unwrap(),
            Err(MigrationFailure {
                applied: vec![],
                error: MigrationError::NotApplied { version: 2, cause },
                cleanup,
            }),
            "{signal}"
        );
        holder.rollback().await.unwrap();
        if explicit {
            assert_no_advisory_locks(&admin).await;
        } else {
            wait_for_lock_release(&admin).await;
        }
        assert!(
            !has_column(&admin, "first_probe", "extra").await,
            "{signal}"
        );
        assert_eq!(versions(&admin).await, [1], "{signal}");
        assert!(!exists(&admin, "third_probe").await, "{signal}");
    }
    assert_eq!(run(&db, &probes(ALTER_FIRST)).await, Ok(vec![2, 3]));
}

/// IE abandons a run (its task is cancelled) while the backend waits for a table lock.
/// Dropping the connection does not stop the backend: it keeps the migration lock until
/// `lock_timeout` ends the wait and PostgreSQL finds the client gone. A new run then takes the
/// lock again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_abandoned_run_holds_the_lock_until_postgres_ends_the_session() {
    if reexec_without_pg_environment(
        "migration::an_abandoned_run_holds_the_lock_until_postgres_ends_the_session",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    assert_eq!(run(&db, &first_only()).await, Ok(vec![1]));
    let (holder, holder_pid) = hold_first_probe(&admin).await;
    let config = db.config(PASSWORD);
    let task = tokio::spawn(async move { migration::migrate(&config, &probes(ALTER_FIRST)).await });
    let (pid, _) = blocked_by(&admin, holder_pid).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());

    // The backend still waits for the table and still holds the migration lock.
    assert!(is_waiting(&admin, pid).await);
    let held: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND granted AND pid = $1",
    )
    .bind(pid)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(held, 1);

    poll("the abandoned session to end", || async {
        let alive: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = $1)")
                .bind(pid)
                .fetch_one(&admin)
                .await
                .unwrap();
        (!alive).then_some(())
    })
    .await;
    assert_no_advisory_locks(&admin).await;
    holder.rollback().await.unwrap();
    assert!(!has_column(&admin, "first_probe", "extra").await);
    assert_eq!(versions(&admin).await, [1]);
    assert_eq!(run(&db, &probes(ALTER_FIRST)).await, Ok(vec![2, 3]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_runs_are_serialized_by_the_migration_lock() {
    if reexec_without_pg_environment(
        "migration::concurrent_runs_are_serialized_by_the_migration_lock",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let gated = || {
        migrator(vec![
            custom(1, "CREATE TABLE first_probe (id integer)"),
            custom(
                2,
                "SELECT pg_advisory_xact_lock_shared(4242); CREATE TABLE second_probe (id integer)",
            ),
        ])
    };
    let gate = Gate::close(&db, GATE).await;
    let config = db.config(PASSWORD);
    // The gate holds the first run for as long as the test needs.
    let first =
        tokio::spawn(
            async move { migration::migrate_with_limits(&config, &gated(), &patient()).await },
        );
    let first_pid = advisory_waiter(&admin, "%pg_advisory_xact_lock_shared%").await;

    let config = db.config(PASSWORD);
    let second = tokio::spawn(async move { migration::migrate(&config, &gated()).await });
    // The second run waits for SQLx's migration lock, held by the first run's session.
    let (_, query) = blocked_by(&admin, first_pid).await;
    assert_eq!(query, "SELECT pg_advisory_lock($1)");
    assert!(!second.is_finished());

    gate.open().await;
    assert_eq!(first.await.unwrap(), Ok(vec![1, 2]));
    assert_eq!(second.await.unwrap(), Ok(vec![]));
    assert_eq!(versions(&admin).await, [1, 2]);
    assert_no_advisory_locks(&admin).await;
}

#[test]
fn migrate_cli_reports_versions_and_exit_codes() {
    let db = Cluster::start_new();
    let dir = tempdir().unwrap();
    let migrate = || {
        ie_command(dir.path())
            .arg("migrate")
            .env("IE_DATABASE_URL", db.url(PASSWORD))
            .output()
            .unwrap()
    };
    let output = migrate();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "Applied migration 1.",
            "Applied migration 2.",
            "Applied migration 3.",
            "Applied migration 4.",
            "Applied migration 5.",
            "Database migrations are up to date."
        ]
    );
    let output = migrate();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim_end(),
        "Database migrations are up to date."
    );

    let output = ie_command(dir.path())
        .arg("migrate")
        .env("IE_DATABASE_URL", db.url(WRONG_PASSWORD))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("PostgreSQL authentication failed"),
        "{stderr}"
    );
    assert!(!stderr.contains(WRONG_PASSWORD) && !stderr.contains("postgres://"));
}

/// `serve` and `doctor` refuse a database whose history does not match, without creating,
/// changing or locking anything, and before `serve` binds its HTTP port.
#[test]
fn serve_and_doctor_only_read_the_history() {
    if reexec_without_pg_environment("migration::serve_and_doctor_only_read_the_history") {
        return;
    }
    let db = Cluster::start_new();
    let dir = tempdir().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let admin = runtime.block_on(admin_pool(&db));
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let check = |command: &str, message: &str| {
        let output = match command {
            "serve" => serve_command(dir.path(), &db, occupied.local_addr().unwrap())
                .stdout(Stdio::piped())
                .output()
                .unwrap(),
            _ => ie_command(dir.path())
                .arg(command)
                .env("IE_DATABASE_URL", db.url(PASSWORD))
                .output()
                .unwrap(),
        };
        assert_eq!(output.status.code(), Some(1), "{command}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(message), "{command}: {stderr}");
        assert!(!stderr.contains("could not bind"), "{stderr}");
        assert!(!stderr.contains(PASSWORD) && !stderr.contains("postgres://"));
        assert!(output.stdout.is_empty());
    };

    for command in ["doctor", "serve"] {
        check(command, "the migration history table does not exist");
    }
    assert!(!runtime.block_on(exists(&admin, "_sqlx_migrations")));

    runtime
        .block_on(migration::migrate(
            &db.config(PASSWORD),
            &migrator(embedded(1)),
        ))
        .unwrap();
    let before = runtime.block_on(history(&admin));
    for command in ["doctor", "serve"] {
        check(command, "4 migration(s) are not applied");
    }
    assert_eq!(runtime.block_on(history(&admin)), before);
    assert!(!runtime.block_on(exists(&admin, "resource_states")));

    migrate_with_cli(&db);
    runtime.block_on(execute(
        &admin,
        "UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 3",
    ));
    for command in ["doctor", "serve", "migrate"] {
        check(command, "migration 3 was changed after it was applied");
    }
}

/// `doctor` does not wait for the migration lock: it succeeds while another run holds it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_does_not_take_the_migration_lock() {
    if reexec_without_pg_environment("migration::doctor_does_not_take_the_migration_lock") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    migration::migrate(&db.config(PASSWORD), migration::embedded())
        .await
        .unwrap();
    // The next file after the embedded ones, so `doctor` still finds a valid history.
    let mut extended = embedded(5);
    extended.push(custom(
        6,
        "SELECT pg_advisory_xact_lock_shared(4242); CREATE TABLE sixth_probe (id integer)",
    ));
    let gate = Gate::close(&db, GATE).await;
    let config = db.config(PASSWORD);
    let held = tokio::spawn(async move {
        migration::migrate_with_limits(&config, &migrator(extended), &patient()).await
    });
    advisory_waiter(&admin, "%pg_advisory_xact_lock_shared%").await;

    let dir = tempdir().unwrap();
    let mut doctor = ie_command(dir.path());
    doctor
        .arg("doctor")
        .env("IE_DATABASE_URL", db.url(PASSWORD));
    let output = tokio::task::spawn_blocking(move || doctor.output().unwrap())
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !held.is_finished(),
        "the migration lock was not held during doctor"
    );

    gate.open().await;
    assert_eq!(held.await.unwrap(), Ok(vec![6]));
}
