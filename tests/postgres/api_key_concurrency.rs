//! Lock order and snapshots of API key operations under concurrency. Each test stops a backend
//! at a known point with an advisory-lock gate, observes the waits in `pg_stat_activity` and
//! `pg_blocking_pids`, then opens the gate; no test depends on timing alone.

use integration_engine::{
    domain::{AccessDenied, ConnectionId, ConnectionPermissions, DomainError, Permission},
    security::{ApiKeySecret, PresentedApiKey},
    storage::{AccessError, PostgresStore, Revocation, StoreError},
};
use sqlx::PgPool;

use super::*;
use crate::support::{
    GATE, Gate, READ_GATE, add_connection, advisory_waiter, app_store, authenticated, blocked_by,
    execute, gate_reads_of, is_waiting, issue, migrated, permissions, presented,
};

use Permission::{Read, Refresh};

const WAIT: Duration = Duration::from_secs(10);

/// Inserting a `refresh` permission waits for the gate, holding the grant's locks on the key
/// and the connection. `read` permissions pass.
const GATED_REFRESH_GRANT: &str = "CREATE FUNCTION wait_for_gate() RETURNS trigger \
     LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock_shared(4242); RETURN NEW; END $$; \
     CREATE TRIGGER wait_for_gate BEFORE INSERT ON api_key_permissions \
     FOR EACH ROW WHEN (NEW.permission = 'refresh') EXECUTE FUNCTION wait_for_gate()";

/// Revoking a key waits for the gate after the update, holding the key's row lock.
const GATED_REVOKE: &str = "CREATE FUNCTION wait_for_gate() RETURNS trigger \
     LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock_shared(4242); RETURN NEW; END $$; \
     CREATE TRIGGER wait_for_gate AFTER UPDATE ON api_keys \
     FOR EACH ROW EXECUTE FUNCTION wait_for_gate()";

fn entry(connection_id: ConnectionId, list: &[Permission]) -> ConnectionPermissions {
    ConnectionPermissions {
        connection_id,
        permissions: permissions(list),
    }
}

fn spawn_grant(
    store: &PostgresStore,
    key: &ApiKeySecret,
    connection: ConnectionId,
    list: &[Permission],
) -> tokio::task::JoinHandle<Result<(), StoreError>> {
    let store = store.clone();
    let id = key.id();
    let list = permissions(list);
    tokio::spawn(async move { store.grant_api_key_permissions(id, connection, &list).await })
}

fn spawn_revoke(
    store: &PostgresStore,
    key: &ApiKeySecret,
) -> tokio::task::JoinHandle<Result<Revocation, StoreError>> {
    let store = store.clone();
    let id = key.id();
    tokio::spawn(async move { store.revoke_api_key(id).await })
}

/// A grant of `refresh` stopped at the gate, with its backend PID.
async fn gated_grant(
    store: &PostgresStore,
    admin: &PgPool,
    key: &ApiKeySecret,
    connection: ConnectionId,
) -> (i32, tokio::task::JoinHandle<Result<(), StoreError>>) {
    let grant = spawn_grant(store, key, connection, &[Refresh]);
    let pid = advisory_waiter(admin, "%INSERT INTO api_key_permissions%").await;
    (pid, grant)
}

