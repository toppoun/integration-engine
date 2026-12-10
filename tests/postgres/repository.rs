//! `PostgresStore` against a real PostgreSQL: the 15 operations, the stored forms, the state
//! contract, invalid stored data, chunked replacement and COMMIT failure classes.

use integration_engine::{
    domain::{
        Connection, ConnectionId, DomainError, Provider, Resource, ResourceState,
        todoist::{TodoistProject, TodoistProjectId, TodoistTask, TodoistTaskId},
    },
    storage::{PostgresStore, StoreError},
};
use sqlx::PgPool;
use uuid::Uuid;

use super::*;
use crate::{
    migration::STATUS_QUERY,
    proxy::{CommitFault, StatementFault},
    support::{
        GATE, Gate, admin_pool, advisory_waiter, commit_waiting_for_standby,
        configure_unreachable_standby, execute, full_project, migrated, poll, project, scalar_i64,
        task, task_variants, tasks, terminate,
    },
};

async fn connect(store: &PostgresStore, name: &str) -> Connection {
    let connection = Connection::new(Provider::Todoist, name.into());
    store.create_connection(&connection).await.unwrap();
    connection
}

async fn state(store: &PostgresStore, id: ConnectionId, resource: Resource) -> ResourceState {
    store
        .get_resource_state(id, resource)
        .await
        .unwrap()
        .unwrap()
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

/// The SQLSTATE PostgreSQL returns for a statement that must fail.
async fn rejected_with(pool: &PgPool, sql: String) -> String {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.clone()))
        .execute(pool)
        .await
        .map(|_| panic!("accepted: {sql}"))
        .unwrap_err()
        .as_database_error()
        .and_then(|error| error.code())
        .unwrap()
        .into_owned()
}

fn project_ids(items: &[TodoistProject]) -> Vec<&str> {
    items.iter().map(|p| p.fields().id.as_str()).collect()
}

fn task_ids(items: &[TodoistTask]) -> Vec<&str> {
    items.iter().map(|t| t.fields().id.as_str()).collect()
}

fn assert_never_fetched(state: &ResourceState) {
    assert_eq!(state.last_attempt_at(), None);
    assert_eq!(state.last_success_at(), None);
    assert_eq!(state.last_error_code(), None);
    assert_eq!(state.last_error_message(), None);
}

