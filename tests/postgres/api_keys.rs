//! API keys and permissions in `PostgresStore` against a real PostgreSQL: the management
//! operations, the schema's constraints, invalid stored data, authentication, authorization,
//! COMMIT outcomes, and the deadline and cancellation of access checks.

use std::{collections::BTreeSet, future::Future, panic::AssertUnwindSafe, pin::Pin};

use chrono::Duration as TimeDelta;
use integration_engine::{
    domain::{
        AccessDenied, ApiKeyMetadata, ConnectionId, ConnectionPermissions, DomainError, Permission,
        time,
    },
    security::{ApiKeySecret, AuthenticatedKey, PresentedApiKey},
    storage::{ACCESS_TIMEOUT, AccessError, PostgresStore, RETURN_TIMEOUT, Revocation, StoreError},
};
use sqlx::PgPool;

use super::*;
use crate::{
    proxy::{CommitFault, StatementFault},
    support::{
        Gate, READ_GATE, add_connection, advisory_waiter, all_idle, app_pool, authenticated,
        execute, gate_reads_of, issue, issue_expired, key_name, key_text, migrated, permissions,
        poll, presented, scalar_i64,
    },
};

use Permission::{Read, Refresh};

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

/// The SQLSTATE PostgreSQL rejects `sql` with.
async fn rejected(pool: &PgPool, sql: String) -> String {
    let error = sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(pool)
        .await
        .unwrap_err();
    error
        .as_database_error()
        .unwrap()
        .code()
        .unwrap()
        .into_owned()
}

async fn rows(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

fn entry(connection_id: ConnectionId, list: &[Permission]) -> ConnectionPermissions {
    ConnectionPermissions {
        connection_id,
        permissions: permissions(list),
    }
}

#[tokio::test]
async fn keys_are_created_listed_and_revoked() {
    if reexec_without_pg_environment("api_keys::keys_are_created_listed_and_revoked") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    assert_eq!(store.list_api_keys().await, Ok(vec![]));

    let expires_at = time::now() + TimeDelta::days(30);
    let first = issue(&store, "CI runner", None).await;
    let second = issue(&store, "  Dashboard 本番 ", Some(expires_at)).await;
    let expired = issue_expired(&store, "CI runner").await;
    let keys = store.list_api_keys().await.unwrap();
    let ids: Vec<_> = keys.iter().map(ApiKeyMetadata::id).collect();
    // The expired key was created two hours ago, so it comes first.
    assert_eq!(ids, [expired.id(), first.id(), second.id()]);
    assert_eq!(keys[2].name().as_str(), "  Dashboard 本番 ");
    assert_eq!(keys[2].expires_at(), Some(expires_at));
    assert_eq!(keys[1].expires_at(), None);
    assert!(keys.iter().all(|key| key.revoked_at().is_none()));

    // Only the SHA-256 of the whole key is stored; no column holds the key or its secret.
    for key in [&first, &second, &expired] {
        let (hash, row): (Vec<u8>, String) = sqlx::query_as(
            "SELECT key_hash, row_to_json(api_keys)::text FROM api_keys WHERE api_key_id = $1",
        )
        .bind(key.id().as_uuid())
        .fetch_one(&admin)
        .await
        .unwrap();
        assert_eq!(hash, key.hash().as_bytes());
        assert!(!row.contains(&key_text(key)[40..]));
    }

    let Revocation::Revoked(revoked_at) = store.revoke_api_key(first.id()).await.unwrap() else {
        panic!("the first revocation changed nothing");
    };
    // A second revocation keeps the first time.
    assert_eq!(
        store.revoke_api_key(first.id()).await,
        Ok(Revocation::AlreadyRevoked(revoked_at))
    );
    assert!(matches!(
        store.revoke_api_key(expired.id()).await,
        Ok(Revocation::Revoked(_))
    ));
    let keys = store.list_api_keys().await.unwrap();
    assert_eq!(keys[1].revoked_at(), Some(revoked_at));
    assert_eq!(keys[2].revoked_at(), None);

    let unknown = ApiKeySecret::generate().unwrap();
    assert_eq!(
        store.revoke_api_key(unknown.id()).await,
        Err(StoreError::ApiKeyNotFound)
    );
    // The same key cannot be stored twice, and metadata must belong to the key.
    let metadata = ApiKeyMetadata::new(first.id(), key_name("again"), None).unwrap();
    assert_eq!(
        store.create_api_key(&first, &metadata).await,
        Err(StoreError::ApiKeyAlreadyExists)
    );
    assert_eq!(
        store.create_api_key(&unknown, &metadata).await,
        Err(StoreError::InvalidInput(
            "the API key and its metadata have different IDs"
        ))
    );
    assert_eq!(rows(&admin, "api_keys").await, 3);
}

#[tokio::test]
async fn permissions_are_granted_removed_and_listed() {
    if reexec_without_pg_environment("api_keys::permissions_are_granted_removed_and_listed") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let first = add_connection(&store, "Personal").await;
    let second = add_connection(&store, "Work").await;
    let (c1, c2) = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    let key = issue(&store, "client", None).await;
    let id = key.id();
    let unknown_key = ApiKeySecret::generate().unwrap().id();
    let unknown_connection = ConnectionId::generate();

    // A new key holds nothing.
    assert_eq!(store.list_api_key_permissions(id).await, Ok(vec![]));
    for (key, connection, key_missing) in [
        (unknown_key, c1, true),
        (unknown_key, unknown_connection, true),
        (id, unknown_connection, false),
    ] {
        let expected = || {
            if key_missing {
                StoreError::ApiKeyNotFound
            } else {
                StoreError::NotFound
            }
        };
        assert_eq!(
            store
                .grant_api_key_permissions(key, connection, &permissions(&[Read]))
                .await,
            Err(expected())
        );
        assert_eq!(
            store
                .ungrant_api_key_permission(key, connection, Read)
                .await,
            Err(expected())
        );
    }
    assert_eq!(
        store.list_api_key_permissions(unknown_key).await,
        Err(StoreError::ApiKeyNotFound)
    );
    assert_eq!(
        store
            .grant_api_key_permissions(id, c1, &BTreeSet::new())
            .await,
        Err(StoreError::InvalidInput("no permission to grant"))
    );
    assert_eq!(rows(&admin, "api_key_permissions").await, 0);

    // Granting what is held changes nothing and succeeds.
    store
        .grant_api_key_permissions(id, c1, &permissions(&[Read]))
        .await
        .unwrap();
    store
        .grant_api_key_permissions(id, c1, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    store
        .grant_api_key_permissions(id, c2, &permissions(&[Read]))
        .await
        .unwrap();
    assert_eq!(
        store.list_api_key_permissions(id).await,
        Ok(vec![entry(c1, &[Read, Refresh]), entry(c2, &[Read])])
    );
    assert_eq!(
        store.ungrant_api_key_permission(id, c1, Refresh).await,
        Ok(true)
    );
    assert_eq!(
        store.ungrant_api_key_permission(id, c1, Refresh).await,
        Ok(false)
    );
    assert_eq!(
        store.ungrant_api_key_permission(id, c2, Refresh).await,
        Ok(false)
    );
    assert_eq!(
        store.list_api_key_permissions(id).await,
        Ok(vec![entry(c1, &[Read]), entry(c2, &[Read])])
    );

    // A revoked key keeps its permissions for inspection, gets no new ones, and can lose them.
    store
        .grant_api_key_permissions(id, c1, &permissions(&[Refresh]))
        .await
        .unwrap();
    store.revoke_api_key(id).await.unwrap();
    assert_eq!(
        store
            .grant_api_key_permissions(id, c2, &permissions(&[Refresh]))
            .await,
        Err(StoreError::ApiKeyInactive)
    );
    assert_eq!(
        store.ungrant_api_key_permission(id, c1, Read).await,
        Ok(true)
    );
    assert_eq!(
        store.list_api_key_permissions(id).await,
        Ok(vec![entry(c1, &[Refresh]), entry(c2, &[Read])])
    );
    let expired = issue_expired(&store, "old").await;
    assert_eq!(
        store
            .grant_api_key_permissions(expired.id(), c1, &permissions(&[Read]))
            .await,
        Err(StoreError::ApiKeyInactive)
    );

    // Deleting a connection removes the permissions on it, and only those.
    store.delete_connection(c2).await.unwrap();
    assert_eq!(
        store.list_api_key_permissions(id).await,
        Ok(vec![entry(c1, &[Refresh])])
    );
}

/// `permissions` lists a key's permissions only when its stored times are sound (R2-N04). They
/// are checked like everywhere else: a creation, expiry or revocation time that RFC 3339
/// cannot show, or an expiry not later than the creation, is invalid stored data, and no
/// permission is returned. Keys with sound times keep their permissions whether active, expired
/// or revoked; a key without permissions has none, and an unknown key is not found.
#[tokio::test]
async fn permissions_are_listed_only_for_keys_with_sound_times() {
    if reexec_without_pg_environment(
        "api_keys::permissions_are_listed_only_for_keys_with_sound_times",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let held = || Ok(vec![entry(connection, &[Read])]);
    let grant = async |key: &ApiKeySecret| {
        store
            .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
            .await
            .unwrap();
    };
    let set = async |key: &ApiKeySecret, times: &str| {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET {times} WHERE api_key_id = '{}'",
                key.id()
            )),
        )
        .await;
    };

    let active = issue(&store, "active", None).await;
    grant(&active).await;
    assert_eq!(store.list_api_key_permissions(active.id()).await, held());
    // Granted while active, then expired, with sound times.
    let expired = issue(&store, "expired", None).await;
    grant(&expired).await;
    set(
        &expired,
        "created_at = now() - interval '2 days', expires_at = now() - interval '1 day'",
    )
    .await;
    assert_eq!(
        store.authenticate(&presented(&expired)).await,
        Err(AccessError::Denied(AccessDenied::InvalidKey))
    );
    assert_eq!(store.list_api_key_permissions(expired.id()).await, held());
    let revoked = issue(&store, "revoked", None).await;
    grant(&revoked).await;
    store.revoke_api_key(revoked.id()).await.unwrap();
    assert_eq!(store.list_api_key_permissions(revoked.id()).await, held());
    let without = issue(&store, "without", None).await;
    assert_eq!(
        store.list_api_key_permissions(without.id()).await,
        Ok(vec![])
    );
    assert_eq!(
        store
            .list_api_key_permissions(ApiKeySecret::generate().unwrap().id())
            .await,
        Err(StoreError::ApiKeyNotFound)
    );

    // Each broken invariant on its own, on the active key; the schema's check of the expiry
    // is dropped so that the stored order can break.
    execute(
        &admin,
        "ALTER TABLE api_keys DROP CONSTRAINT api_keys_check",
    )
    .await;
    for (times, reason) in [
        (
            "created_at = '10000-01-01 00:00:00+00'",
            DomainError::Rfc3339Year("created_at"),
        ),
        (
            "expires_at = '10000-01-01 00:00:00+00'",
            DomainError::Rfc3339Year("expires_at"),
        ),
        (
            "revoked_at = '10000-01-01 00:00:00+00'",
            DomainError::Rfc3339Year("revoked_at"),
        ),
        ("expires_at = created_at", DomainError::ExpiresAt),
        (
            "expires_at = created_at - interval '1 second'",
            DomainError::ExpiresAt,
        ),
    ] {
        set(&active, times).await;
        assert_eq!(
            store.list_api_key_permissions(active.id()).await,
            Err(StoreError::InvalidStoredData {
                table: "api_keys",
                reason: Some(reason),
            }),
            "{times}"
        );
        set(
            &active,
            "created_at = now() - interval '1 day', expires_at = NULL, revoked_at = NULL",
        )
        .await;
        assert_eq!(
            store.list_api_key_permissions(active.id()).await,
            held(),
            "{times}"
        );
    }
}

