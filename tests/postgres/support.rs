//! Shared helpers for the persistence (Phase 2) and API key (Phase 3) tests.

use std::{collections::BTreeSet, time::Duration};

use chrono::{DateTime, NaiveDate, NaiveDateTime, SubsecRound, Utc};
use integration_engine::{
    domain::{
        ApiKeyMetadata, ApiKeyName, Connection as IeConnection, ConnectionId, Permission, Provider,
        time,
        todoist::{
            Deadline, Due, DueDate, Duration as TaskDuration, DurationUnit, Priority,
            TodoistProject, TodoistProjectFields, TodoistProjectId, TodoistTask, TodoistTaskFields,
            TodoistTaskId,
        },
    },
    security::{ApiKeySecret, AuthenticatedKey, PresentedApiKey},
    storage::{self, DatabaseConfig, PostgresStore, migration},
};
use sqlx::{Connection, PgConnection, PgPool, SqlSafeStr, postgres::PgConnectOptions};
use tokio::time::{Instant, sleep};

use crate::cluster::{Cluster, PASSWORD};

/// Advisory lock key the tests hold to stop a backend at a chosen point.
pub const GATE: i64 = 4242;

/// Another test-only key for the reader in the snapshot test.
pub const READ_GATE: i64 = 4243;

pub fn database_url(db: &Cluster, user: &str, password: &str, database: &str) -> String {
    db.url(PASSWORD)
        .replacen(
            &format!("ie_test:{PASSWORD}@"),
            &format!("{user}:{password}@"),
            1,
        )
        .replacen("/postgres?", &format!("/{database}?"), 1)
}

pub fn database_config(db: &Cluster, database: &str) -> DatabaseConfig {
    database_url(db, "ie_test", PASSWORD, database)
        .parse()
        .unwrap()
}

/// A pool for setup, fault injection and inspection, separate from the store's pool.
pub async fn admin_pool(db: &Cluster) -> PgPool {
    storage::connect(&db.config(PASSWORD), 4).await.unwrap()
}

/// Applies the embedded migrations and returns a store and an admin pool.
pub async fn migrated(db: &Cluster) -> (PostgresStore, PgPool) {
    migration::migrate(&db.config(PASSWORD), migration::embedded())
        .await
        .unwrap();
    let pool = storage::connect(&db.config(PASSWORD), 4).await.unwrap();
    (PostgresStore::new(pool).unwrap(), admin_pool(db).await)
}

pub async fn execute(pool: &PgPool, sql: impl SqlSafeStr) {
    sqlx::raw_sql(sql).execute(pool).await.unwrap();
}

pub async fn scalar_i64(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

pub async fn exists(pool: &PgPool, table: &str) -> bool {
    sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Waits until `probe` returns a value. The tests synchronize on observed PostgreSQL state;
/// the short sleep only spaces out the probes.
pub async fn poll<T, F, Fut>(what: &str, mut probe: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(value) = probe().await {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        sleep(Duration::from_millis(10)).await;
    }
}

/// Waits until every connection of `pool` is back in it: open and idle.
pub async fn all_idle(pool: &PgPool) {
    poll("every connection back in the pool", || async {
        (pool.size() > 0 && pool.num_idle() == pool.size() as usize).then_some(())
    })
    .await;
}

/// The backend waiting for an advisory lock while running a statement that matches `query`.
pub async fn advisory_waiter(admin: &PgPool, query: &'static str) -> i32 {
    poll("a backend waiting for an advisory lock", || async {
        sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity \
             WHERE wait_event_type = 'Lock' AND wait_event = 'advisory' AND query LIKE $1",
        )
        .bind(query)
        .fetch_optional(admin)
        .await
        .unwrap()
    })
    .await
}

/// The backend whose lock wait is blocked by `blocker`, and the statement it is running.
pub async fn blocked_by(admin: &PgPool, blocker: i32) -> (i32, String) {
    poll("a backend blocked by the gated backend", || async {
        sqlx::query_as(
            "SELECT pid, query FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
        )
        .bind(blocker)
        .fetch_optional(admin)
        .await
        .unwrap()
    })
    .await
}

/// Ends the session of a backend that a test found in a state it set up, as a fault.
pub async fn terminate(admin: &PgPool, pid: i32) {
    let signalled: bool = sqlx::query_scalar("SELECT pg_terminate_backend($1)")
        .bind(pid)
        .fetch_one(admin)
        .await
        .unwrap();
    assert!(signalled, "backend {pid} was not signalled");
}

pub async fn is_waiting(admin: &PgPool, pid: i32) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = $1 AND wait_event_type = 'Lock')",
    )
    .bind(pid)
    .fetch_one(admin)
    .await
    .unwrap()
}

