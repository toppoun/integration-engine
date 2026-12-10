//! `ie migrate` as a process when a file, its COMMIT or a later step fails: the exit code,
//! stdout and stderr, and what the database holds afterwards. The embedded files cannot be
//! changed, so the faults come from triggers on SQLx's history table created before the run,
//! from a test gate, from the cluster's replication setting, or from the test proxy.

use integration_engine::storage::migration;
use sqlx::{PgPool, SqlSafeStr};

use super::*;
use crate::{
    migration::{
        assert_no_advisory_locks, custom, history, migrator, patient, versions,
        wait_for_lock_release,
    },
    proxy::{CommitFault, StatementFault},
    support::{
        GATE, Gate, admin_pool, advisory_waiter, at_commit, database_config, database_url, execute,
        exists, set_synchronous_standby_names, terminate,
    },
};

/// SQLx's history table, created before the first run so that triggers can be attached to it.
const HISTORY_TABLE: &str = "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, \
     description TEXT NOT NULL, installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), \
     success BOOLEAN NOT NULL, checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL)";

const APPLIED_1: &str = "Applied migration 1.";
const APPLIED_2: &str = "Applied migration 2.";

/// `ie migrate` closed a session it could not use without unlocking.
const CLOSED_WITHOUT_UNLOCK: &str = "ie: the migration session did not end cleanly: the \
     migration lock was not released explicitly because the session could not be used; IE \
     closed its connection, and PostgreSQL releases the lock when it ends the session";

const UNKNOWN: &str = "ie: migration failed: the outcome of migration 2 is unknown: COMMIT was \
     sent but not confirmed; check the migration history before running `ie migrate` again: ";

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    code: Option<i32>,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

fn failed(stdout: &[&str], stderr: &[&str]) -> Outcome {
    let lines = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect();
    Outcome {
        code: Some(1),
        stdout: lines(stdout),
        stderr: lines(stderr),
    }
}

fn url(db: &Cluster, database: &str) -> String {
    database_url(db, "ie_test", PASSWORD, database)
}

/// Runs `ie migrate` and checks that no secret reaches its output.
async fn migrate_cli(url: String) -> Outcome {
    tokio::task::spawn_blocking(move || {
        let dir = tempdir().unwrap();
        let output = ie_command(dir.path())
            .arg("migrate")
            .env("IE_DATABASE_URL", url)
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        for text in [&stdout, &stderr] {
            assert!(
                !text.contains(PASSWORD) && !text.contains("postgres://"),
                "{text}"
            );
        }
        let lines = |text: String| text.lines().map(str::to_owned).collect();
        Outcome {
            code: output.status.code(),
            stdout: lines(stdout),
            stderr: lines(stderr),
        }
    })
    .await
    .unwrap()
}

/// A new database with SQLx's history table and `setup` applied, and a pool on it.
async fn prepare(db: &Cluster, admin: &PgPool, name: &str, setup: impl SqlSafeStr) -> PgPool {
    execute(
        admin,
        sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")),
    )
    .await;
    let pool = storage::connect(&database_config(db, name), 1)
        .await
        .unwrap();
    execute(&pool, HISTORY_TABLE).await;
    execute(&pool, setup).await;
    pool
}

/// A new database with the first embedded migration applied by the library, and a pool on it.
async fn first_applied(db: &Cluster, admin: &PgPool, name: &str) -> PgPool {
    execute(
        admin,
        sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")),
    )
    .await;
    let config = database_config(db, name);
    let first = migrator(migration::embedded().iter().take(1).cloned().collect());
    assert_eq!(migration::migrate(&config, &first).await, Ok(vec![1]));
    storage::connect(&config, 1).await.unwrap()
}

/// The first embedded file is applied; whether the second is applied is `second`; the third
/// never ran.
async fn assert_stopped_at_second(pool: &PgPool, second: bool) {
    assert!(exists(pool, "connections").await);
    assert_eq!(exists(pool, "resource_states").await, second);
    assert!(!exists(pool, "todoist_projects").await);
    assert!(!exists(pool, "todoist_tasks").await);
    let rows = history(pool).await;
    if second {
        assert_eq!(versions(pool).await, [1, 2]);
        assert!(rows.iter().all(|row| row.success));
        assert!(rows[0].execution_time >= 0);
        // The run stopped before it recorded the execution time of the second file.
        assert_eq!(rows[1].execution_time, -1);
    } else {
        assert_eq!(versions(pool).await, [1]);
        assert!(rows[0].success && rows[0].execution_time >= 0);
    }
}