/// The permissions of one grant are written in one transaction: a failure on one leaves none.
#[tokio::test]
async fn a_grant_of_several_permissions_is_atomic() {
    if reexec_without_pg_environment("api_keys::a_grant_of_several_permissions_is_atomic") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    execute(
        &admin,
        "CREATE FUNCTION reject_refresh() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN RAISE EXCEPTION 'refresh rejected'; END $$; \
         CREATE TRIGGER reject_refresh BEFORE INSERT ON api_key_permissions \
         FOR EACH ROW WHEN (NEW.permission = 'refresh') EXECUTE FUNCTION reject_refresh()",
    )
    .await;
    let error = store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap_err();
    assert!(matches!(error, StoreError::Database(_)), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("refresh rejected"));
    assert_eq!(store.list_api_key_permissions(key.id()).await, Ok(vec![]));
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
}

#[tokio::test]
async fn the_schema_rejects_keys_and_permissions_it_cannot_hold() {
    if reexec_without_pg_environment(
        "api_keys::the_schema_rejects_keys_and_permissions_it_cannot_hold",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    let id = key.id().as_uuid();
    let hash = |byte: u8, len: usize| format!("'\\x{}'::bytea", format!("{byte:02x}").repeat(len));
    let insert = |id: &str, name: &str, key_hash: &str, created: &str, expires: &str| {
        format!(
            "INSERT INTO api_keys (api_key_id, name, key_hash, created_at, expires_at) \
             VALUES ('{id}', '{name}', {key_hash}, {created}, {expires})"
        )
    };
    let fresh = "0190f6a8-4b6e-7c3d-8b1a-000000000001";
    let at = "'2026-12-07T00:00:00Z'";
    let cases = [
        // name: 1 to 100 characters, not blank
        (insert(fresh, "", &hash(1, 32), at, "NULL"), "23514"),
        (insert(fresh, "   ", &hash(1, 32), at, "NULL"), "23514"),
        (
            insert(fresh, &"あ".repeat(101), &hash(1, 32), at, "NULL"),
            "23514",
        ),
        // key_hash: exactly 32 bytes, unique
        (insert(fresh, "n", &hash(1, 31), at, "NULL"), "23514"),
        (insert(fresh, "n", &hash(1, 33), at, "NULL"), "23514"),
        (
            format!(
                "INSERT INTO api_keys (api_key_id, name, key_hash, created_at) \
                 SELECT '{fresh}', 'n', key_hash, created_at FROM api_keys"
            ),
            "23505",
        ),
        // the ID is unique
        (
            insert(&id.to_string(), "n", &hash(1, 32), at, "NULL"),
            "23505",
        ),
        // expires_at is later than created_at
        (insert(fresh, "n", &hash(1, 32), at, at), "23514"),
        (
            insert(
                fresh,
                "n",
                &hash(1, 32),
                at,
                "'2026-12-06T23:59:59.999999Z'",
            ),
            "23514",
        ),
        // NOT NULL columns
        (insert(fresh, "n", "NULL", at, "NULL"), "23502"),
        (insert(fresh, "n", &hash(1, 32), "NULL", "NULL"), "23502"),
        // permissions: known values, existing key and connection, no duplicates
        (
            format!("INSERT INTO api_key_permissions VALUES ('{id}', '{connection}', 'admin')"),
            "23514",
        ),
        (
            format!("INSERT INTO api_key_permissions VALUES ('{id}', '{connection}', 'Read')"),
            "23514",
        ),
        (
            format!("INSERT INTO api_key_permissions VALUES ('{fresh}', '{connection}', 'read')"),
            "23503",
        ),
        (
            format!(
                "INSERT INTO api_key_permissions VALUES ('{id}', '{}', 'read')",
                ConnectionId::generate()
            ),
            "23503",
        ),
        (
            format!(
                "INSERT INTO api_key_permissions VALUES ('{id}', '{connection}', 'read'), \
                 ('{id}', '{connection}', 'read')"
            ),
            "23505",
        ),
    ];
    for (sql, code) in cases {
        assert_eq!(rejected(&admin, sql.clone()).await, code, "{sql}");
    }
    // The boundaries the schema accepts.
    execute(
        &admin,
        sqlx::AssertSqlSafe(insert(
            fresh,
            &"あ".repeat(100),
            &hash(2, 32),
            at,
            "'2026-12-07T00:00:00.000001Z'",
        )),
    )
    .await;
    assert_eq!(rows(&admin, "api_keys").await, 2);

    // Deleting a key removes its permissions.
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!("DELETE FROM api_keys WHERE api_key_id = '{id}'")),
    )
    .await;
    assert_eq!(rows(&admin, "api_key_permissions").await, 0);
}