/// Holds an advisory lock on its own session. Backends that run `pg_advisory_xact_lock_shared`
/// on the same key wait until the gate opens.
pub struct Gate(PgConnection);

impl Gate {
    pub async fn close(db: &Cluster, key: i64) -> Self {
        Self::close_in(db, "postgres", key).await
    }

    /// Advisory locks belong to one database, so a gate stops only backends of `database`.
    pub async fn close_in(db: &Cluster, database: &str, key: i64) -> Self {
        let options: PgConnectOptions = database_url(db, "ie_test", PASSWORD, database)
            .parse()
            .unwrap();
        let mut conn = PgConnection::connect_with(&options).await.unwrap();
        sqlx::query("SELECT pg_advisory_lock($1)")
            .bind(key)
            .execute(&mut conn)
            .await
            .unwrap();
        Self(conn)
    }

    pub async fn open(self) {
        self.0.close().await.unwrap();
    }
}

/// Makes transactions that set `synchronous_commit = on` wait for a standby that never
/// connects; everything else commits locally. The cluster restarts so that every backend and
/// the checkpointer start with the setting, and returns a fresh admin pool.
pub async fn configure_unreachable_standby(db: &mut Cluster, admin: PgPool) -> PgPool {
    execute(
        &admin,
        "ALTER SYSTEM SET synchronous_standby_names = 'ie_test_absent_standby'",
    )
    .await;
    execute(&admin, "ALTER SYSTEM SET synchronous_commit = 'local'").await;
    admin.close().await;
    db.stop();
    db.start();
    let admin = admin_pool(db).await;
    let names: String = sqlx::query_scalar("SHOW synchronous_standby_names")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(names, "ie_test_absent_standby");
    admin
}

/// Sets `synchronous_standby_names` for the test cluster, reloads the configuration and waits
/// until a session of `admin` sees the new value. An empty `names` restores the default.
pub async fn set_synchronous_standby_names(admin: &PgPool, names: &'static str) {
    execute(
        admin,
        sqlx::AssertSqlSafe(format!(
            "ALTER SYSTEM SET synchronous_standby_names = '{names}'"
        )),
    )
    .await;
    execute(admin, "SELECT pg_reload_conf()").await;
    poll("the reloaded synchronous_standby_names", || async {
        let current: String = sqlx::query_scalar("SHOW synchronous_standby_names")
            .fetch_one(admin)
            .await
            .unwrap();
        (current == names).then_some(())
    })
    .await;
}

/// SQL that makes `action` (PL/pgSQL statements) run inside the COMMIT of a transaction that
/// inserts a row matching `when` into `table`, also when the transaction first runs
/// `SET CONSTRAINTS ALL IMMEDIATE`, as `ie migrate` does before it reads its success record
/// back. A deferred trigger on `table` fires at `SET CONSTRAINTS ALL IMMEDIATE`, defers all
/// constraints again and queues a deferred trigger on a side table; that one runs `action` at
/// COMMIT.
pub fn at_commit(name: &str, table: &str, when: &str, action: &str) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(format!(
        "CREATE TABLE {name}_queue (id integer); \
         CREATE FUNCTION {name}() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN {action} RETURN NULL; END $$; \
         CREATE CONSTRAINT TRIGGER {name} AFTER INSERT ON {name}_queue \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {name}(); \
         CREATE FUNCTION {name}_defer() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN SET CONSTRAINTS ALL DEFERRED; INSERT INTO {name}_queue VALUES (1); RETURN NULL; \
         END $$; \
         CREATE CONSTRAINT TRIGGER {name}_defer AFTER INSERT ON {table} \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ({when}) \
         EXECUTE FUNCTION {name}_defer()"
    ))
}

/// The backend that sent COMMIT, committed locally and now waits for the standby.
pub async fn commit_waiting_for_standby(admin: &PgPool) -> i32 {
    poll("a COMMIT waiting for synchronous replication", || async {
        sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity WHERE wait_event = 'SyncRep' AND query = 'COMMIT'",
        )
        .fetch_optional(admin)
        .await
        .unwrap()
    })
    .await
}

pub fn utc(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().to_utc()
}

pub fn local(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap()
}

pub fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

/// A personal project with every optional field empty.
pub fn project(id: &str) -> TodoistProject {
    TodoistProject::new(TodoistProjectFields {
        id: TodoistProjectId::new(id.into()).unwrap(),
        name: format!("Project {id}"),
        description: String::new(),
        color: "charcoal".into(),
        parent_id: None,
        workspace_id: None,
        folder_id: None,
        child_order: 0,
        default_order: 0,
        order_key: None,
        default_order_key: None,
        is_collapsed: false,
        is_favorite: false,
        is_shared: false,
        is_inbox: false,
        is_frozen: false,
        view_style: "list".into(),
        created_at: None,
        updated_at: None,
    })
    .unwrap()
}