/// Failures that PostgreSQL reports with an `ERROR` on a session that continues: the run stops
/// at the second file, `ie migrate` exits with 1, prints what it applied and why it stopped,
/// and releases the lock explicitly.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migrate_cli_reports_definite_failures() {
    if reexec_without_pg_environment("migration_cli::migrate_cli_reports_definite_failures") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let cases: [(&str, &'static str, Outcome, bool); 4] = [
        // A deferred trigger fires at `SET CONSTRAINTS ALL IMMEDIATE`, before COMMIT.
        (
            "rejected_before_commit",
            "CREATE FUNCTION reject_commit() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN RAISE EXCEPTION 'rejected at commit'; END $$; \
             CREATE CONSTRAINT TRIGGER reject_commit AFTER INSERT ON _sqlx_migrations \
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.version = 2) \
             EXECUTE FUNCTION reject_commit()",
            failed(
                &[APPLIED_1],
                &[
                    "ie: migration failed: migration 2 was not applied: it failed before \
                   COMMIT: PostgreSQL returned an error (SQLSTATE P0001)",
                ],
            ),
            false,
        ),
        (
            "record_suppressed",
            "CREATE FUNCTION suppress_record() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN RETURN NULL; END $$; \
             CREATE TRIGGER suppress_record BEFORE INSERT ON _sqlx_migrations \
             FOR EACH ROW WHEN (NEW.version = 2) EXECUTE FUNCTION suppress_record()",
            failed(
                &[APPLIED_1],
                &[
                    "ie: migration failed: migration 2 was not applied: its success record was \
                   not written as expected",
                ],
            ),
            false,
        ),
        (
            "execution_time_failed",
            "CREATE FUNCTION refuse_update() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN RAISE EXCEPTION 'history update refused'; END $$; \
             CREATE TRIGGER refuse_update BEFORE UPDATE ON _sqlx_migrations \
             FOR EACH ROW WHEN (NEW.version = 2) EXECUTE FUNCTION refuse_update()",
            failed(
                &[APPLIED_1, APPLIED_2],
                &[
                    "ie: migration failed: migration 2 was applied, but recording its execution \
                   time failed: PostgreSQL returned an error (SQLSTATE P0001)",
                ],
            ),
            true,
        ),
        (
            "execution_time_suppressed",
            "CREATE FUNCTION suppress_update() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN RETURN NULL; END $$; \
             CREATE TRIGGER suppress_update BEFORE UPDATE ON _sqlx_migrations \
             FOR EACH ROW WHEN (NEW.version = 2) EXECUTE FUNCTION suppress_update()",
            failed(
                &[APPLIED_1, APPLIED_2],
                &[
                    "ie: migration failed: migration 2 was applied, but no history row took its \
                   execution time",
                ],
            ),
            true,
        ),
    ];
    for (name, setup, expected, second) in cases {
        let pool = prepare(&db, &admin, name, setup).await;
        assert_eq!(migrate_cli(url(&db, name)).await, expected, "{name}");
        assert_stopped_at_second(&pool, second).await;
        assert_no_advisory_locks(&pool).await;
        pool.close().await;
    }

    // The same rejection, queued again for COMMIT: PostgreSQL rejects COMMIT itself.
    let pool = prepare(
        &db,
        &admin,
        "commit_rejected",
        at_commit(
            "reject_commit",
            "_sqlx_migrations",
            "NEW.version = 2",
            "RAISE EXCEPTION 'rejected at commit';",
        ),
    )
    .await;
    assert_eq!(
        migrate_cli(url(&db, "commit_rejected")).await,
        failed(
            &[APPLIED_1],
            &[
                "ie: migration failed: migration 2 was not applied: PostgreSQL rejected COMMIT \
               (SQLSTATE P0001)"
            ],
        )
    );
    assert_stopped_at_second(&pool, false).await;
    assert_no_advisory_locks(&pool).await;
    pool.close().await;

    // A deferred trigger inside COMMIT marks the committed second file as failed. The file is
    // reported as applied, the history check after it stops the run before the third file, and
    // nothing is repaired.
    let pool = first_applied(&db, &admin, "changed_at_commit").await;
    execute(
        &pool,
        at_commit(
            "mark_failed",
            "_sqlx_migrations",
            "NEW.version = 2",
            "UPDATE _sqlx_migrations SET success = FALSE WHERE version = 2;",
        ),
    )
    .await;
    assert_eq!(
        migrate_cli(url(&db, "changed_at_commit")).await,
        failed(
            &[APPLIED_2],
            &[
                "ie: migration failed: the migration history does not match this build after \
               applying: migration 2 is recorded as failed"
            ],
        )
    );
    assert!(exists(&pool, "resource_states").await);
    assert!(!exists(&pool, "todoist_projects").await);
    let rows = history(&pool).await;
    assert_eq!(versions(&pool).await, [1, 2]);
    assert!(!rows[1].success && rows[1].execution_time >= 0);
    assert_no_advisory_locks(&pool).await;
    pool.close().await;
}