/// Rows the domain rejects, written past the dropped constraints, are reported as invalid
/// stored data of their table, without their values. Access checks fail with them too.
#[tokio::test]
async fn invalid_stored_keys_are_reported_without_their_values() {
    if reexec_without_pg_environment(
        "api_keys::invalid_stored_keys_are_reported_without_their_values",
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
    let subject = authenticated(&store, &key).await;
    let id = key.id().as_uuid();
    execute(
        &admin,
        "ALTER TABLE api_keys DROP CONSTRAINT api_keys_key_hash_check; \
         ALTER TABLE api_key_permissions DROP CONSTRAINT api_key_permissions_permission_check",
    )
    .await;
    let stored = |table| StoreError::InvalidStoredData {
        table,
        reason: None,
    };
    let invalid = |table, reason| StoreError::InvalidStoredData {
        table,
        reason: Some(reason),
    };

    // A permission value Rust does not know.
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "INSERT INTO api_key_permissions VALUES ('{id}', '{connection}', 'sudo-x')"
        )),
    )
    .await;
    for error in [
        store.list_api_key_permissions(key.id()).await.unwrap_err(),
        match store.authorize_read(&subject, connection).await {
            Err(AccessError::Store(error)) => error,
            other => panic!("{other:?}"),
        },
    ] {
        assert_eq!(
            error,
            invalid("api_key_permissions", DomainError::Unknown("permission"))
        );
        assert!(!format!("{error} {error:?}").contains("sudo-x"));
    }
    execute(
        &admin,
        "DELETE FROM api_key_permissions WHERE permission = 'sudo-x'",
    )
    .await;

    // A valid hash next to a time Rust cannot decode. The hash is decoded into the type that
    // erases it after the times; either way the check fails without showing either.
    let hex: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    for times in [
        "expires_at = 'infinity', revoked_at = NULL",
        "expires_at = NULL, revoked_at = '-infinity'",
    ] {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET {times} WHERE api_key_id = '{id}'"
            )),
        )
        .await;
        for error in [
            store.authenticate(&presented(&key)).await.map(|_| ()),
            store.authorize_read(&subject, connection).await.map(|_| ()),
            store
                .list_api_key_permissions(key.id())
                .await
                .map(|_| ())
                .map_err(AccessError::Store),
        ] {
            let error = error.unwrap_err();
            assert_eq!(error, AccessError::Store(stored("api_keys")), "{times}");
            let text = format!("{error} {error:?}").to_lowercase();
            assert!(
                !text.contains(&hex) && !text.contains("infinity"),
                "{times}"
            );
        }
    }
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "UPDATE api_keys SET expires_at = NULL, revoked_at = NULL WHERE api_key_id = '{id}'"
        )),
    )
    .await;
    authenticated(&store, &key).await;

    // A hash of the wrong length.
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "UPDATE api_keys SET key_hash = '\\xdeadbeef'::bytea WHERE api_key_id = '{id}'"
        )),
    )
    .await;
    let error = store.authenticate(&presented(&key)).await.unwrap_err();
    assert_eq!(error, AccessError::Store(stored("api_keys")));
    assert!(
        !format!("{error} {error:?}")
            .to_lowercase()
            .contains("deadbeef")
    );

    // A name with a control character, and an ID that is not a UUID v7.
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "UPDATE api_keys SET name = E'secret\\x01name' WHERE api_key_id = '{id}'"
        )),
    )
    .await;
    let error = store.list_api_keys().await.unwrap_err();
    assert_eq!(error, invalid("api_keys", DomainError::ApiKeyNameCharacter));
    assert!(!format!("{error} {error:?}").contains("secret"));
    // A stored name that is as a whole a key or a hash breaks the same invariant as a new one
    // (R1-N04). It is checked while borrowed from the row, never copied (R2-N03): alone, next
    // to a time that RFC 3339 cannot show, which is checked after it, and next to a time Rust
    // cannot decode, which is decoded before it.
    let shown = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let (standard, url_safe) = {
        use base64::Engine as _;
        let hash = key.hash();
        (
            base64::engine::general_purpose::STANDARD.encode(hash.as_bytes()),
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash.as_bytes()),
        )
    };
    for name in [&shown, &hex, &standard, &url_safe] {
        for (times, expected) in [
            (
                "created_at = created_at",
                invalid("api_keys", DomainError::ApiKeyNameSecret),
            ),
            (
                "revoked_at = '10000-01-01 00:00:00+00'",
                invalid("api_keys", DomainError::ApiKeyNameSecret),
            ),
            ("revoked_at = 'infinity'", stored("api_keys")),
        ] {
            execute(
                &admin,
                sqlx::AssertSqlSafe(format!(
                    "UPDATE api_keys SET name = '{name}', {times} WHERE api_key_id = '{id}'"
                )),
            )
            .await;
            let error = store.list_api_keys().await.unwrap_err();
            assert_eq!(error, expected, "{times}");
            let text = format!("{error} {error:?}");
            assert!(!text.contains(name.as_str()), "{times}");
            assert!(!text.to_lowercase().contains(&hex), "{times}");
        }
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET revoked_at = NULL WHERE api_key_id = '{id}'"
            )),
        )
        .await;
    }
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "DELETE FROM api_key_permissions; UPDATE api_keys SET name = 'ok', \
             api_key_id = '0190f6a8-4b6e-4c3d-8b1a-2f3e4d5c6b7a' WHERE api_key_id = '{id}'"
        )),
    )
    .await;
    assert_eq!(
        store.list_api_keys().await,
        Err(invalid("api_keys", DomainError::ApiKeyId))
    );
}