/// A workspace project with every optional field set.
pub fn full_project(id: &str) -> TodoistProject {
    TodoistProject::new(TodoistProjectFields {
        id: TodoistProjectId::new(id.into()).unwrap(),
        name: "Team 'roadmap' \\ $1".into(),
        description: "multi\nline".into(),
        color: "berry_red".into(),
        parent_id: Some(TodoistProjectId::new("parent-not-cached".into()).unwrap()),
        workspace_id: Some("0042".into()),
        folder_id: Some("folder-7".into()),
        child_order: i32::MIN,
        default_order: i32::MAX,
        order_key: Some("a0V".into()),
        default_order_key: Some(String::new()),
        is_collapsed: true,
        is_favorite: true,
        is_shared: true,
        is_inbox: true,
        is_frozen: true,
        view_style: "board".into(),
        created_at: Some(utc("2026-12-05T01:02:03.123456Z")),
        updated_at: Some(utc("1999-12-31T23:59:59.999999Z")),
    })
    .unwrap()
}

/// A task with every optional field empty.
pub fn task(id: &str) -> TodoistTask {
    TodoistTask::new(TodoistTaskFields {
        id: TodoistTaskId::new(id.into()).unwrap(),
        content: format!("Task {id}"),
        description: String::new(),
        priority: Priority::new(1).unwrap(),
        labels: Vec::new(),
        project_id: TodoistProjectId::new("project-not-cached".into()).unwrap(),
        section_id: None,
        parent_id: None,
        child_order: 0,
        day_order: -1,
        order_key: None,
        is_collapsed: false,
        user_id: "user-1".into(),
        added_by_uid: None,
        assigned_by_uid: None,
        responsible_uid: None,
        added_at: None,
        updated_at: None,
        due: None,
        deadline: None,
        duration: None,
    })
    .unwrap()
}

pub fn tasks(prefix: &str, count: usize) -> Vec<TodoistTask> {
    (0..count)
        .map(|i| task(&format!("{prefix}{i:05}")))
        .collect()
}

/// A task with every optional field set and the given due, deadline and duration.
pub fn full_task(
    id: &str,
    due: Option<Due>,
    deadline: Option<Deadline>,
    duration: Option<TaskDuration>,
) -> TodoistTask {
    TodoistTask::new(TodoistTaskFields {
        id: TodoistTaskId::new(id.into()).unwrap(),
        content: "Pay rent'; DROP TABLE todoist_tasks; --".into(),
        description: "line 1\nline 2 \u{1F4C5}".into(),
        priority: Priority::new(4).unwrap(),
        labels: vec![
            "home".into(),
            String::new(),
            "a,b".into(),
            "{x}".into(),
            "NULL".into(),
        ],
        project_id: TodoistProjectId::new("project-1".into()).unwrap(),
        section_id: Some("section-1".into()),
        parent_id: Some(TodoistTaskId::new("parent-task".into()).unwrap()),
        child_order: i32::MAX,
        day_order: i32::MIN,
        order_key: Some("Zz~".into()),
        is_collapsed: true,
        user_id: "user-1".into(),
        added_by_uid: Some("user-2".into()),
        assigned_by_uid: Some("user-3".into()),
        responsible_uid: Some("user-4".into()),
        added_at: Some(utc("2026-12-05T00:00:00.000001Z")),
        updated_at: Some(utc("2026-12-05T23:59:59.999999Z")),
        due,
        deadline,
        duration,
    })
    .unwrap()
}