/// `ie migrate` refuses a cluster with synchronous standbys, and stops when it cannot read the
/// setting: exit code 1, the reason, nothing applied and the migration lock never requested.
/// With the setting empty again, the same database migrates.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migrate_cli_refuses_synchronous_replication() {
    if reexec_without_pg_environment("migration_cli::migrate_cli_refuses_synchronous_replication") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let pool = first_applied(&db, &admin, "sync_refused").await;
    let before = history(&pool).await;
    let locks = db.proxy.executed("SELECT pg_advisory_lock");

    set_synchronous_standby_names(&admin, "ie_test_absent_standby").await;
    assert_eq!(
        migrate_cli(url(&db, "sync_refused")).await,
        failed(
            &[],
            &[
                "ie: migration failed: synchronous replication is configured \
               (synchronous_standby_names is not empty), and `ie migrate` does not support it; \
               no migration was applied"
            ],
        )
    );
    assert_eq!(history(&pool).await, before);
    assert!(!exists(&pool, "resource_states").await);
    set_synchronous_standby_names(&admin, "").await;

    db.proxy
        .inject_statement_fault("SHOW synchronous_standby_names", StatementFault::Close);
    assert_eq!(
        migrate_cli(url(&db, "sync_refused")).await,
        failed(
            &[],
            &[
                "ie: migration failed: could not check the replication setting; no migration was \
               applied: the PostgreSQL session failed or ended"
            ],
        )
    );
    assert!(!db.proxy.statement_fault_pending());
    assert_eq!(history(&pool).await, before);
    assert!(!exists(&pool, "resource_states").await);
    assert_eq!(db.proxy.executed("SELECT pg_advisory_lock"), locks);
    assert_no_advisory_locks(&pool).await;

    assert_eq!(
        migrate_cli(url(&db, "sync_refused")).await,
        Outcome {
            code: Some(0),
            stdout: vec![
                APPLIED_2.into(),
                "Applied migration 3.".into(),
                "Applied migration 4.".into(),
                "Applied migration 5.".into(),
                "Database migrations are up to date.".into(),
            ],
            stderr: vec![],
        }
    );
}