/// A stored creation, expiry or revocation time that RFC 3339 cannot show in UTC (year 10000,
/// or year -1, which PostgreSQL holds as 2 BC), each on its own, is invalid stored data
/// wherever the key is read: listing, authentication, both authorizations, the management
/// writes (P3-06) and the listing of its permissions (R2-N04). An expiry of 2 BC cannot be
/// stored: it would precede the creation.
#[tokio::test]
async fn stored_times_rfc3339_cannot_show_are_invalid_data() {
    if reexec_without_pg_environment("api_keys::stored_times_rfc3339_cannot_show_are_invalid_data")
    {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    let subject = authenticated(&store, &key).await;
    let id = key.id().as_uuid();
    let invalid = |field| StoreError::InvalidStoredData {
        table: "api_keys",
        reason: Some(DomainError::Rfc3339Year(field)),
    };
    let set = async |times: &str| {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET {times} WHERE api_key_id = '{id}'"
            )),
        )
        .await;
    };

    for (times, field) in [
        ("created_at = '10000-01-01 00:00:00+00'", "created_at"),
        ("created_at = '0002-12-31 23:59:59+00 BC'", "created_at"),
        ("expires_at = '10000-01-01 00:00:00+00'", "expires_at"),
        ("revoked_at = '10000-01-01 00:00:00+00'", "revoked_at"),
        ("revoked_at = '0002-12-31 23:59:59+00 BC'", "revoked_at"),
    ] {
        set(times).await;
        assert_eq!(store.list_api_keys().await, Err(invalid(field)), "{times}");
        for (path, result) in [
            (
                "authenticate",
                store.authenticate(&presented(&key)).await.map(|_| ()),
            ),
            (
                "authorize_read",
                store.authorize_read(&subject, connection).await.map(|_| ()),
            ),
            (
                "authorize_refresh",
                store.authorize_refresh(&subject, connection).await,
            ),
        ] {
            assert_eq!(
                result,
                Err(AccessError::Store(invalid(field))),
                "{times}: {path}"
            );
        }
        assert_eq!(
            store.revoke_api_key(key.id()).await,
            Err(invalid(field)),
            "{times}"
        );
        assert_eq!(
            store
                .grant_api_key_permissions(key.id(), connection, &permissions(&[Refresh]))
                .await,
            Err(invalid(field)),
            "{times}"
        );
        assert_eq!(
            store
                .ungrant_api_key_permission(key.id(), connection, Refresh)
                .await,
            Err(invalid(field)),
            "{times}"
        );
        assert_eq!(
            store.list_api_key_permissions(key.id()).await,
            Err(invalid(field)),
            "{times}"
        );
        set("created_at = now() - interval '1 day', expires_at = NULL, revoked_at = NULL").await;
        authenticated(&store, &key).await;
    }
    assert_eq!(
        store.list_api_key_permissions(key.id()).await.unwrap()[0].permissions,
        permissions(&[Read, Refresh])
    );
}