/// Due, deadline and duration combinations covering every stored form.
pub fn task_variants() -> Vec<TodoistTask> {
    let due = |date: DueDate, lang: Option<&str>| {
        Some(Due::new(date, true, "every mon".into(), lang.map(Into::into)).unwrap())
    };
    let fixed = || DueDate::Fixed {
        at: utc("2026-12-05T00:30:00.654321Z"),
        timezone: "Asia/Tokyo".into(),
    };
    vec![
        full_task(
            "v-date-lang",
            due(DueDate::Date(date(2026, 12, 5)), Some("ja")),
            Some(Deadline::new(date(2026, 12, 31), Some("en".into())).unwrap()),
            Some(TaskDuration::new(15, DurationUnit::Minute).unwrap()),
        ),
        full_task(
            "v-date-nolang",
            due(DueDate::Date(date(-4713, 11, 24)), None),
            Some(Deadline::new(date(2026, 12, 31), None).unwrap()),
            Some(TaskDuration::new(i32::MAX, DurationUnit::Day).unwrap()),
        ),
        full_task(
            "v-floating-lang",
            due(
                DueDate::Floating(local("2026-12-05T09:30:00.123456")),
                Some(""),
            ),
            None,
            None,
        ),
        full_task(
            "v-floating-nolang",
            due(
                // chrono's latest value, at microsecond precision.
                DueDate::Floating(NaiveDateTime::MAX.trunc_subsecs(6)),
                None,
            ),
            None,
            Some(TaskDuration::new(1, DurationUnit::Minute).unwrap()),
        ),
        full_task("v-fixed-lang", due(fixed(), Some("de")), None, None),
        full_task(
            "v-fixed-nolang",
            due(
                DueDate::Fixed {
                    at: date(-4713, 11, 24).and_hms_opt(0, 0, 0).unwrap().and_utc(),
                    timezone: "UTC".into(),
                },
                None,
            ),
            None,
            None,
        ),
        full_task("v-none", None, None, None),
        task("v-minimal"),
    ]
}

/// Registers a Todoist connection and returns its ID.
pub async fn add_connection(store: &PostgresStore, name: &str) -> ConnectionId {
    let connection = IeConnection::new(Provider::Todoist, name.into());
    store.create_connection(&connection).await.unwrap();
    connection.id()
}

pub fn key_name(name: &str) -> ApiKeyName {
    ApiKeyName::new(name).unwrap()
}

/// Issues and stores a new key that expires at `expires_at`, if given.
pub async fn issue(
    store: &PostgresStore,
    name: &str,
    expires_at: Option<DateTime<Utc>>,
) -> ApiKeySecret {
    let key = ApiKeySecret::generate().unwrap();
    let metadata = ApiKeyMetadata::new(key.id(), key_name(name), expires_at).unwrap();
    store.create_api_key(&key, &metadata).await.unwrap();
    key
}

/// Stores a key that was created two hours ago and expired an hour ago.
pub async fn issue_expired(store: &PostgresStore, name: &str) -> ApiKeySecret {
    let key = ApiKeySecret::generate().unwrap();
    let now = time::now();
    let metadata = ApiKeyMetadata::restore(
        key.id(),
        key_name(name),
        now - chrono::Duration::hours(2),
        Some(now - chrono::Duration::hours(1)),
        None,
    )
    .unwrap();
    store.create_api_key(&key, &metadata).await.unwrap();
    key
}

pub fn presented(key: &ApiKeySecret) -> PresentedApiKey<'_> {
    PresentedApiKey::parse(key.expose()).unwrap()
}

pub async fn authenticated(store: &PostgresStore, key: &ApiKeySecret) -> AuthenticatedKey {
    store.authenticate(&presented(key)).await.unwrap()
}

pub fn permissions(list: &[Permission]) -> BTreeSet<Permission> {
    list.iter().copied().collect()
}

/// The key's text as the client sends it.
pub fn key_text(key: &ApiKeySecret) -> &str {
    std::str::from_utf8(key.expose()).unwrap()
}

/// A login role that neither owns the tables nor is a superuser, so that row-level security
/// applies to it, and a store on its own pool of `size` connections.
pub async fn app_store(db: &Cluster, admin: &PgPool, size: u32) -> PostgresStore {
    PostgresStore::new(app_pool(db, admin, size).await).unwrap()
}

/// The pool of [`app_store`], for tests that watch its slots.
pub async fn app_pool(db: &Cluster, admin: &PgPool, size: u32) -> PgPool {
    execute(
        admin,
        "CREATE ROLE ie_app LOGIN PASSWORD 'phase3-app-password'; \
         GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO ie_app",
    )
    .await;
    storage::connect(
        &database_url(db, "ie_app", "phase3-app-password", "postgres")
            .parse()
            .unwrap(),
        size,
    )
    .await
    .unwrap()
}

/// Makes every read of `table` by `ie_app` wait for the read gate, after the statement took its
/// snapshot. The table's owner and superusers are not stopped.
pub async fn gate_reads_of(admin: &PgPool, table: &str) {
    execute(
        admin,
        sqlx::AssertSqlSafe(format!(
            "CREATE OR REPLACE FUNCTION wait_for_read_gate() RETURNS boolean LANGUAGE plpgsql AS $$ \
             BEGIN PERFORM pg_advisory_xact_lock_shared({READ_GATE}); RETURN true; END $$; \
             ALTER TABLE {table} ENABLE ROW LEVEL SECURITY; \
             CREATE POLICY wait_for_read_gate ON {table} USING (wait_for_read_gate()) \
             WITH CHECK (true)"
        )),
    )
    .await;
}
