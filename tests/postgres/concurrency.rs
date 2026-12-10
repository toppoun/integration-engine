//! Lock order and isolation of `PostgresStore` under concurrent operations. Each test stops a
//! backend at a known point with an advisory-lock gate and observes the waits in
//! `pg_stat_activity` and `pg_blocking_pids`; no test depends on timing alone.

use integration_engine::{
    domain::{Connection, ConnectionId, Provider, Resource},
    storage::{PostgresStore, StoreError},
};
use sqlx::PgPool;

use super::*;
use crate::support::{
    GATE, Gate, READ_GATE, advisory_waiter, blocked_by, database_url, execute, is_waiting,
    migrated, poll, project, task, tasks,
};

/// Inserting a task whose ID starts with `gate-` waits for the gate, holding the writer's
/// locks on the connection and the resource state.
const GATED_TASK_INSERT: &str = "CREATE FUNCTION wait_for_gate() RETURNS trigger \
     LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock_shared(4242); RETURN NEW; END $$; \
     CREATE TRIGGER wait_for_gate BEFORE INSERT ON todoist_tasks \
     FOR EACH ROW WHEN (NEW.task_id LIKE 'gate-%') EXECUTE FUNCTION wait_for_gate()";

const WAIT: Duration = Duration::from_secs(10);

async fn connect(store: &PostgresStore, name: &str) -> ConnectionId {
    let connection = Connection::new(Provider::Todoist, name.into());
    store.create_connection(&connection).await.unwrap();
    connection.id()
}