/// A clock gone wrong gives revoke a time that the invariants of a key's times refuse: outside
/// the years 0000 to 9999, a leap second, or a sub-microsecond part. Nothing is written, the
/// key stays active and listable, and a sound time then revokes it (P3-06). Once revoked, the
/// first time is kept and the clock is not read again. The clock is injected through the entry
/// that only the `postgres-tests` feature builds (R3).
#[tokio::test]
async fn a_revocation_time_from_a_wrong_clock_is_never_written() {
    if reexec_without_pg_environment(
        "api_keys::a_revocation_time_from_a_wrong_clock_is_never_written",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let key = issue(&store, "client", None).await;
    let day = |year, month, day| chrono::NaiveDate::from_ymd_opt(year, month, day).unwrap();
    for (case, wrong) in [
        day(10000, 1, 1).and_hms_opt(0, 0, 0).unwrap(),
        day(-1, 12, 31).and_hms_opt(23, 59, 59).unwrap(),
        day(2016, 12, 31)
            .and_hms_nano_opt(23, 59, 59, 1_500_000_000)
            .unwrap(),
        day(2030, 1, 1).and_hms_nano_opt(0, 0, 0, 1).unwrap(),
    ]
    .into_iter()
    .enumerate()
    {
        let error = store
            .revoke_api_key_with_clock(key.id(), || wrong.and_utc())
            .await
            .unwrap_err();
        assert!(
            matches!(error, StoreError::InvalidInput(_)),
            "case {case}: {error:?}"
        );
        let revoked: Option<chrono::DateTime<chrono::Utc>> =
            sqlx::query_scalar("SELECT revoked_at FROM api_keys WHERE api_key_id = $1")
                .bind(key.id().as_uuid())
                .fetch_one(&admin)
                .await
                .unwrap();
        assert_eq!(revoked, None, "case {case}");
        authenticated(&store, &key).await;
        assert_eq!(store.list_api_keys().await.unwrap().len(), 1, "case {case}");
    }
    let sound = time::now();
    assert_eq!(
        store.revoke_api_key_with_clock(key.id(), || sound).await,
        Ok(Revocation::Revoked(sound))
    );
    assert_eq!(
        store
            .revoke_api_key_with_clock(key.id(), || panic!("the clock was read again"))
            .await,
        Ok(Revocation::AlreadyRevoked(sound))
    );
    assert_eq!(
        store.revoke_api_key(key.id()).await,
        Ok(Revocation::AlreadyRevoked(sound))
    );
}

#[tokio::test]
async fn authentication_checks_the_whole_key_and_its_state() {
    if reexec_without_pg_environment("api_keys::authentication_checks_the_whole_key_and_its_state")
    {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let key = issue(&store, "client", None).await;
    assert_eq!(authenticated(&store, &key).await.id(), key.id());

    let denied = Err(AccessError::Denied(AccessDenied::InvalidKey));
    // Unknown ID.
    let unknown = ApiKeySecret::generate().unwrap();
    assert_eq!(store.authenticate(&presented(&unknown)).await, denied);
    // Known ID with another secret, and another key's ID with this secret.
    let other = issue(&store, "other", None).await;
    for (id_from, secret_from) in [(&key, &unknown), (&key, &other), (&other, &key)] {
        let text = format!(
            "{}{}",
            &key_text(id_from)[..40],
            &key_text(secret_from)[40..]
        );
        assert_eq!(
            store
                .authenticate(&PresentedApiKey::parse(text.as_bytes()).unwrap())
                .await,
            denied
        );
    }
    // Revoked and expired keys.
    store.revoke_api_key(other.id()).await.unwrap();
    assert_eq!(store.authenticate(&presented(&other)).await, denied);
    let expired = issue_expired(&store, "old").await;
    assert_eq!(store.authenticate(&presented(&expired)).await, denied);

    // A key stops working once the time of use reaches its expiry.
    let expires_at = time::now() + TimeDelta::milliseconds(1500);
    let expiring = issue(&store, "short", Some(expires_at)).await;
    authenticated(&store, &expiring).await;
    poll("the expiry to pass", || async {
        (time::now() >= expires_at).then_some(())
    })
    .await;
    assert_eq!(store.authenticate(&presented(&expiring)).await, denied);
    assert_eq!(authenticated(&store, &key).await.id(), key.id());
}

/// Authorization checks the key again: revocation and expiry after authentication refuse it.
/// A permitted read returns the connection's metadata; a refresh returns nothing.
#[tokio::test]
async fn authorization_checks_the_key_again_and_returns_only_what_the_permission_allows() {
    if reexec_without_pg_environment(
        "api_keys::authorization_checks_the_key_again_and_returns_only_what_the_permission_allows",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    let subject = authenticated(&store, &key).await;
    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Ok(store.get_connection(connection).await.unwrap().unwrap())
    );
    assert_eq!(store.authorize_refresh(&subject, connection).await, Ok(()));
    assert_eq!(
        store
            .authorize_read(&subject, ConnectionId::generate())
            .await,
        Err(AccessError::Denied(AccessDenied::NotFound))
    );

    store.revoke_api_key(key.id()).await.unwrap();
    let denied = || AccessError::Denied(AccessDenied::InvalidKey);
    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Err(denied())
    );
    assert_eq!(
        store.authorize_refresh(&subject, connection).await,
        Err(denied())
    );
    assert_eq!(
        store
            .authorize_read(&subject, ConnectionId::generate())
            .await,
        Err(denied())
    );

    let expires_at = time::now() + TimeDelta::milliseconds(1500);
    let expiring = issue(&store, "short", Some(expires_at)).await;
    store
        .grant_api_key_permissions(expiring.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let subject = authenticated(&store, &expiring).await;
    store.authorize_read(&subject, connection).await.unwrap();
    poll("the expiry to pass", || async {
        (time::now() >= expires_at).then_some(())
    })
    .await;
    assert_eq!(
        store.authorize_read(&subject, connection).await,
        Err(denied())
    );
}

/// Each management write shares the COMMIT decision of Phase 2. The test proxy turns a
/// committed write's answer into an error or drops it, or replaces COMMIT with ROLLBACK.
/// COMMIT is sent once and the outcome is reported as found; nothing is retried.
#[tokio::test]
async fn management_writes_report_the_commit_outcome() {
    if reexec_without_pg_environment("api_keys::management_writes_report_the_commit_outcome") {
        return;
    }
    let db = Cluster::start_new();
    let (store, _pool, admin) = single_connection_store(&db).await;
    let connection = add_connection(&store, "Personal").await;

    #[derive(Clone, Copy, Debug)]
    enum Write {
        Create,
        Revoke,
        Grant,
        Ungrant,
    }
    #[derive(Clone, Copy, Debug)]
    enum Fault {
        Rollback,
        Error,
        Close,
    }
    for write in [Write::Create, Write::Revoke, Write::Grant, Write::Ungrant] {
        for fault in [Fault::Rollback, Fault::Error, Fault::Close] {
            let case = format!("{write:?} {fault:?}");
            let key = issue(&store, "target", None).await;
            store
                .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
                .await
                .unwrap();
            let new_key = ApiKeySecret::generate().unwrap();
            let metadata = ApiKeyMetadata::new(new_key.id(), key_name("new"), None).unwrap();
            match fault {
                Fault::Rollback => db
                    .proxy
                    .inject_statement_fault("COMMIT", StatementFault::Rollback),
                Fault::Error => db.proxy.inject_commit_fault(CommitFault::Error),
                Fault::Close => db.proxy.inject_commit_fault(CommitFault::Close),
            }
            let commits = db.proxy.executed("COMMIT");
            let result = match write {
                Write::Create => store.create_api_key(&new_key, &metadata).await,
                Write::Revoke => store.revoke_api_key(key.id()).await.map(|_| ()),
                Write::Grant => {
                    store
                        .grant_api_key_permissions(key.id(), connection, &permissions(&[Refresh]))
                        .await
                }
                Write::Ungrant => store
                    .ungrant_api_key_permission(key.id(), connection, Read)
                    .await
                    .map(|_| ()),
            };
            let (expected, applied) = match fault {
                Fault::Rollback => (StoreError::CommitRejected, false),
                Fault::Error => (StoreError::CommitAppliedWithError, true),
                Fault::Close => (StoreError::CommitOutcomeUnknown, true),
            };
            assert_eq!(result, Err(expected), "{case}");
            assert!(!db.proxy.commit_fault_pending(), "{case}");
            assert!(!db.proxy.statement_fault_pending(), "{case}");
            assert_eq!(db.proxy.executed("COMMIT") - commits, 1, "{case}");

            let held = store.list_api_key_permissions(key.id()).await.unwrap();
            let keys = store.list_api_keys().await.unwrap();
            let target = keys.iter().find(|k| k.id() == key.id()).unwrap();
            let changed = match write {
                Write::Create => keys.iter().any(|k| k.id() == new_key.id()),
                Write::Revoke => target.revoked_at().is_some(),
                Write::Grant => held == vec![entry(connection, &[Read, Refresh])],
                Write::Ungrant => held.is_empty(),
            };
            assert_eq!(changed, applied, "{case}");
        }
    }
    // Of the three creates, the two whose COMMIT was applied stored their key.
    assert_eq!(
        scalar_i64(&admin, "SELECT count(*) FROM api_keys WHERE name = 'new'").await,
        2
    );
}

/// A deferred constraint rejects the key at COMMIT: nothing is stored.
#[tokio::test]
async fn a_rejected_create_stores_nothing() {
    if reexec_without_pg_environment("api_keys::a_rejected_create_stores_nothing") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    execute(
        &admin,
        "CREATE FUNCTION reject_key() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN RAISE EXCEPTION 'rejected at commit'; END $$; \
         CREATE CONSTRAINT TRIGGER reject_key AFTER INSERT ON api_keys \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.name = 'reject') \
         EXECUTE FUNCTION reject_key()",
    )
    .await;
    let key = ApiKeySecret::generate().unwrap();
    let metadata = ApiKeyMetadata::new(key.id(), key_name("reject"), None).unwrap();
    assert_eq!(
        store.create_api_key(&key, &metadata).await,
        Err(StoreError::CommitRejected)
    );
    assert_eq!(rows(&admin, "api_keys").await, 0);
    issue(&store, "next", None).await;
}

/// An access check whose answer never comes ends at its deadline, its connection is closed
/// rather than returned, and a pool of one serves the next check on a new connection. A
/// completed check, allowed or denied, returns its connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_access_check_ends_at_its_deadline_and_frees_its_connection() {
    if reexec_without_pg_environment(
        "api_keys::a_stalled_access_check_ends_at_its_deadline_and_frees_its_connection",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, _admin) = single_connection_store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let subject = authenticated(&store, &key).await;

    // Completed checks keep the connection, whatever they decide.
    let pid = backend_pid(&pool).await;
    let unknown = ApiKeySecret::generate().unwrap();
    assert!(store.authenticate(&presented(&unknown)).await.is_err());
    assert_eq!(
        store.authorize_refresh(&subject, connection).await,
        Err(AccessError::Denied(AccessDenied::Forbidden))
    );
    store.authorize_read(&subject, connection).await.unwrap();
    assert_eq!(backend_pid(&pool).await, pid);

    for (name, prefix) in [
        ("authenticate", "SELECT key_hash"),
        ("authorize_read", "SELECT k.created_at"),
        ("authorize_read", "SELECT connection_id"),
        ("authorize_refresh", "SELECT k.created_at"),
    ] {
        let case = format!("{name} stalled at {prefix}");
        let pid = backend_pid(&pool).await;
        let holds = db.proxy.holds();
        db.proxy
            .inject_statement_fault(prefix, StatementFault::StallResponses);
        let started = Instant::now();
        let result = match name {
            "authenticate" => store.authenticate(&presented(&key)).await.map(|_| ()),
            "authorize_read" => store.authorize_read(&subject, connection).await.map(|_| ()),
            _ => store.authorize_refresh(&subject, connection).await,
        };
        let elapsed = started.elapsed();
        assert_eq!(result, Err(AccessError::TimedOut), "{case}");
        assert!(db.proxy.holds() > holds, "{case}: no answer was held");
        assert!(
            (ACCESS_TIMEOUT..ACCESS_TIMEOUT + Duration::from_millis(500)).contains(&elapsed),
            "{case}: {elapsed:?}"
        );
        eprintln!("{case}: timed out after {elapsed:?}");

        let started = Instant::now();
        store.authorize_read(&subject, connection).await.unwrap();
        eprintln!("{case}: next check done {:?} later", started.elapsed());
        assert_ne!(backend_pid(&pool).await, pid, "{case}");
        db.proxy.resume_responses();
    }
}

/// The deadline includes waiting for the pool, and a check dropped by its caller closes its
/// connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn access_deadlines_cover_the_pool_and_cancellation_closes_the_connection() {
    if reexec_without_pg_environment(
        "api_keys::access_deadlines_cover_the_pool_and_cancellation_closes_the_connection",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, _admin) = single_connection_store(&db).await;
    let key = issue(&store, "client", None).await;

    // The pool's only connection is taken: the check ends at its own deadline, before the
    // pool's acquire timeout.
    let held = pool.acquire().await.unwrap();
    let started = Instant::now();
    assert_eq!(
        store.authenticate(&presented(&key)).await,
        Err(AccessError::TimedOut)
    );
    let elapsed = started.elapsed();
    assert!(
        (ACCESS_TIMEOUT..storage::ACQUIRE_TIMEOUT).contains(&elapsed),
        "{elapsed:?}"
    );
    drop(held);
    authenticated(&store, &key).await;

    // The caller drops the check while PostgreSQL's answer is held.
    let pid = backend_pid(&pool).await;
    let holds = db.proxy.holds();
    db.proxy
        .inject_statement_fault("SELECT key_hash", StatementFault::StallResponses);
    let checker = store.clone();
    let text = key_text(&key).to_owned();
    let check = tokio::spawn(async move {
        checker
            .authenticate(&PresentedApiKey::parse(text.as_bytes()).unwrap())
            .await
    });
    poll("the held answer", || async {
        (db.proxy.holds() > holds).then_some(())
    })
    .await;
    check.abort();
    assert!(check.await.unwrap_err().is_cancelled());
    let started = Instant::now();
    authenticated(&store, &key).await;
    assert!(
        started.elapsed() < ACCESS_TIMEOUT,
        "{:?}",
        started.elapsed()
    );
    assert_ne!(backend_pid(&pool).await, pid);
    db.proxy.resume_responses();

    // PostgreSQL stops answering everyone, then answers again.
    db.proxy.pause_responses();
    assert_eq!(
        store.authenticate(&presented(&key)).await,
        Err(AccessError::TimedOut)
    );
    db.proxy.resume_responses();
    authenticated(&store, &key).await;
}