/// The COMMIT of the second file ends without a usable answer. `ie migrate` exits with 1,
/// reports the outcome as unknown whatever PostgreSQL did, and closes the session without
/// unlocking; PostgreSQL then ends the session and releases the lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migrate_cli_reports_unknown_commit_outcomes() {
    if reexec_without_pg_environment("migration_cli::migrate_cli_reports_unknown_commit_outcomes") {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;

    // The backend is terminated inside COMMIT, before the commit record: nothing is applied.
    let pool = prepare(
        &db,
        &admin,
        "lost_before_commit",
        at_commit(
            "wait_at_commit",
            "_sqlx_migrations",
            "NEW.version = 2",
            "PERFORM pg_advisory_xact_lock_shared(4242);",
        ),
    )
    .await;
    let gate = Gate::close_in(&db, "lost_before_commit", GATE).await;
    let cli = tokio::spawn(migrate_cli(url(&db, "lost_before_commit")));
    let pid = advisory_waiter(&admin, "COMMIT").await;
    terminate(&admin, pid).await;
    assert_eq!(
        cli.await.unwrap(),
        failed(
            &[APPLIED_1],
            &[
                CLOSED_WITHOUT_UNLOCK,
                &format!("{UNKNOWN}the PostgreSQL session failed or ended (SQLSTATE 57P01)"),
            ],
        )
    );
    gate.open().await;
    assert_stopped_at_second(&pool, false).await;
    wait_for_lock_release(&pool).await;
    pool.close().await;

    // The test proxy turns the COMMIT response into an ERROR after PostgreSQL committed. The
    // status query says committed: applied, not unknown.
    let pool = first_applied(&db, &admin, "error_after_commit").await;
    db.proxy.inject_commit_fault(CommitFault::Error);
    assert_eq!(
        migrate_cli(url(&db, "error_after_commit")).await,
        failed(
            &[APPLIED_2],
            &[
                "ie: migration failed: migration 2 was applied, but COMMIT returned an error \
               (SQLSTATE XX000)"
            ],
        )
    );
    assert!(!db.proxy.commit_fault_pending());
    assert_stopped_at_second(&pool, true).await;
    assert_no_advisory_locks(&pool).await;
    pool.close().await;

    // The same, but the connection closes before the status query is answered.
    let pool = first_applied(&db, &admin, "status_query_failed").await;
    db.proxy.inject_commit_fault(CommitFault::ErrorThenClose);
    assert_eq!(
        migrate_cli(url(&db, "status_query_failed")).await,
        failed(
            &[],
            &[
                CLOSED_WITHOUT_UNLOCK,
                &format!("{UNKNOWN}PostgreSQL returned an error (SQLSTATE XX000)"),
            ],
        )
    );
    assert!(!db.proxy.commit_fault_pending());
    assert_stopped_at_second(&pool, true).await;
    wait_for_lock_release(&pool).await;
}

/// The test proxy drops the COMMIT response of the second file after PostgreSQL committed and
/// closes the connection: the file is applied, but `ie migrate` cannot know and reports it as
/// unknown. (A response lost while PostgreSQL waits for a synchronous standby cannot happen:
/// `ie migrate` refuses that setup, see `migrate_cli_refuses_synchronous_replication`.)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migrate_cli_reports_a_lost_commit_response_as_unknown() {
    if reexec_without_pg_environment(
        "migration_cli::migrate_cli_reports_a_lost_commit_response_as_unknown",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    let pool = first_applied(&db, &admin, "lost_after_commit").await;
    db.proxy.inject_commit_fault(CommitFault::Close);
    assert_eq!(
        migrate_cli(url(&db, "lost_after_commit")).await,
        failed(
            &[],
            &[
                CLOSED_WITHOUT_UNLOCK,
                &format!("{UNKNOWN}the PostgreSQL session failed or ended"),
            ],
        )
    );
    assert!(!db.proxy.commit_fault_pending());
    assert_stopped_at_second(&pool, true).await;
    wait_for_lock_release(&pool).await;
}

/// Another run holds the migration lock: `ie migrate` gives up after `lock_timeout` and exits
/// with 1 without applying anything.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migrate_cli_gives_up_waiting_for_the_migration_lock() {
    if reexec_without_pg_environment(
        "migration_cli::migrate_cli_gives_up_waiting_for_the_migration_lock",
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
    advisory_waiter(&admin, "%pg_advisory_xact_lock_shared%").await;

    let started = Instant::now();
    assert_eq!(
        migrate_cli(db.url(PASSWORD)).await,
        failed(
            &[],
            &[
                "ie: migration failed: could not acquire the migration lock; no migration was \
               applied: PostgreSQL returned an error (SQLSTATE 55P03)"
            ],
        )
    );
    assert!(started.elapsed() >= migration::MigrationLimits::DEFAULT.lock_timeout);
    assert!(!exists(&admin, "connections").await);

    gate.open().await;
    assert_eq!(holder.await.unwrap(), Ok(vec![1]));
    assert_no_advisory_locks(&admin).await;
}