async fn assert_waits_for_key(admin: &PgPool, blocker: i32) {
    let (_, query) = blocked_by(admin, blocker).await;
    assert!(
        query.contains("FROM api_keys") && query.contains("FOR UPDATE"),
        "{query}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grants_to_one_key_are_serialized_and_merge() {
    if reexec_without_pg_environment(
        "api_key_concurrency::grants_to_one_key_are_serialized_and_merge",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    execute(&admin, GATED_REFRESH_GRANT).await;
    let gate = Gate::close(&db, GATE).await;
    let (first, first_grant) = gated_grant(&store, &admin, &key, connection).await;

    let second_grant = spawn_grant(&store, &key, connection, &[Read, Refresh]);
    assert_waits_for_key(&admin, first).await;
    gate.open().await;
    assert_eq!(first_grant.await.unwrap(), Ok(()));
    assert_eq!(second_grant.await.unwrap(), Ok(()));
    assert_eq!(
        store.list_api_key_permissions(key.id()).await,
        Ok(vec![entry(connection, &[Read, Refresh])])
    );
}

/// A grant that holds the key's lock commits before the revocation that waits for it. A
/// revocation that holds the lock first makes the waiting grant fail: no permission is added
/// after a revocation.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grants_and_revocations_follow_their_commit_order() {
    if reexec_without_pg_environment(
        "api_key_concurrency::grants_and_revocations_follow_their_commit_order",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;

    // The grant first.
    let key = issue(&store, "granted first", None).await;
    execute(&admin, GATED_REFRESH_GRANT).await;
    let gate = Gate::close(&db, GATE).await;
    let (granting, grant) = gated_grant(&store, &admin, &key, connection).await;
    let revoke = spawn_revoke(&store, &key);
    assert_waits_for_key(&admin, granting).await;
    gate.open().await;
    assert_eq!(grant.await.unwrap(), Ok(()));
    assert!(matches!(revoke.await.unwrap(), Ok(Revocation::Revoked(_))));
    assert_eq!(
        store.list_api_key_permissions(key.id()).await,
        Ok(vec![entry(connection, &[Refresh])])
    );
    execute(&admin, "DROP FUNCTION wait_for_gate() CASCADE").await;

    // The revocation first.
    let key = issue(&store, "revoked first", None).await;
    execute(&admin, GATED_REVOKE).await;
    let gate = Gate::close(&db, GATE).await;
    let revoke = spawn_revoke(&store, &key);
    let revoking = advisory_waiter(&admin, "%UPDATE api_keys%").await;
    let grant = spawn_grant(&store, &key, connection, &[Read]);
    assert_waits_for_key(&admin, revoking).await;
    gate.open().await;
    assert!(matches!(revoke.await.unwrap(), Ok(Revocation::Revoked(_))));
    assert_eq!(grant.await.unwrap(), Err(StoreError::ApiKeyInactive));
    assert_eq!(store.list_api_key_permissions(key.id()).await, Ok(vec![]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removal_waiting_for_a_grant_sees_its_permission() {
    if reexec_without_pg_environment(
        "api_key_concurrency::a_removal_waiting_for_a_grant_sees_its_permission",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    execute(&admin, GATED_REFRESH_GRANT).await;
    let gate = Gate::close(&db, GATE).await;
    let (granting, grant) = gated_grant(&store, &admin, &key, connection).await;
    let remover = store.clone();
    let id = key.id();
    let ungrant = tokio::spawn(async move {
        remover
            .ungrant_api_key_permission(id, connection, Refresh)
            .await
    });
    assert_waits_for_key(&admin, granting).await;
    gate.open().await;
    assert_eq!(grant.await.unwrap(), Ok(()));
    assert_eq!(ungrant.await.unwrap(), Ok(true));
    assert_eq!(
        store.list_api_key_permissions(key.id()).await,
        Ok(vec![entry(connection, &[Read])])
    );
}

/// Two revocations of one key: the second waits and keeps the first revocation time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_revocations_keep_the_first_time() {
    if reexec_without_pg_environment(
        "api_key_concurrency::concurrent_revocations_keep_the_first_time",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let key = issue(&store, "client", None).await;
    execute(&admin, GATED_REVOKE).await;
    let gate = Gate::close(&db, GATE).await;
    let first = spawn_revoke(&store, &key);
    let revoking = advisory_waiter(&admin, "%UPDATE api_keys%").await;
    let second = spawn_revoke(&store, &key);
    assert_waits_for_key(&admin, revoking).await;
    gate.open().await;
    let Ok(Revocation::Revoked(at)) = first.await.unwrap() else {
        panic!("the first revocation did not revoke");
    };
    assert_eq!(second.await.unwrap(), Ok(Revocation::AlreadyRevoked(at)));
    let keys = store.list_api_keys().await.unwrap();
    assert_eq!(keys[0].revoked_at(), Some(at));
}

/// A grant and the deletion of its connection, in both orders: the grant waits for a running
/// deletion and finds no connection; a deletion waits for a running grant and removes its
/// permission.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grants_and_connection_deletions_follow_their_commit_order() {
    if reexec_without_pg_environment(
        "api_key_concurrency::grants_and_connection_deletions_follow_their_commit_order",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let key = issue(&store, "client", None).await;

    // The deletion first. It stops after deleting the row, holding its lock until it commits.
    let doomed = add_connection(&store, "gate-doomed").await;
    execute(
        &admin,
        "CREATE FUNCTION wait_for_delete_gate() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM pg_advisory_xact_lock_shared(4242); RETURN OLD; END $$; \
         CREATE TRIGGER wait_for_delete_gate AFTER DELETE ON connections \
         FOR EACH ROW WHEN (OLD.display_name LIKE 'gate-%') \
         EXECUTE FUNCTION wait_for_delete_gate()",
    )
    .await;
    let gate = Gate::close(&db, GATE).await;
    let deleter = store.clone();
    let delete = tokio::spawn(async move { deleter.delete_connection(doomed).await });
    let deleting = advisory_waiter(&admin, "%DELETE FROM connections%").await;
    let grant = spawn_grant(&store, &key, doomed, &[Read]);
    let (_, query) = blocked_by(&admin, deleting).await;
    assert!(
        query.contains("FROM connections") && query.contains("FOR KEY SHARE"),
        "{query}"
    );
    gate.open().await;
    assert_eq!(delete.await.unwrap(), Ok(()));
    assert_eq!(grant.await.unwrap(), Err(StoreError::NotFound));
    assert_eq!(store.list_api_key_permissions(key.id()).await, Ok(vec![]));

    // The grant first.
    let connection = add_connection(&store, "Personal").await;
    execute(&admin, GATED_REFRESH_GRANT).await;
    let gate = Gate::close(&db, GATE).await;
    let (granting, grant) = gated_grant(&store, &admin, &key, connection).await;
    let deleter = store.clone();
    let delete = tokio::spawn(async move { deleter.delete_connection(connection).await });
    let (_, query) = blocked_by(&admin, granting).await;
    assert!(query.contains("DELETE FROM connections"), "{query}");
    gate.open().await;
    assert_eq!(grant.await.unwrap(), Ok(()));
    assert_eq!(delete.await.unwrap(), Ok(()));
    assert_eq!(store.list_api_key_permissions(key.id()).await, Ok(vec![]));
}

/// Writes to different keys share only the connection's lock: while a grant to one key is
/// stopped inside its transaction, other keys are granted, revoked and lose permissions on the
/// same connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writes_to_different_keys_run_in_parallel() {
    if reexec_without_pg_environment(
        "api_key_concurrency::writes_to_different_keys_run_in_parallel",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let gated = issue(&store, "gated", None).await;
    let other = issue(&store, "other", None).await;
    let third = issue(&store, "third", None).await;
    execute(&admin, GATED_REFRESH_GRANT).await;
    let gate = Gate::close(&db, GATE).await;
    let (granting, grant) = gated_grant(&store, &admin, &gated, connection).await;

    timeout(WAIT, async {
        store
            .grant_api_key_permissions(other.id(), connection, &permissions(&[Read]))
            .await
            .unwrap();
        store
            .ungrant_api_key_permission(other.id(), connection, Read)
            .await
            .unwrap();
        store
            .grant_api_key_permissions(third.id(), connection, &permissions(&[Read]))
            .await
            .unwrap();
        store.revoke_api_key(third.id()).await.unwrap();
    })
    .await
    .expect("a write to another key waited for the gated grant");
    assert!(is_waiting(&admin, granting).await);
    gate.open().await;
    assert_eq!(grant.await.unwrap(), Ok(()));
    assert_eq!(
        store.list_api_key_permissions(third.id()).await,
        Ok(vec![entry(connection, &[Read])])
    );
}

/// Authentication reads the key in one statement. A revocation that commits while it reads
/// does not change what it saw, but authorization reads the key again and refuses it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authorization_refuses_a_key_revoked_after_authentication() {
    if reexec_without_pg_environment(
        "api_key_concurrency::authorization_refuses_a_key_revoked_after_authentication",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "Personal").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let store = app_store(&db, &admin, 4).await;
    gate_reads_of(&admin, "api_keys").await;
    let gate = Gate::close(&db, READ_GATE).await;

    let reader = store.clone();
    let text = key.expose().to_vec();
    let authenticate = tokio::spawn(async move {
        let presented = PresentedApiKey::parse(&text).unwrap();
        reader.authenticate(&presented).await
    });
    let reading = advisory_waiter(&admin, "%SELECT key_hash%").await;
    timeout(WAIT, owner.revoke_api_key(key.id()))
        .await
        .unwrap()
        .unwrap();
    assert!(is_waiting(&admin, reading).await);
    gate.open().await;
    let subject = authenticate.await.unwrap().unwrap();
    assert_eq!(subject.id(), key.id());

    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Err(AccessError::Denied(AccessDenied::InvalidKey))
    );
    assert_eq!(
        store.authenticate(&presented(&key)).await,
        Err(AccessError::Denied(AccessDenied::InvalidKey))
    );
}

/// Authorization reads the key, its permissions and the connection from one snapshot. It is
/// stopped inside its first statement, which took the snapshot, while the connection is
/// renamed, the permission removed and the key revoked. It still allows the read and returns
/// the connection as of its snapshot: under READ COMMITTED its second statement would see the
/// new name. A check that starts after those commits is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authorization_decides_from_one_snapshot() {
    if reexec_without_pg_environment("api_key_concurrency::authorization_decides_from_one_snapshot")
    {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "before").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let store = app_store(&db, &admin, 4).await;
    let subject = authenticated(&store, &key).await;
    let before = owner.get_connection(connection).await.unwrap().unwrap();
    gate_reads_of(&admin, "api_keys").await;
    let gate = Gate::close(&db, READ_GATE).await;

    let reader = store.clone();
    let authorize = tokio::spawn(async move { reader.authorize_read(&subject, connection).await });
    let reading = advisory_waiter(&admin, "%FROM api_keys k%").await;
    timeout(WAIT, async {
        owner
            .update_connection_name(connection, "after")
            .await
            .unwrap();
        assert_eq!(
            owner
                .ungrant_api_key_permission(key.id(), connection, Read)
                .await,
            Ok(true)
        );
        owner.revoke_api_key(key.id()).await.unwrap();
    })
    .await
    .expect("a write waited for the reader");
    assert!(is_waiting(&admin, reading).await);
    gate.open().await;
    assert_eq!(authorize.await.unwrap(), Ok(before));

    let subject = authenticated(&owner, &issue(&owner, "other", None).await).await;
    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Err(AccessError::Denied(AccessDenied::NotFound))
    );
    assert_eq!(
        store.authenticate(&presented(&key)).await,
        Err(AccessError::Denied(AccessDenied::InvalidKey))
    );
}

/// `permissions` checks the key's times and reads its permissions in one snapshot (R2-N04). It
/// is stopped inside its first statement, which took the snapshot, while a permission is
/// granted and the key's creation time is made one that RFC 3339 cannot show. It still lists
/// the permission the key held, with the times that were sound in its snapshot; a listing that
/// starts after those commits is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn permissions_are_listed_from_one_snapshot() {
    if reexec_without_pg_environment(
        "api_key_concurrency::permissions_are_listed_from_one_snapshot",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "Personal").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let store = app_store(&db, &admin, 4).await;
    gate_reads_of(&admin, "api_keys").await;
    let gate = Gate::close(&db, READ_GATE).await;

    let reader = store.clone();
    let id = key.id();
    let listing = tokio::spawn(async move { reader.list_api_key_permissions(id).await });
    let reading = advisory_waiter(&admin, "%FROM api_keys WHERE api_key_id%").await;
    timeout(WAIT, async {
        owner
            .grant_api_key_permissions(key.id(), connection, &permissions(&[Refresh]))
            .await
            .unwrap();
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET created_at = '10000-01-01 00:00:00+00' \
                 WHERE api_key_id = '{id}'"
            )),
        )
        .await;
    })
    .await
    .expect("a write waited for the reader");
    assert!(is_waiting(&admin, reading).await);
    gate.open().await;
    assert_eq!(listing.await.unwrap(), Ok(vec![entry(connection, &[Read])]));
    assert_eq!(
        store.list_api_key_permissions(id).await,
        Err(StoreError::InvalidStoredData {
            table: "api_keys",
            reason: Some(DomainError::Rfc3339Year("created_at")),
        })
    );
}

/// A permission removed while an authorization waits in its snapshot does not stop that
/// authorization; the next one is refused. A refresh check reads no connection data.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removal_during_authorization_applies_to_the_next_check() {
    if reexec_without_pg_environment(
        "api_key_concurrency::a_removal_during_authorization_applies_to_the_next_check",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "Personal").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    let store = app_store(&db, &admin, 4).await;
    let subject = authenticated(&store, &key).await;
    gate_reads_of(&admin, "api_keys").await;
    let gate = Gate::close(&db, READ_GATE).await;

    let reader = store.clone();
    let authorize =
        tokio::spawn(async move { reader.authorize_refresh(&subject, connection).await });
    let reading = advisory_waiter(&admin, "%FROM api_keys k%").await;
    timeout(
        WAIT,
        owner.ungrant_api_key_permission(key.id(), connection, Refresh),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(is_waiting(&admin, reading).await);
    gate.open().await;
    assert_eq!(authorize.await.unwrap(), Ok(()));
    assert_eq!(
        store.authorize_refresh(&subject, connection).await,
        Err(AccessError::Denied(AccessDenied::Forbidden))
    );
    store.authorize_read(&subject, connection).await.unwrap();
}