/// Runs the access check `name` and keeps only its outcome.
async fn access_check(
    store: &PostgresStore,
    name: &str,
    key: &ApiKeySecret,
    subject: &AuthenticatedKey,
    connection: ConnectionId,
) -> Result<(), AccessError> {
    match name {
        "authenticate" => store.authenticate(&presented(key)).await.map(|_| ()),
        "authorize_read" => store.authorize_read(subject, connection).await.map(|_| ()),
        _ => store.authorize_refresh(subject, connection).await,
    }
}

/// A completed check whose connection never answers SQLx's ping on the way back to the pool
/// holds the pool's slot for at most `RETURN_TIMEOUT`. Then the connection is closed, the slot
/// is freed, and the next check runs on a new connection. Meanwhile a check on the exhausted
/// pool of one ends at its own deadline. A return whose ping is answered keeps the connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_return_of_a_check_frees_its_slot_by_its_deadline() {
    if reexec_without_pg_environment(
        "api_keys::a_stalled_return_of_a_check_frees_its_slot_by_its_deadline",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, _admin) = single_connection_store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    let subject = authenticated(&store, &key).await;

    for name in ["authenticate", "authorize_read", "authorize_refresh"] {
        // A return whose ping is answered keeps the connection for the next user.
        all_idle(&pool).await;
        let pid = backend_pid(&pool).await;
        all_idle(&pool).await;
        let pings = db.proxy.pings();
        access_check(&store, name, &key, &subject, connection)
            .await
            .unwrap();
        all_idle(&pool).await;
        assert!(db.proxy.pings() > pings, "{name}: no ping on the way back");
        assert_eq!(backend_pid(&pool).await, pid, "{name}: not reused");
        all_idle(&pool).await;

        // The ping on the way back is never answered.
        let holds = db.proxy.holds();
        db.proxy.stall_next_return_ping();
        let started = Instant::now();
        access_check(&store, name, &key, &subject, connection)
            .await
            .unwrap();
        let checked = started.elapsed();
        let returned = Instant::now();
        assert!(checked < ACCESS_TIMEOUT, "{name}: {checked:?}");
        poll("the held return ping", || async {
            (db.proxy.holds() > holds).then_some(())
        })
        .await;
        assert!(!db.proxy.return_ping_fault_pending(), "{name}");

        // The slot is held: a check on the exhausted pool ends at its own deadline.
        let started = Instant::now();
        assert_eq!(
            access_check(&store, name, &key, &subject, connection).await,
            Err(AccessError::TimedOut),
            "{name}"
        );
        let exhausted = started.elapsed();
        assert!(
            (ACCESS_TIMEOUT..ACCESS_TIMEOUT + Duration::from_millis(500)).contains(&exhausted),
            "{name}: {exhausted:?}"
        );

        // At the return's deadline the connection is closed and its slot freed.
        poll("the freed slot", || async {
            (pool.size() == 0).then_some(())
        })
        .await;
        let freed = returned.elapsed();
        assert!(
            (RETURN_TIMEOUT - Duration::from_millis(100)..RETURN_TIMEOUT + Duration::from_secs(1))
                .contains(&freed),
            "{name}: {freed:?}"
        );

        // The next check runs on a new connection.
        let started = Instant::now();
        access_check(&store, name, &key, &subject, connection)
            .await
            .unwrap();
        let next = started.elapsed();
        assert!(next < ACCESS_TIMEOUT, "{name}: {next:?}");
        assert_ne!(backend_pid(&pool).await, pid, "{name}");
        eprintln!(
            "{name}: check {checked:?}; exhausted pool timed out after {exhausted:?}; \
             slot freed {freed:?} after the check; next check {next:?}"
        );
        db.proxy.resume_responses();
    }
}