async fn count(pool: &PgPool, table: &str, id: ConnectionId) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE connection_id = $1"
    )))
    .bind(id.as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Starts a task replacement that stops inside its transaction at the gate, and returns its
/// backend PID once it waits there.
async fn gated_task_write(
    store: &PostgresStore,
    admin: &PgPool,
    id: ConnectionId,
) -> (i32, tokio::task::JoinHandle<Result<(), StoreError>>) {
    let writer = store.clone();
    let handle =
        tokio::spawn(async move { writer.replace_todoist_tasks(id, &[task("gate-a")]).await });
    let pid = advisory_waiter(admin, "%INSERT INTO todoist_tasks%").await;
    (pid, handle)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writes_to_the_same_resource_are_serialized() {
    if reexec_without_pg_environment("concurrency::writes_to_the_same_resource_are_serialized") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await;
    execute(&admin, GATED_TASK_INSERT).await;
    let gate = Gate::close(&db, GATE).await;
    let (first, first_write) = gated_task_write(&store, &admin, id).await;

    let second = store.clone();
    let second_write =
        tokio::spawn(async move { second.replace_todoist_tasks(id, &tasks("b", 2)).await });
    let (_, query) = blocked_by(&admin, first).await;
    assert!(
        query.contains("FROM resource_states") && query.contains("FOR UPDATE"),
        "{query}"
    );

    let third = store.clone();
    let third_write = tokio::spawn(async move {
        third
            .record_refresh_failure(id, Resource::Tasks, "late", "after the writes")
            .await
    });
    // Both later writers wait: the second for the first writer's transaction, the third for
    // the row lock queue behind the second. The first waits only for the gate.
    poll("both later writers to wait", || async {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity              WHERE pid <> $1 AND cardinality(pg_blocking_pids(pid)) > 0",
        )
        .bind(first)
        .fetch_one(&admin)
        .await
        .unwrap();
        (waiting == 2).then_some(())
    })
    .await;
    assert!(!second_write.is_finished() && !third_write.is_finished());
    assert_eq!(count(&admin, "todoist_tasks", id).await, 0);

    gate.open().await;
    assert_eq!(first_write.await.unwrap(), Ok(()));
    assert_eq!(second_write.await.unwrap(), Ok(()));
    assert_eq!(third_write.await.unwrap(), Ok(()));
    // The second replacement ran after the first committed and replaced all of its rows.
    let snapshot = store.list_todoist_tasks(id).await.unwrap();
    let ids: Vec<_> = snapshot
        .items()
        .iter()
        .map(|t| t.fields().id.as_str())
        .collect();
    assert_eq!(ids, ["b00000", "b00001"]);
    assert!(snapshot.state().last_success_at().is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_resources_connections_and_readers_do_not_wait() {
    if reexec_without_pg_environment(
        "concurrency::other_resources_connections_and_readers_do_not_wait",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await;
    let other = connect(&store, "Other").await;
    store
        .replace_todoist_tasks(id, &tasks("old", 2))
        .await
        .unwrap();
    let before = store.list_todoist_tasks(id).await.unwrap();
    execute(&admin, GATED_TASK_INSERT).await;
    let gate = Gate::close(&db, GATE).await;
    let (writer, write) = gated_task_write(&store, &admin, id).await;

    timeout(WAIT, async {
        store
            .replace_todoist_projects(id, &[project("p")])
            .await
            .unwrap();
        store
            .record_refresh_attempt(id, Resource::Projects)
            .await
            .unwrap();
        store
            .replace_todoist_tasks(other, &tasks("o", 3))
            .await
            .unwrap();
        store
            .record_refresh_attempt(other, Resource::Tasks)
            .await
            .unwrap();
        // Renaming changes no key column, so it does not conflict with FOR KEY SHARE.
        store.update_connection_name(id, "Renamed").await.unwrap();
        // Readers see the last committed data, not the writer's uncommitted rows.
        assert_eq!(store.list_todoist_tasks(id).await, Ok(before.clone()));
        assert!(store.get_resource_state(id, Resource::Tasks).await.is_ok());
        assert_eq!(store.list_connections().await.unwrap().len(), 2);
    })
    .await
    .expect("an operation waited for the gated writer");
    assert!(is_waiting(&admin, writer).await);
    assert!(!write.is_finished());

    gate.open().await;
    assert_eq!(write.await.unwrap(), Ok(()));
    assert_eq!(
        store
            .get_connection(id)
            .await
            .unwrap()
            .unwrap()
            .display_name(),
        "Renamed"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_delete_waits_for_a_running_write_and_cascades() {
    if reexec_without_pg_environment("concurrency::a_delete_waits_for_a_running_write_and_cascades")
    {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await;
    execute(&admin, GATED_TASK_INSERT).await;
    let gate = Gate::close(&db, GATE).await;
    let (writer, write) = gated_task_write(&store, &admin, id).await;

    let deleter = store.clone();
    let delete = tokio::spawn(async move { deleter.delete_connection(id).await });
    let (_, query) = blocked_by(&admin, writer).await;
    assert!(query.starts_with("DELETE FROM connections"), "{query}");

    gate.open().await;
    assert_eq!(write.await.unwrap(), Ok(()));
    assert_eq!(delete.await.unwrap(), Ok(()));
    for table in ["connections", "resource_states", "todoist_tasks"] {
        assert_eq!(count(&admin, table, id).await, 0, "{table}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_after_a_running_delete_finds_no_connection() {
    if reexec_without_pg_environment(
        "concurrency::a_write_after_a_running_delete_finds_no_connection",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "gate-doomed").await;
    store
        .replace_todoist_tasks(id, &tasks("old", 2))
        .await
        .unwrap();
    // The delete stops after deleting the row, holding its row lock until it commits.
    execute(
        &admin,
        "CREATE FUNCTION wait_for_gate() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM pg_advisory_xact_lock_shared(4242); RETURN OLD; END $$; \
         CREATE TRIGGER wait_for_gate AFTER DELETE ON connections \
         FOR EACH ROW WHEN (OLD.display_name LIKE 'gate-%') EXECUTE FUNCTION wait_for_gate()",
    )
    .await;
    let gate = Gate::close(&db, GATE).await;
    let deleter = store.clone();
    let delete = tokio::spawn(async move { deleter.delete_connection(id).await });
    let deleting = advisory_waiter(&admin, "%DELETE FROM connections%").await;

    let writer = store.clone();
    let write =
        tokio::spawn(async move { writer.replace_todoist_tasks(id, &tasks("new", 3)).await });
    let (_, query) = blocked_by(&admin, deleting).await;
    assert!(
        query.contains("FROM connections") && query.contains("FOR KEY SHARE"),
        "{query}"
    );
    let attempt = store.clone();
    let record =
        tokio::spawn(async move { attempt.record_refresh_attempt(id, Resource::Tasks).await });

    gate.open().await;
    assert_eq!(delete.await.unwrap(), Ok(()));
    assert_eq!(write.await.unwrap(), Err(StoreError::NotFound));
    assert_eq!(record.await.unwrap(), Err(StoreError::NotFound));
    for table in ["connections", "resource_states", "todoist_tasks"] {
        assert_eq!(count(&admin, table, id).await, 0, "{table}");
    }
}

/// A list reads the state and the items from one snapshot. A replacement commits while the
/// reader is in its state read, and the reader's next statement still sees the old items.
/// Under READ COMMITTED it would return the old state with the new items.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_reads_state_and_items_from_one_snapshot() {
    if reexec_without_pg_environment("concurrency::a_list_reads_state_and_items_from_one_snapshot")
    {
        return;
    }
    let db = Cluster::start_new();
    let (owner_store, admin) = migrated(&db).await;
    let id = connect(&owner_store, "Personal").await;
    owner_store
        .replace_todoist_tasks(id, &tasks("old", 2))
        .await
        .unwrap();
    let before = owner_store.list_todoist_tasks(id).await.unwrap();

    // Row-level security applies to roles that neither own the table nor are superusers. In a
    // read-only transaction, reading a state row waits for the read gate. The reader stops in
    // its state read: after its first statement and before the statement that reads the items.
    execute(
        &admin,
        "CREATE ROLE ie_app LOGIN PASSWORD 'phase2-app-password'; \
         GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO ie_app; \
         CREATE FUNCTION wait_in_readers() RETURNS boolean LANGUAGE plpgsql AS $$ \
         BEGIN IF current_setting('transaction_read_only') = 'on' THEN \
         PERFORM pg_advisory_xact_lock_shared(4243); END IF; RETURN true; END $$; \
         ALTER TABLE resource_states ENABLE ROW LEVEL SECURITY; \
         CREATE POLICY wait_in_readers ON resource_states USING (wait_in_readers()) \
         WITH CHECK (true)",
    )
    .await;
    let app = storage::connect(
        &database_url(&db, "ie_app", "phase2-app-password", "postgres")
            .parse()
            .unwrap(),
        4,
    )
    .await
    .unwrap();
    let store = PostgresStore::new(app).unwrap();
    let gate = Gate::close(&db, READ_GATE).await;

    let reader = store.clone();
    let read = tokio::spawn(async move { reader.list_todoist_tasks(id).await });
    let reading = advisory_waiter(&admin, "%FROM resource_states%").await;

    // A writer in another transaction is not stopped by the gate and commits.
    timeout(WAIT, store.replace_todoist_tasks(id, &tasks("new", 3)))
        .await
        .unwrap()
        .unwrap();
    let after = owner_store.list_todoist_tasks(id).await.unwrap();
    assert_eq!(after.items().len(), 3);
    assert_ne!(after.state(), before.state());
    assert!(is_waiting(&admin, reading).await);

    gate.open().await;
    assert_eq!(read.await.unwrap(), Ok(before));
    assert_eq!(store.list_todoist_tasks(id).await, Ok(after));
}