#[tokio::test]
async fn connections_are_registered_listed_renamed_and_deleted() {
    if reexec_without_pg_environment(
        "repository::connections_are_registered_listed_renamed_and_deleted",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    assert_eq!(store.list_connections().await, Ok(vec![]));

    let first = connect(&store, "Personal").await;
    let second = connect(&store, "Work 'quoted' \\ $1; DROP TABLE connections; --").await;
    let third = connect(&store, "").await;
    assert_eq!(
        store.get_connection(first.id()).await,
        Ok(Some(first.clone()))
    );
    let mut expected = vec![first.clone(), second.clone(), third.clone()];
    expected.sort_by_key(|c| (c.created_at(), c.id()));
    assert_eq!(store.list_connections().await, Ok(expected));
    assert_eq!(
        store.create_connection(&first).await,
        Err(StoreError::AlreadyExists)
    );

    // Registration created one empty state row per Todoist resource, in resource order.
    let states = store.list_resource_states(first.id()).await.unwrap();
    assert_eq!(
        states
            .iter()
            .map(ResourceState::resource)
            .collect::<Vec<_>>(),
        [Resource::Projects, Resource::Tasks]
    );
    for state in &states {
        assert_eq!(state.connection_id(), first.id());
        assert_never_fetched(state);
    }
    assert_eq!(state(&store, first.id(), Resource::Tasks).await, states[1]);

    store
        .update_connection_name(second.id(), "Renamed")
        .await
        .unwrap();
    let renamed = store.get_connection(second.id()).await.unwrap().unwrap();
    assert_eq!(renamed.display_name(), "Renamed");
    assert_eq!(renamed.created_at(), second.created_at());
    assert!(renamed.updated_at() >= second.updated_at());
    assert_eq!(
        store.get_connection(first.id()).await,
        Ok(Some(first.clone()))
    );

    store.delete_connection(third.id()).await.unwrap();
    assert_eq!(store.get_connection(third.id()).await, Ok(None));
    assert_eq!(store.list_connections().await.unwrap().len(), 2);
    assert_eq!(count(&admin, "resource_states", third.id()).await, 0);

    // Every operation on a connection that does not exist.
    let missing = ConnectionId::generate();
    let project_id = TodoistProjectId::new("p".into()).unwrap();
    let task_id = TodoistTaskId::new("t".into()).unwrap();
    assert_eq!(store.get_connection(missing).await, Ok(None));
    assert_eq!(
        store.update_connection_name(missing, "x").await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.delete_connection(missing).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.get_resource_state(missing, Resource::Tasks).await,
        Ok(None)
    );
    assert_eq!(
        store.list_resource_states(missing).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.record_refresh_attempt(missing, Resource::Tasks).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store
            .record_refresh_failure(missing, Resource::Projects, "code", "message")
            .await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.replace_todoist_projects(missing, &[]).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.replace_todoist_tasks(missing, &[]).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.get_todoist_project(missing, &project_id).await,
        Ok(None)
    );
    assert_eq!(store.get_todoist_task(missing, &task_id).await, Ok(None));
    assert_eq!(
        store.list_todoist_projects(missing).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.list_todoist_tasks(missing).await,
        Err(StoreError::NotFound)
    );
    assert_eq!(count(&admin, "resource_states", missing).await, 0);
}

#[tokio::test]
async fn registration_is_atomic() {
    if reexec_without_pg_environment("repository::registration_is_atomic") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    execute(
        &admin,
        "CREATE FUNCTION refuse_state() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.resource = 'tasks' THEN RAISE EXCEPTION 'refused'; END IF; RETURN NEW; END $$; \
         CREATE TRIGGER refuse_state BEFORE INSERT ON resource_states \
         FOR EACH ROW EXECUTE FUNCTION refuse_state()",
    )
    .await;
    let connection = Connection::new(Provider::Todoist, "Personal".into());
    assert_eq!(
        store.create_connection(&connection).await,
        Err(StoreError::Database(StorageError::Failed))
    );
    assert_eq!(store.list_connections().await, Ok(vec![]));
    assert_eq!(
        scalar_i64(&admin, "SELECT count(*) FROM resource_states").await,
        0
    );

    execute(&admin, "DROP TRIGGER refuse_state ON resource_states").await;
    store.create_connection(&connection).await.unwrap();
    assert_eq!(
        store
            .list_resource_states(connection.id())
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn deleting_a_connection_cascades_and_leaves_others_untouched() {
    if reexec_without_pg_environment(
        "repository::deleting_a_connection_cascades_and_leaves_others_untouched",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let doomed = connect(&store, "Doomed").await;
    let kept = connect(&store, "Kept").await;
    // Both connections cache the same external IDs; the key includes the connection.
    for connection in [&doomed, &kept] {
        store
            .replace_todoist_projects(connection.id(), &[project("p1"), project("p2")])
            .await
            .unwrap();
        store
            .replace_todoist_tasks(connection.id(), &tasks("t", 3))
            .await
            .unwrap();
    }
    let kept_projects = store.list_todoist_projects(kept.id()).await.unwrap();
    let kept_tasks = store.list_todoist_tasks(kept.id()).await.unwrap();

    store.delete_connection(doomed.id()).await.unwrap();
    for table in ["resource_states", "todoist_projects", "todoist_tasks"] {
        assert_eq!(count(&admin, table, doomed.id()).await, 0, "{table}");
    }
    assert_eq!(
        store.list_todoist_projects(kept.id()).await,
        Ok(kept_projects)
    );
    assert_eq!(store.list_todoist_tasks(kept.id()).await, Ok(kept_tasks));

    // Replacing one connection's data does not touch the other's.
    let other = connect(&store, "Other").await;
    store
        .replace_todoist_tasks(other.id(), &[task("t00001")])
        .await
        .unwrap();
    assert_eq!(count(&admin, "todoist_tasks", kept.id()).await, 3);
}

#[tokio::test]
async fn resources_are_replaced_independently_and_never_fetched_differs_from_empty() {
    if reexec_without_pg_environment(
        "repository::resources_are_replaced_independently_and_never_fetched_differs_from_empty",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let connection = connect(&store, "Personal").await;
    let id = connection.id();

    let never = store.list_todoist_tasks(id).await.unwrap();
    assert_never_fetched(never.state());
    assert!(never.items().is_empty());

    store.replace_todoist_tasks(id, &[]).await.unwrap();
    let empty = store.list_todoist_tasks(id).await.unwrap();
    assert!(empty.state().last_success_at().is_some());
    assert_eq!(empty.state().last_attempt_at(), None);
    assert!(empty.items().is_empty());

    store
        .replace_todoist_projects(id, &[project("b"), project("a")])
        .await
        .unwrap();
    let projects = store.list_todoist_projects(id).await.unwrap();
    assert_eq!(project_ids(projects.items()), ["a", "b"]);
    assert!(projects.state().last_success_at().is_some());
    // The tasks resource did not change.
    assert_eq!(store.list_todoist_tasks(id).await, Ok(empty.clone()));

    store
        .replace_todoist_tasks(id, &tasks("first", 3))
        .await
        .unwrap();
    store
        .replace_todoist_tasks(id, &[task("second00000")])
        .await
        .unwrap();
    let replaced = store.list_todoist_tasks(id).await.unwrap();
    assert_eq!(task_ids(replaced.items()), ["second00000"]);
    assert!(replaced.state().last_success_at() >= empty.state().last_success_at());
    assert_eq!(store.list_todoist_projects(id).await, Ok(projects));
    assert_eq!(replaced.clone().into_items(), replaced.items().to_vec());
}

#[tokio::test]
async fn duplicate_ids_are_rejected_without_writing() {
    if reexec_without_pg_environment("repository::duplicate_ids_are_rejected_without_writing") {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();
    store
        .replace_todoist_tasks(id, &[task("kept")])
        .await
        .unwrap();
    let before = store.list_todoist_tasks(id).await.unwrap();

    let error = store
        .replace_todoist_tasks(id, &[task("dup-secret"), task("x"), task("dup-secret")])
        .await
        .unwrap_err();
    assert_eq!(
        error,
        StoreError::InvalidInput("duplicate ID in replacement data")
    );
    assert!(!format!("{error} {error:?}").contains("dup-secret"));
    assert_eq!(store.list_todoist_tasks(id).await, Ok(before));

    assert_eq!(
        store
            .replace_todoist_projects(id, &[project("p"), project("p")])
            .await,
        Err(StoreError::InvalidInput("duplicate ID in replacement data"))
    );
    assert_never_fetched(&state(&store, id, Resource::Projects).await);
}

#[tokio::test]
async fn every_field_round_trips_unchanged() {
    if reexec_without_pg_environment("repository::every_field_round_trips_unchanged") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();

    let mut projects = vec![full_project("p-full"), project("p-min")];
    store.replace_todoist_projects(id, &projects).await.unwrap();
    projects.sort_by(|a, b| a.fields().id.cmp(&b.fields().id));
    assert_eq!(
        store.list_todoist_projects(id).await.unwrap().into_items(),
        projects
    );
    for project in &projects {
        assert_eq!(
            store.get_todoist_project(id, &project.fields().id).await,
            Ok(Some(project.clone()))
        );
    }

    let mut tasks = task_variants();
    store.replace_todoist_tasks(id, &tasks).await.unwrap();
    tasks.sort_by(|a, b| a.fields().id.cmp(&b.fields().id));
    assert_eq!(
        store.list_todoist_tasks(id).await.unwrap().into_items(),
        tasks
    );
    for task in &tasks {
        assert_eq!(
            store.get_todoist_task(id, &task.fields().id).await,
            Ok(Some(task.clone()))
        );
    }
    assert_eq!(
        store
            .get_todoist_task(id, &TodoistTaskId::new("absent".into()).unwrap())
            .await,
        Ok(None)
    );

    // The stored values themselves, read as text: microseconds, the three due forms and the
    // label array are kept as given.
    let stored: (String, String, String, String) = sqlx::query_as(
        "SELECT to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS.US'),          to_char(due_local_datetime, 'YYYY-MM-DD HH24:MI:SS.US'), due_kind, labels::text          FROM todoist_tasks WHERE task_id = 'v-floating-lang'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(stored.0, "2026-12-05 23:59:59.999999");
    assert_eq!(stored.1, "2026-12-05 09:30:00.123456");
    assert_eq!(stored.2, "floating");
    // The label spelled NULL is a string, so PostgreSQL quotes it.
    assert_eq!(stored.3, r#"{home,"","a,b","{x}","NULL"}"#);
    let latest: String = sqlx::query_scalar(
        "SELECT to_char(due_local_datetime, 'YYYY-MM-DD HH24:MI:SS.US') FROM todoist_tasks          WHERE task_id = 'v-floating-nolang'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(latest, "262142-12-31 23:59:59.999999");
    let date_form: (Option<String>, String) = sqlx::query_as(
        "SELECT to_char(due_date, 'YYYY-MM-DD BC'), due_kind FROM todoist_tasks \
         WHERE task_id = 'v-date-nolang'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(date_form, (Some("4714-11-24 BC".into()), "date".into()));
    let fixed: (String, String) = sqlx::query_as(
        "SELECT to_char(due_datetime AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS.US'), \
         due_timezone FROM todoist_tasks WHERE task_id = 'v-fixed-lang'",
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(
        fixed,
        ("2026-12-05 00:30:00.654321".into(), "Asia/Tokyo".into())
    );
    // Exactly the stored column of each form is set.
    assert_eq!(
        scalar_i64(
            &admin,
            "SELECT count(*) FROM todoist_tasks WHERE \
             (due_kind = 'date' AND (due_local_datetime IS NOT NULL OR due_datetime IS NOT NULL)) \
             OR (due_kind = 'floating' AND (due_date IS NOT NULL OR due_datetime IS NOT NULL)) \
             OR (due_kind = 'fixed' AND (due_date IS NOT NULL OR due_local_datetime IS NOT NULL))"
        )
        .await,
        0
    );
}

/// Values written by something other than IE are reported as invalid stored data, not as
/// valid domain values and not as database failures. Messages never include the value.
#[tokio::test]
async fn invalid_stored_data_is_reported_without_its_value() {
    if reexec_without_pg_environment(
        "repository::invalid_stored_data_is_reported_without_its_value",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let valid = connect(&store, "Valid").await;
    let id = valid.id();
    let invalid_connections =
        |table: &'static str, reason| StoreError::InvalidStoredData { table, reason };

    // An unknown provider.
    let foreign = Uuid::now_v7();
    sqlx::query("INSERT INTO connections VALUES ($1, 'secret-provider', 'n', now(), now())")
        .bind(foreign)
        .execute(&admin)
        .await
        .unwrap();
    let foreign = ConnectionId::from_uuid(foreign).unwrap();
    let unknown_provider =
        || invalid_connections("connections", Some(DomainError::Unknown("provider")));
    let error = store.get_connection(foreign).await.unwrap_err();
    assert_eq!(error, unknown_provider());
    assert!(!format!("{error} {error:?}").contains("secret-provider"));
    assert_eq!(store.list_connections().await, Err(unknown_provider()));
    assert_eq!(
        store.list_todoist_tasks(foreign).await,
        Err(unknown_provider())
    );
    assert_eq!(
        store.get_resource_state(foreign, Resource::Tasks).await,
        Err(unknown_provider())
    );
    execute(
        &admin,
        "DELETE FROM connections WHERE provider = 'secret-provider'",
    )
    .await;

    // A connection ID that IE would not generate.
    sqlx::query("INSERT INTO connections VALUES ($1, 'todoist', 'n', now(), now())")
        .bind(Uuid::from_u128(0x0123_4567_89ab_4def_8123_4567_89ab_cdef))
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(
        store.list_connections().await,
        Err(invalid_connections(
            "connections",
            Some(DomainError::ConnectionId)
        ))
    );
    execute(&admin, "DELETE FROM connections WHERE display_name = 'n'").await;

    // A timestamp PostgreSQL accepts but the domain cannot hold.
    execute(&admin, "UPDATE connections SET created_at = 'infinity'").await;
    assert_eq!(
        store.get_connection(id).await,
        Err(invalid_connections("connections", None))
    );
    execute(&admin, "UPDATE connections SET created_at = updated_at").await;
    assert_eq!(store.get_connection(id).await, Ok(Some(valid.clone())));

    // An unknown resource name next to the valid ones.
    sqlx::query("INSERT INTO resource_states (connection_id, resource) VALUES ($1, 'secret')")
        .bind(id.as_uuid())
        .execute(&admin)
        .await
        .unwrap();
    let error = store.list_resource_states(id).await.unwrap_err();
    assert!(
        matches!(
            error,
            StoreError::InvalidStoredData {
                table: "resource_states",
                reason: Some(DomainError::Unknown(_))
            }
        ),
        "{error:?}"
    );
    assert!(!format!("{error} {error:?}").contains("secret"));
    execute(
        &admin,
        "DELETE FROM resource_states WHERE resource = 'secret'",
    )
    .await;

    // Cached data without a successful retrieval.
    store.replace_todoist_tasks(id, &[task("t")]).await.unwrap();
    execute(&admin, "UPDATE resource_states SET last_success_at = NULL").await;
    assert_eq!(
        store.list_todoist_tasks(id).await,
        Err(StoreError::InvariantViolation(
            "cached data exists without a successful retrieval"
        ))
    );

    // A missing state row.
    execute(
        &admin,
        "DELETE FROM resource_states WHERE resource = 'projects'",
    )
    .await;
    let missing = || StoreError::InvariantViolation("resource state is missing");
    assert_eq!(store.list_todoist_projects(id).await, Err(missing()));
    assert_eq!(store.list_resource_states(id).await, Err(missing()));
    assert_eq!(
        store.get_resource_state(id, Resource::Projects).await,
        Err(missing())
    );
    assert_eq!(
        store.record_refresh_attempt(id, Resource::Projects).await,
        Err(missing())
    );
    assert_eq!(
        store.replace_todoist_projects(id, &[]).await,
        Err(missing())
    );
    assert_eq!(count(&admin, "todoist_projects", id).await, 0);
}

#[tokio::test]
async fn the_schema_rejects_rows_the_domain_cannot_represent() {
    if reexec_without_pg_environment(
        "repository::the_schema_rejects_rows_the_domain_cannot_represent",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id().as_uuid();
    // A valid task row with the given `column=value` pairs, separated by `;`, overriding or
    // adding columns.
    let task = |assignments: &str| {
        let mut columns: Vec<(String, String)> = [
            ("connection_id", format!("'{id}'")),
            ("task_id", "'t'".into()),
            ("content", "'c'".into()),
            ("description", "''".into()),
            ("priority", "1".into()),
            ("labels", "'{}'".into()),
            ("project_id", "'p'".into()),
            ("child_order", "0".into()),
            ("day_order", "0".into()),
            ("is_collapsed", "false".into()),
            ("user_id", "'u'".into()),
        ]
        .into_iter()
        .map(|(column, value)| (column.to_string(), value))
        .collect();
        for assignment in assignments.split(';').filter(|a| !a.is_empty()) {
            let (column, value) = assignment.split_once('=').unwrap();
            match columns.iter_mut().find(|(name, _)| name == column) {
                Some(entry) => entry.1 = value.into(),
                None => columns.push((column.into(), value.into())),
            }
        }
        let (names, values): (Vec<_>, Vec<_>) = columns.into_iter().unzip();
        format!(
            "INSERT INTO todoist_tasks ({}) VALUES ({})",
            names.join(", "),
            values.join(", ")
        )
    };
    // A valid row is accepted, so each case below fails for its own reason. The default
    // labels are the empty array.
    execute(&admin, sqlx::AssertSqlSafe(task(""))).await;
    execute(&admin, "DELETE FROM todoist_tasks").await;
    // Labels without a NULL element are accepted, a label spelled NULL included.
    execute(
        &admin,
        sqlx::AssertSqlSafe(task(r#"labels='{a,"","NULL"}'"#)),
    )
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, Vec<String>>("SELECT labels FROM todoist_tasks")
            .fetch_one(&admin)
            .await
            .unwrap(),
        ["a", "", "NULL"]
    );
    execute(&admin, "DELETE FROM todoist_tasks").await;

    let check_violations = [
        "task_id=''",
        "project_id=''",
        "section_id=''",
        "parent_id=''",
        "added_by_uid=''",
        "assigned_by_uid=''",
        "responsible_uid=''",
        "priority=0",
        "priority=5",
        // Due: a partial set, the wrong column for a form, and an unknown form.
        "due_kind='date'",
        "due_kind='date';due_is_recurring=false;due_string='s'",
        "due_kind='date';due_is_recurring=false;due_string='s';due_date='2026-12-05';\
         due_datetime='2026-12-05T00:00:00Z'",
        "due_kind='floating';due_is_recurring=false;due_string='s';due_date='2026-12-05'",
        "due_kind='fixed';due_is_recurring=false;due_string='s';\
         due_datetime='2026-12-05T00:00:00Z'",
        "due_kind='fixed';due_is_recurring=false;due_string='s';\
         due_datetime='2026-12-05T00:00:00Z';due_timezone=''",
        "due_kind='weekly';due_is_recurring=false;due_string='s';due_date='2026-12-05'",
        "due_lang='en'",
        "deadline_lang='en'",
        "duration_amount=0;duration_unit='minute'",
        "duration_amount=5;duration_unit='hour'",
        "duration_amount=5",
        "duration_unit='day'",
        // A NULL label, alone or among others. The empty array has none.
        "labels='{NULL}'",
        "labels=ARRAY['a', NULL]",
        "labels=ARRAY[NULL, 'a']::text[]",
    ];
    for case in check_violations {
        assert_eq!(rejected_with(&admin, task(case)).await, "23514", "{case}");
    }
    for case in [
        "content=NULL",
        "priority=NULL",
        "labels=NULL",
        "user_id=NULL",
    ] {
        assert_eq!(rejected_with(&admin, task(case)).await, "23502", "{case}");
    }
    let project = |columns: &str, values: &str| {
        format!(
            "INSERT INTO todoist_projects (connection_id, project_id, name, description, color, \
             child_order, default_order, is_collapsed, is_favorite, is_shared, is_inbox, \
             is_frozen, view_style{columns}) VALUES ('{id}', 'p', 'n', '', 'c', 0, 0, false, \
             false, false, false, false, 'list'{values})"
        )
    };
    execute(&admin, sqlx::AssertSqlSafe(project("", ""))).await;
    execute(&admin, "DELETE FROM todoist_projects").await;
    for column in ["parent_id", "workspace_id", "folder_id"] {
        assert_eq!(
            rejected_with(&admin, project(&format!(", {column}"), ", ''")).await,
            "23514",
            "{column}"
        );
    }
    assert_eq!(
        rejected_with(&admin, project("", "").replace("'p', 'n'", "'', 'n'")).await,
        "23514"
    );
    // Rows of a connection that does not exist.
    let unknown = Uuid::now_v7();
    assert_eq!(
        rejected_with(
            &admin,
            project("", "").replace(&id.to_string(), &unknown.to_string())
        )
        .await,
        "23503"
    );
    assert_eq!(
        rejected_with(&admin, task(&format!("connection_id='{unknown}'"))).await,
        "23503"
    );
    assert_eq!(
        rejected_with(
            &admin,
            format!(
                "INSERT INTO resource_states (connection_id, resource) VALUES ('{unknown}', 'tasks')"
            )
        )
        .await,
        "23503"
    );
}

#[tokio::test]
async fn refresh_states_follow_the_contract() {
    if reexec_without_pg_environment("repository::refresh_states_follow_the_contract") {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();

    store
        .record_refresh_attempt(id, Resource::Tasks)
        .await
        .unwrap();
    let attempted = state(&store, id, Resource::Tasks).await;
    assert!(attempted.last_attempt_at().is_some());
    assert_eq!(attempted.last_success_at(), None);
    assert_eq!(attempted.last_error_code(), None);

    store
        .record_refresh_failure(id, Resource::Tasks, "rate_limited", "it's 'quoted' \\ $1")
        .await
        .unwrap();
    let failed = state(&store, id, Resource::Tasks).await;
    assert_eq!(failed.last_attempt_at(), attempted.last_attempt_at());
    assert_eq!(failed.last_error_code(), Some("rate_limited"));
    assert_eq!(failed.last_error_message(), Some("it's 'quoted' \\ $1"));

    // A new attempt keeps the previous error until a retrieval succeeds.
    store
        .record_refresh_attempt(id, Resource::Tasks)
        .await
        .unwrap();
    let retried = state(&store, id, Resource::Tasks).await;
    assert!(retried.last_attempt_at() >= failed.last_attempt_at());
    assert_eq!(retried.last_error_code(), Some("rate_limited"));

    store
        .replace_todoist_tasks(id, &tasks("t", 2))
        .await
        .unwrap();
    let succeeded = state(&store, id, Resource::Tasks).await;
    assert_eq!(succeeded.last_attempt_at(), retried.last_attempt_at());
    assert!(succeeded.last_success_at() >= retried.last_attempt_at());
    assert_eq!(succeeded.last_error_code(), None);
    assert_eq!(succeeded.last_error_message(), None);

    // A later failure keeps the last successful data and its success time.
    store
        .record_refresh_failure(id, Resource::Tasks, "unavailable", "")
        .await
        .unwrap();
    let snapshot = store.list_todoist_tasks(id).await.unwrap();
    assert_eq!(task_ids(snapshot.items()), ["t00000", "t00001"]);
    assert_eq!(
        snapshot.state().last_success_at(),
        succeeded.last_success_at()
    );
    assert_eq!(snapshot.state().last_error_code(), Some("unavailable"));
    assert_eq!(snapshot.state().last_error_message(), Some(""));

    // The other resource is untouched throughout.
    assert_never_fetched(&state(&store, id, Resource::Projects).await);
}

#[tokio::test]
async fn a_failure_in_a_later_chunk_keeps_the_previous_data() {
    if reexec_without_pg_environment(
        "repository::a_failure_in_a_later_chunk_keeps_the_previous_data",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();
    store
        .replace_todoist_tasks(id, &tasks("old", 10))
        .await
        .unwrap();
    let before = store.list_todoist_tasks(id).await.unwrap();

    execute(
        &admin,
        "CREATE SEQUENCE insert_attempts; \
         CREATE FUNCTION refuse_task() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('insert_attempts'); \
         IF NEW.task_id = 'big02100' THEN RAISE EXCEPTION 'refused'; END IF; RETURN NEW; END $$; \
         CREATE TRIGGER refuse_task BEFORE INSERT ON todoist_tasks \
         FOR EACH ROW EXECUTE FUNCTION refuse_task()",
    )
    .await;
    let large = tasks("big", 2_500);
    assert_eq!(
        store.replace_todoist_tasks(id, &large).await,
        Err(StoreError::Database(StorageError::Failed))
    );
    // Two full chunks of 1,000 rows and 101 rows of the third were inserted, then rolled back.
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM insert_attempts").await,
        2_101
    );
    assert_eq!(store.list_todoist_tasks(id).await, Ok(before));

    execute(&admin, "DROP TRIGGER refuse_task ON todoist_tasks").await;
    store.replace_todoist_tasks(id, &large).await.unwrap();
    let after = store.list_todoist_tasks(id).await.unwrap();
    assert_eq!(after.items(), large.as_slice());
    assert_eq!(count(&admin, "todoist_tasks", id).await, 2_500);
}

#[tokio::test]
async fn a_rejected_commit_changes_nothing_and_is_not_retried() {
    if reexec_without_pg_environment(
        "repository::a_rejected_commit_changes_nothing_and_is_not_retried",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();
    store
        .replace_todoist_projects(id, &[project("kept")])
        .await
        .unwrap();
    let before = store.list_todoist_projects(id).await.unwrap();
    execute(
        &admin,
        "CREATE SEQUENCE commit_attempts; \
         CREATE FUNCTION reject_commit() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('commit_attempts'); RAISE EXCEPTION 'rejected at commit'; END $$; \
         CREATE CONSTRAINT TRIGGER reject_commit AFTER INSERT ON todoist_projects \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.project_id = 'reject') \
         EXECUTE FUNCTION reject_commit()",
    )
    .await;

    assert_eq!(
        store
            .replace_todoist_projects(id, &[project("reject")])
            .await,
        Err(StoreError::CommitRejected)
    );
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM commit_attempts").await,
        1
    );
    assert_eq!(store.list_todoist_projects(id).await, Ok(before));
    // The session survived the rejection and the pool keeps working.
    store
        .replace_todoist_projects(id, &[project("next")])
        .await
        .unwrap();
}

/// The store's COMMIT waits for a standby that never connects and its backend is terminated:
/// PostgreSQL has committed locally, and the store reports the outcome as unknown.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unconfirmed_commit_is_unknown_and_is_not_retried() {
    if reexec_without_pg_environment(
        "repository::an_unconfirmed_commit_is_unknown_and_is_not_retried",
    ) {
        return;
    }
    let mut db = Cluster::start_new();
    let admin = admin_pool(&db).await;
    // `ie migrate` refuses synchronous standbys, so the schema is created before they are
    // configured. The Repository has no such restriction.
    storage::migration::migrate(&db.config(PASSWORD), storage::migration::embedded())
        .await
        .unwrap();
    let admin = configure_unreachable_standby(&mut db, admin).await;
    let store =
        PostgresStore::new(storage::connect(&db.config(PASSWORD), 4).await.unwrap()).unwrap();
    let id = connect(&store, "Personal").await.id();
    // Only the transaction that writes this project waits for the standby.
    execute(
        &admin,
        "CREATE SEQUENCE sync_writes; \
         CREATE FUNCTION require_standby() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('sync_writes'); \
         PERFORM set_config('synchronous_commit', 'on', true); RETURN NEW; END $$; \
         CREATE TRIGGER require_standby AFTER INSERT ON todoist_projects \
         FOR EACH ROW WHEN (NEW.project_id = 'sync') EXECUTE FUNCTION require_standby()",
    )
    .await;

    let writer = store.clone();
    let write = tokio::spawn(async move {
        writer
            .replace_todoist_projects(id, &[project("sync")])
            .await
    });
    let pid = commit_waiting_for_standby(&admin).await;
    terminate(&admin, pid).await;
    assert_eq!(write.await.unwrap(), Err(StoreError::CommitOutcomeUnknown));

    // The change was in fact committed. It was sent once and no failure state was written.
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM sync_writes").await,
        1
    );
    let snapshot = store.list_todoist_projects(id).await.unwrap();
    assert_eq!(project_ids(snapshot.items()), ["sync"]);
    assert!(snapshot.state().last_success_at().is_some());
    assert_eq!(snapshot.state().last_error_code(), None);
    // The pool replaced the terminated connection.
    store
        .record_refresh_attempt(id, Resource::Projects)
        .await
        .unwrap();
}

/// A store whose pool has one connection, so that reuse of the connection is observable.
async fn single_connection_store(db: &Cluster) -> (PostgresStore, PgPool, PgPool) {
    let (_, admin) = migrated(db).await;
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    (PostgresStore::new(pool.clone()).unwrap(), pool, admin)
}

async fn backend_pid(pool: &PgPool) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Counts the project rows written, across rollbacks.
async fn count_project_writes(admin: &PgPool) {
    execute(
        admin,
        "CREATE SEQUENCE project_writes; \
         CREATE FUNCTION count_project_write() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('project_writes'); RETURN NEW; END $$; \
         CREATE TRIGGER count_project_write AFTER INSERT ON todoist_projects \
         FOR EACH ROW EXECUTE FUNCTION count_project_write()",
    )
    .await;
}

/// The test proxy replaces the store's `COMMIT` response with an `ERROR` after PostgreSQL
/// committed. The store asks PostgreSQL on the same connection, reports the write as applied,
/// writes nothing else, and leaves the connection idle and usable.
#[tokio::test]
async fn an_error_for_a_committed_write_reports_it_as_applied() {
    if reexec_without_pg_environment(
        "repository::an_error_for_a_committed_write_reports_it_as_applied",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, admin) = single_connection_store(&db).await;
    let id = connect(&store, "Personal").await.id();
    count_project_writes(&admin).await;
    let pid = backend_pid(&pool).await;
    db.proxy.inject_commit_fault(CommitFault::Error);

    assert_eq!(
        store
            .replace_todoist_projects(id, &[project("applied")])
            .await,
        Err(StoreError::CommitAppliedWithError)
    );
    assert!(!db.proxy.commit_fault_pending());
    // Applied once, with its success state, and no failure state written over it.
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM project_writes").await,
        1
    );
    let snapshot = store.list_todoist_projects(id).await.unwrap();
    assert_eq!(project_ids(snapshot.items()), ["applied"]);
    assert!(snapshot.state().last_success_at().is_some());
    assert_eq!(snapshot.state().last_error_code(), None);
    // The same connection is back in the pool, outside any transaction.
    assert_eq!(backend_pid(&pool).await, pid);
    let state = poll("the connection to return to the pool", || async {
        let state: String = sqlx::query_scalar("SELECT state FROM pg_stat_activity WHERE pid = $1")
            .bind(pid)
            .fetch_one(&admin)
            .await
            .unwrap();
        (state != "active").then_some(state)
    })
    .await;
    assert_eq!(state, "idle");
    store
        .replace_todoist_projects(id, &[project("next")])
        .await
        .unwrap();
    assert_eq!(backend_pid(&pool).await, pid);
}

/// The `COMMIT` response is an `ERROR` and the connection closes before the status query is
/// answered. PostgreSQL had committed, but the store cannot know: the outcome is unknown, the
/// write is not retried and the connection is not reused.
#[tokio::test]
async fn a_failed_status_query_leaves_a_committed_write_unknown() {
    if reexec_without_pg_environment(
        "repository::a_failed_status_query_leaves_a_committed_write_unknown",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, admin) = single_connection_store(&db).await;
    let id = connect(&store, "Personal").await.id();
    count_project_writes(&admin).await;
    let pid = backend_pid(&pool).await;
    db.proxy.inject_commit_fault(CommitFault::ErrorThenClose);

    assert_eq!(
        store
            .replace_todoist_projects(id, &[project("applied")])
            .await,
        Err(StoreError::CommitOutcomeUnknown)
    );
    assert!(!db.proxy.commit_fault_pending());
    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM project_writes").await,
        1
    );
    let snapshot = store.list_todoist_projects(id).await.unwrap();
    assert_eq!(project_ids(snapshot.items()), ["applied"]);
    assert_eq!(snapshot.state().last_error_code(), None);
    assert_ne!(backend_pid(&pool).await, pid);
}

/// The store's backend is terminated while a deferred trigger runs inside `COMMIT`, before the
/// commit record. PostgreSQL rolls the write back, but the store cannot ask on the ended
/// session, so the outcome is unknown. Nothing is retried or written over the previous state.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_lost_before_the_commit_record_is_unknown() {
    if reexec_without_pg_environment(
        "repository::a_session_lost_before_the_commit_record_is_unknown",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();
    store
        .replace_todoist_projects(id, &[project("kept")])
        .await
        .unwrap();
    let before = store.list_todoist_projects(id).await.unwrap();
    execute(
        &admin,
        "CREATE SEQUENCE commit_attempts; \
         CREATE FUNCTION wait_at_commit() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM nextval('commit_attempts'); PERFORM pg_advisory_xact_lock_shared(4242); \
         RETURN NULL; END $$; \
         CREATE CONSTRAINT TRIGGER wait_at_commit AFTER INSERT ON todoist_projects \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.project_id = 'lost') \
         EXECUTE FUNCTION wait_at_commit()",
    )
    .await;
    let gate = Gate::close(&db, GATE).await;
    let writer = store.clone();
    let write = tokio::spawn(async move {
        writer
            .replace_todoist_projects(id, &[project("lost")])
            .await
    });
    let pid = advisory_waiter(&admin, "COMMIT").await;
    terminate(&admin, pid).await;
    assert_eq!(write.await.unwrap(), Err(StoreError::CommitOutcomeUnknown));
    gate.open().await;

    assert_eq!(
        scalar_i64(&admin, "SELECT last_value FROM commit_attempts").await,
        1
    );
    assert_eq!(store.list_todoist_projects(id).await, Ok(before));
    store
        .replace_todoist_projects(id, &[project("next")])
        .await
        .unwrap();
}

/// The project rows written so far, across rollbacks (see [`count_project_writes`]).
async fn project_writes(admin: &PgPool) -> i64 {
    scalar_i64(
        admin,
        "SELECT CASE WHEN is_called THEN last_value ELSE 0 END FROM project_writes",
    )
    .await
}

/// What a sent COMMIT did is decided by PostgreSQL's final status of the transaction, asked
/// once on the same connection, and only a connection whose outcome is settled goes back to the
/// pool. The pool has one connection, so reuse shows in the backend PID. Cases from the test
/// proxy:
///
/// - a plain write: SQLx's success and `committed`;
/// - COMMIT replaced with ROLLBACK: SQLx's success, but `aborted`, so the write is rejected;
/// - the COMMIT response or the COMMIT request is lost: unknown, applied or not;
/// - the status query is lost after a successful COMMIT: unknown, though applied.
#[tokio::test]
async fn commit_outcomes_follow_the_final_status() {
    if reexec_without_pg_environment("repository::commit_outcomes_follow_the_final_status") {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, admin) = single_connection_store(&db).await;
    let id = connect(&store, "Personal").await.id();
    count_project_writes(&admin).await;
    let unknown = || Err(StoreError::CommitOutcomeUnknown);
    let cases = [
        ("committed", None, None, Ok(()), true, true, 1),
        (
            "rollback_tag",
            None,
            Some(("COMMIT", StatementFault::Rollback)),
            Err(StoreError::CommitRejected),
            false,
            true,
            1,
        ),
        (
            "response_lost_after_commit",
            Some(CommitFault::Close),
            None,
            unknown(),
            true,
            false,
            0,
        ),
        (
            "request_lost_before_commit",
            None,
            Some(("COMMIT", StatementFault::Close)),
            unknown(),
            false,
            false,
            0,
        ),
        (
            "status_query_lost",
            None,
            Some((STATUS_QUERY, StatementFault::Close)),
            unknown(),
            true,
            false,
            1,
        ),
    ];
    for (name, commit_fault, statement_fault, expected, applied, reused, status_queries) in cases {
        let before = store.list_todoist_projects(id).await.unwrap();
        let pid = backend_pid(&pool).await;
        if let Some(fault) = commit_fault {
            db.proxy.inject_commit_fault(fault);
        }
        if let Some((prefix, fault)) = statement_fault {
            db.proxy.inject_statement_fault(prefix, fault);
        }
        let (commits, statuses, writes) = (
            db.proxy.executed("COMMIT"),
            db.proxy.executed(STATUS_QUERY),
            project_writes(&admin).await,
        );
        assert_eq!(
            store.replace_todoist_projects(id, &[project(name)]).await,
            expected,
            "{name}"
        );
        assert!(!db.proxy.commit_fault_pending(), "{name}");
        assert!(!db.proxy.statement_fault_pending(), "{name}");
        // Sent once, and PostgreSQL asked at most once: nothing was retried.
        assert_eq!(db.proxy.executed("COMMIT") - commits, 1, "{name}");
        assert_eq!(
            db.proxy.executed(STATUS_QUERY) - statuses,
            status_queries,
            "{name}"
        );
        assert_eq!(project_writes(&admin).await - writes, 1, "{name}");
        let after = store.list_todoist_projects(id).await.unwrap();
        if applied {
            assert_eq!(project_ids(after.items()), [name], "{name}");
            assert!(after.state().last_success_at().is_some(), "{name}");
            assert_eq!(after.state().last_error_code(), None, "{name}");
        } else {
            assert_eq!(after, before, "{name}");
        }
        assert_eq!(backend_pid(&pool).await == pid, reused, "{name}");
    }
}

/// The answer to the status query after COMMIT is held by the test proxy (PostgreSQL ran the
/// query and answered). The store waits at most 5 seconds for it, after a successful COMMIT
/// and after an `ERROR` for a committed one, then reports the outcome as unknown and closes the
/// connection instead of returning it: a pool of one serves the next call on a new connection
/// at once. The write was committed once; no failure state was written over it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_status_query_is_unknown_within_its_deadline() {
    if reexec_without_pg_environment(
        "repository::a_stalled_status_query_is_unknown_within_its_deadline",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, admin) = single_connection_store(&db).await;
    let id = connect(&store, "Personal").await.id();
    count_project_writes(&admin).await;
    for (name, commit_fault) in [
        ("stalled_after_success", None),
        ("stalled_after_error", Some(CommitFault::Error)),
    ] {
        let pid = backend_pid(&pool).await;
        if let Some(fault) = commit_fault {
            db.proxy.inject_commit_fault(fault);
        }
        db.proxy
            .inject_statement_fault(STATUS_QUERY, StatementFault::StallResponses);
        let (holds, statuses, writes) = (
            db.proxy.holds(),
            db.proxy.executed(STATUS_QUERY),
            project_writes(&admin).await,
        );
        let started = Instant::now();
        assert_eq!(
            store.replace_todoist_projects(id, &[project(name)]).await,
            Err(StoreError::CommitOutcomeUnknown),
            "{name}"
        );
        let elapsed = started.elapsed();
        assert_eq!(db.proxy.holds() - holds, 1, "{name}");
        assert_eq!(db.proxy.executed(STATUS_QUERY) - statuses, 1, "{name}");
        assert!(
            (Duration::from_secs(5)..Duration::from_secs(6)).contains(&elapsed),
            "{name}: {elapsed:?}"
        );
        eprintln!("{name}: unknown after {elapsed:?}");

        let snapshot = timeout(Duration::from_secs(2), store.list_todoist_projects(id))
            .await
            .expect("the pool's only connection was not released")
            .unwrap();
        assert_eq!(project_ids(snapshot.items()), [name], "{name}");
        assert!(snapshot.state().last_success_at().is_some(), "{name}");
        assert_eq!(snapshot.state().last_error_code(), None, "{name}");
        assert_eq!(project_writes(&admin).await - writes, 1, "{name}");
        assert_ne!(backend_pid(&pool).await, pid, "{name}");
        db.proxy.resume_responses();
    }
}

/// The write's future is dropped while it waits for the answer to COMMIT, or to the status
/// query after it (each answer held by the test proxy after PostgreSQL sent it). The outcome is
/// not settled, so the connection is closed instead of returned to the pool: a pool of one
/// serves the next call on a new connection at once. PostgreSQL had committed; nothing was
/// written over the write.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_write_never_returns_its_connection_to_the_pool() {
    if reexec_without_pg_environment(
        "repository::a_cancelled_write_never_returns_its_connection_to_the_pool",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, admin) = single_connection_store(&db).await;
    let id = connect(&store, "Personal").await.id();
    count_project_writes(&admin).await;
    for (name, prefix) in [
        ("cancelled_in_commit", "COMMIT"),
        ("cancelled_in_status_query", STATUS_QUERY),
    ] {
        let pid = backend_pid(&pool).await;
        let (holds, writes) = (db.proxy.holds(), project_writes(&admin).await);
        db.proxy
            .inject_statement_fault(prefix, StatementFault::StallResponses);
        let writer = store.clone();
        let write =
            tokio::spawn(
                async move { writer.replace_todoist_projects(id, &[project(name)]).await },
            );
        // The statement reached PostgreSQL, which answered; the answer is held.
        poll("the held answer", || async {
            (db.proxy.holds() > holds).then_some(())
        })
        .await;
        write.abort();
        assert!(write.await.unwrap_err().is_cancelled(), "{name}");

        let snapshot = timeout(Duration::from_secs(2), store.list_todoist_projects(id))
            .await
            .expect("the pool's only connection was not released")
            .unwrap();
        assert_eq!(project_ids(snapshot.items()), [name], "{name}");
        assert!(snapshot.state().last_success_at().is_some(), "{name}");
        assert_eq!(snapshot.state().last_error_code(), None, "{name}");
        assert_eq!(project_writes(&admin).await - writes, 1, "{name}");
        assert_ne!(backend_pid(&pool).await, pid, "{name}");
        db.proxy.resume_responses();
    }
    // A settled connection is reused.
    let pid = backend_pid(&pool).await;
    store
        .replace_todoist_projects(id, &[project("settled")])
        .await
        .unwrap();
    assert_eq!(backend_pid(&pool).await, pid);
}

#[tokio::test]
async fn a_stopped_database_is_a_database_error_and_the_store_recovers() {
    if reexec_without_pg_environment(
        "repository::a_stopped_database_is_a_database_error_and_the_store_recovers",
    ) {
        return;
    }
    let mut db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let id = connect(&store, "Personal").await.id();
    admin.close().await;

    db.stop();
    for result in [
        store.list_connections().await.map(|_| ()),
        store.replace_todoist_tasks(id, &[task("t")]).await,
        store.list_todoist_tasks(id).await.map(|_| ()),
    ] {
        let error = result.unwrap_err();
        assert!(matches!(error, StoreError::Database(_)), "{error:?}");
        assert!(!format!("{error} {error:?}").contains(PASSWORD));
    }

    db.start();
    store.replace_todoist_tasks(id, &[task("t")]).await.unwrap();
    assert_eq!(
        task_ids(store.list_todoist_tasks(id).await.unwrap().items()),
        ["t"]
    );
}