/// The other work on pooled connections in the processes `serve`, `doctor`, `migrate` and
/// `api-key` run: the connectivity check of startup and `/ready`, the migration history check
/// of startup, and a management write. Each frees its slot by the return's deadline when the
/// ping on the way back is never answered, and keeps its connection when it is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_return_of_other_pooled_work_frees_its_slot_by_its_deadline() {
    if reexec_without_pg_environment(
        "api_keys::a_stalled_return_of_other_pooled_work_frees_its_slot_by_its_deadline",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, pool, _admin) = single_connection_store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    let work = async |name: &str| match name {
        "check" => storage::check(&pool).await.unwrap(),
        "check_history" => storage::migration::check_history(&pool, storage::migration::embedded())
            .await
            .unwrap(),
        _ => store
            .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
            .await
            .unwrap(),
    };

    for name in ["check", "check_history", "grant"] {
        all_idle(&pool).await;
        let pid = backend_pid(&pool).await;
        all_idle(&pool).await;
        work(name).await;
        all_idle(&pool).await;
        assert_eq!(backend_pid(&pool).await, pid, "{name}: not reused");
        all_idle(&pool).await;

        let holds = db.proxy.holds();
        db.proxy.stall_next_return_ping();
        work(name).await;
        let returned = Instant::now();
        poll("the held return ping", || async {
            (db.proxy.holds() > holds).then_some(())
        })
        .await;
        assert!(!db.proxy.return_ping_fault_pending(), "{name}");
        assert_eq!(pool.size(), 1, "{name}");
        poll("the freed slot", || async {
            (pool.size() == 0).then_some(())
        })
        .await;
        let freed = returned.elapsed();
        assert!(
            (RETURN_TIMEOUT - Duration::from_millis(100)..RETURN_TIMEOUT + Duration::from_secs(1))
                .contains(&freed),
            "{name}: {freed:?}"
        );
        work(name).await;
        assert_ne!(backend_pid(&pool).await, pid, "{name}");
        eprintln!("{name}: slot freed {freed:?} after the work");
        db.proxy.resume_responses();
    }
}

/// A return cut short because its runtime ends frees its slot: the connection is closed, not
/// lost to the pool, and the pool serves the next check from another runtime.
#[test]
fn a_return_dropped_with_its_runtime_frees_its_slot() {
    if reexec_without_pg_environment("api_keys::a_return_dropped_with_its_runtime_frees_its_slot") {
        return;
    }
    let db = Cluster::start_new();
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    };
    let first = runtime();
    let (store, pool, key) = first.block_on(async {
        let (store, pool, admin) = single_connection_store(&db).await;
        admin.close().await;
        let key = issue(&store, "client", None).await;
        all_idle(&pool).await;
        let holds = db.proxy.holds();
        db.proxy.stall_next_return_ping();
        authenticated(&store, &key).await;
        poll("the held return ping", || async {
            (db.proxy.holds() > holds).then_some(())
        })
        .await;
        (store, pool, key)
    });
    assert_eq!(pool.size(), 1);
    // Ending the runtime drops its tasks, the pending return among them.
    drop(first);
    assert_eq!(pool.size(), 0);

    runtime().block_on(async {
        let started = Instant::now();
        authenticated(&store, &key).await;
        assert!(
            started.elapsed() < ACCESS_TIMEOUT,
            "{:?}",
            started.elapsed()
        );
        pool.close().await;
    });
    db.proxy.resume_responses();
}

/// Work dropped by a thread outside any Tokio runtime while its statement runs (R1-N02): an
/// authentication and an authorization, whose connections are unsettled, and a key list, whose
/// connection is settled. Each statement is stopped at a gate until the test has seen it wait.
/// Dropping the work must not panic: SQLx's close needs a runtime to spawn on. The connection is
/// closed, not returned, its slot is freed at once, and another runtime then serves a check on
/// a new connection while the abandoned backend ends.
#[test]
fn work_dropped_outside_a_runtime_frees_its_slot() {
    if reexec_without_pg_environment("api_keys::work_dropped_outside_a_runtime_frees_its_slot") {
        return;
    }
    let db = Cluster::start_new();
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    };
    let first = runtime();
    let (owner, admin, key, connection) = first.block_on(async {
        let (owner, admin) = migrated(&db).await;
        let connection = add_connection(&owner, "Personal").await;
        let key = issue(&owner, "client", None).await;
        owner
            .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
            .await
            .unwrap();
        (owner, admin, key, connection)
    });
    // Row-level security stops only the application role, whose pool has one connection.
    let pool = first.block_on(async {
        let pool = app_pool(&db, &admin, 1).await;
        gate_reads_of(&admin, "api_keys").await;
        pool
    });
    let store = PostgresStore::new(pool.clone()).unwrap();
    let subject = first.block_on(authenticated(&owner, &key));
    let presented = presented(&key);

    for case in ["authenticate", "authorize_read", "list_api_keys"] {
        let gate = first.block_on(Gate::close(&db, READ_GATE));
        let mut work: Pin<Box<dyn Future<Output = ()> + '_>> = match case {
            "authenticate" => Box::pin(async {
                store.authenticate(&presented).await.unwrap();
            }),
            "authorize_read" => Box::pin(async {
                store.authorize_read(&subject, connection).await.unwrap();
            }),
            _ => Box::pin(async {
                store.list_api_keys().await.unwrap();
            }),
        };
        let stopped = first.block_on(async {
            tokio::select! {
                () = &mut work => panic!("{case}: finished at a closed gate"),
                pid = advisory_waiter(&admin, "%api_keys%") => pid,
            }
        });
        assert_eq!((pool.size(), pool.num_idle()), (1, 0), "{case}");

        assert!(tokio::runtime::Handle::try_current().is_err());
        let dropped = std::panic::catch_unwind(AssertUnwindSafe(|| drop(work)));
        assert!(
            dropped.is_ok(),
            "{case}: dropping the work outside a runtime panicked"
        );
        // Closed at once and not returned: no slot is held and nothing waits in the pool.
        assert_eq!((pool.size(), pool.num_idle()), (0, 0), "{case}");

        first.block_on(async {
            gate.open().await;
            // The abandoned backend answers into a closed socket and ends.
            poll("the end of the abandoned backend", || async {
                let alive: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = $1)",
                )
                .bind(stopped)
                .fetch_one(&admin)
                .await
                .unwrap();
                (!alive).then_some(())
            })
            .await;
        });
        runtime().block_on(async {
            authenticated(&store, &key).await;
            assert_ne!(backend_pid(&pool).await, stopped, "{case}: reused");
        });
    }
    first.block_on(async {
        pool.close().await;
        admin.close().await;
    });
    drop(owner);
}

#[tokio::test]
async fn a_stopped_database_fails_access_checks_and_the_store_recovers() {
    if reexec_without_pg_environment(
        "api_keys::a_stopped_database_fails_access_checks_and_the_store_recovers",
    ) {
        return;
    }
    let mut db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let subject = authenticated(&store, &key).await;
    admin.close().await;

    db.stop();
    for result in [
        store.authenticate(&presented(&key)).await.map(|_| ()),
        store.authorize_read(&subject, connection).await.map(|_| ()),
        store.authorize_refresh(&subject, connection).await,
    ] {
        let error = result.unwrap_err();
        assert!(
            matches!(
                error,
                AccessError::Store(StoreError::Database(_)) | AccessError::TimedOut
            ),
            "{error:?}"
        );
        assert!(!format!("{error} {error:?}").contains(PASSWORD));
    }
    for error in [
        store.list_api_keys().await.unwrap_err(),
        store.revoke_api_key(key.id()).await.unwrap_err(),
    ] {
        assert!(matches!(error, StoreError::Database(_)), "{error:?}");
    }

    db.start();
    assert_eq!(authenticated(&store, &key).await.id(), key.id());
    store.authorize_read(&subject, connection).await.unwrap();
}

/// Only the key's own permissions decide: a key learns nothing about connections it cannot
/// access, and a permission on one connection says nothing about another.
#[tokio::test]
async fn authorization_follows_the_permission_matrix() {
    if reexec_without_pg_environment("api_keys::authorization_follows_the_permission_matrix") {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let c1 = add_connection(&store, "C1").await;
    let c2 = add_connection(&store, "C2").await;
    let k1 = issue(&store, "K1", None).await;
    let k2 = issue(&store, "K2", None).await;
    let k3 = issue(&store, "K3", None).await;
    for (key, connection, list) in [
        (&k1, c1, &[Read, Refresh][..]),
        (&k1, c2, &[Read]),
        (&k2, c2, &[Refresh]),
    ] {
        store
            .grant_api_key_permissions(key.id(), connection, &permissions(list))
            .await
            .unwrap();
    }
    let (s1, s2, s3) = (
        authenticated(&store, &k1).await,
        authenticated(&store, &k2).await,
        authenticated(&store, &k3).await,
    );
    let ok = Ok(());
    let not_found = Err(AccessDenied::NotFound);
    let forbidden = Err(AccessDenied::Forbidden);
    let unknown = ConnectionId::generate();
    for (name, subject, connection, read, refresh) in [
        ("K1 C1", &s1, c1, ok, ok),
        ("K2 C1", &s2, c1, not_found, not_found),
        ("K3 C1", &s3, c1, not_found, not_found),
        ("K1 C2", &s1, c2, ok, forbidden),
        ("K2 C2", &s2, c2, forbidden, ok),
        ("K3 C2", &s3, c2, not_found, not_found),
        ("K1 unknown", &s1, unknown, not_found, not_found),
    ] {
        let denied = |result: Result<(), AccessError>| {
            result.map_err(|error| match error {
                AccessError::Denied(denied) => denied,
                other => panic!("{name}: {other:?}"),
            })
        };
        let read_result = store.authorize_read(subject, connection).await;
        if let Ok(found) = &read_result {
            assert_eq!(found.id(), connection, "{name}");
        }
        assert_eq!(denied(read_result.map(|_| ())), read, "{name} read");
        assert_eq!(
            denied(store.authorize_refresh(subject, connection).await),
            refresh,
            "{name} refresh"
        );
    }
}

/// The key, its hash and its secret never appear in errors or debug output of the store.
#[tokio::test]
async fn keys_and_hashes_stay_out_of_errors() {
    if reexec_without_pg_environment("api_keys::keys_and_hashes_stay_out_of_errors") {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let key = issue(&store, "client", None).await;
    let hash: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let subject = authenticated(&store, &key).await;
    let texts = [
        format!("{key:?} {:?} {:?}", key.hash(), presented(&key)),
        format!("{subject:?}"),
        format!("{:?}", store.authenticate(&presented(&key)).await),
        format!(
            "{:?}",
            store
                .authorize_read(&subject, ConnectionId::generate())
                .await
        ),
        format!(
            "{:?}",
            store
                .create_api_key(
                    &key,
                    &ApiKeyMetadata::new(key.id(), key_name("again"), None).unwrap()
                )
                .await
        ),
    ];
    for text in texts {
        assert!(!text.contains(&key_text(&key)[40..]), "{text}");
        assert!(!text.contains(&hash), "{text}");
    }
}
