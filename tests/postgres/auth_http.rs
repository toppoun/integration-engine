//! The authentication middleware and the HTTP error contract against a real PostgreSQL, on a
//! router built only in this test: Phase 3 adds no protected route to the production router.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use axum::{
    Extension, Json, Router,
    extract::{Path as UrlPath, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    middleware,
    routing::{get, post},
};
use integration_engine::{
    api::{self, ApiError},
    domain::{ConnectionId, Permission},
    security::{ApiKeySecret, AuthenticatedKey},
    storage::{ACCESS_TIMEOUT, PostgresStore, RETURN_TIMEOUT},
};
use sqlx::PgPool;

use super::*;
use crate::{
    proxy::StatementFault,
    support::{
        add_connection, all_idle, execute, issue, issue_expired, key_text, migrated, permissions,
        poll,
    },
};

use Permission::{Read, Refresh};

/// Counts how far requests got: into a handler, and past authorization into the operation.
#[derive(Clone)]
struct Probe {
    store: PostgresStore,
    handled: Arc<AtomicUsize>,
    performed: Arc<AtomicUsize>,
}

impl Probe {
    fn counts(&self) -> (usize, usize) {
        (
            self.handled.load(Ordering::SeqCst),
            self.performed.load(Ordering::SeqCst),
        )
    }
}

/// Stands in for Phase 7's read: authorize, then return what the permission allows.
async fn read(
    State(probe): State<Probe>,
    Extension(key): Extension<AuthenticatedKey>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<Value>, ApiError> {
    probe.handled.fetch_add(1, Ordering::SeqCst);
    let id: ConnectionId = id.parse().map_err(|_| ApiError::NotFound)?;
    let connection = probe.store.authorize_read(&key, id).await?;
    probe.performed.fetch_add(1, Ordering::SeqCst);
    Ok(Json(json!({
        "connection_id": connection.id().to_string(),
        "display_name": connection.display_name(),
    })))
}

/// Stands in for Phase 6's refresh request.
async fn refresh(
    State(probe): State<Probe>,
    Extension(key): Extension<AuthenticatedKey>,
    UrlPath(id): UrlPath<String>,
) -> Result<StatusCode, ApiError> {
    probe.handled.fetch_add(1, Ordering::SeqCst);
    let id: ConnectionId = id.parse().map_err(|_| ApiError::NotFound)?;
    probe.store.authorize_refresh(&key, id).await?;
    probe.performed.fetch_add(1, Ordering::SeqCst);
    Ok(StatusCode::ACCEPTED)
}

/// What a handler sees of the request after authentication.
async fn whoami(
    State(probe): State<Probe>,
    Extension(key): Extension<AuthenticatedKey>,
    headers: HeaderMap,
) -> Json<Value> {
    probe.handled.fetch_add(1, Ordering::SeqCst);
    Json(json!({
        "api_key_id": key.id().to_string(),
        "authorization": headers.contains_key(AUTHORIZATION),
    }))
}

fn protected_router(probe: Probe) -> Router {
    Router::new()
        .route("/connections/{id}/data", get(read))
        .route("/connections/{id}/refresh", post(refresh))
        .route("/whoami", get(whoami))
        .route_layer(middleware::from_fn_with_state(
            probe.store.clone(),
            api::authenticate,
        ))
        .method_not_allowed_fallback(api::method_not_allowed)
        .fallback(api::not_found)
        .with_state(probe)
}

async fn serve_protected(store: PostgresStore) -> (SocketAddr, Probe) {
    let probe = Probe {
        store,
        handled: Arc::default(),
        performed: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = protected_router(probe.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (address, probe)
}

#[derive(Debug)]
struct Reply {
    status: u16,
    head: String,
    body: Value,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(": ")?;
            key.eq_ignore_ascii_case(name).then_some(value)
        })
    }
}

async fn send(address: SocketAddr, method: &str, path: &str, headers: &[String]) -> Reply {
    timeout(Duration::from_secs(8), async {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let mut request =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        for header in headers {
            request.push_str(header);
            request.push_str("\r\n");
        }
        request.push_str("Content-Length: 0\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        Reply {
            status: head[9..12].parse().unwrap(),
            head: head.to_owned(),
            body: if body.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(body).unwrap()
            },
        }
    })
    .await
    .expect("no HTTP response")
}

fn bearer(key: &ApiKeySecret) -> String {
    format!("Authorization: Bearer {}", key_text(key))
}

fn error(code: &str, message: &str) -> Value {
    json!({"error": {"code": code, "message": message}})
}

fn unauthorized() -> Value {
    error("unauthorized", "Invalid or missing API key.")
}

fn assert_unauthorized(reply: &Reply, case: &str) {
    assert_eq!(reply.status, 401, "{case}");
    assert_eq!(reply.body, unauthorized(), "{case}");
    assert_eq!(reply.header("www-authenticate"), Some("Bearer"), "{case}");
}

/// K1 holds read and refresh on C1 and read on C2, K2 refresh on C2, K3 nothing.
#[tokio::test]
async fn the_permission_matrix_holds_over_http() {
    if reexec_without_pg_environment("auth_http::the_permission_matrix_holds_over_http") {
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
    let (address, probe) = serve_protected(store.clone()).await;
    let not_found = error("not_found", "Resource not found.");
    let forbidden = error("forbidden", "Permission denied.");
    let unknown = ConnectionId::generate();
    let mut allowed = 0;
    for (name, key, connection, read_status, refresh_status) in [
        ("K1 C1", &k1, c1, 200, 202),
        ("K2 C1", &k2, c1, 404, 404),
        ("K3 C1", &k3, c1, 404, 404),
        ("K1 C2", &k1, c2, 200, 403),
        ("K2 C2", &k2, c2, 403, 202),
        ("K3 C2", &k3, c2, 404, 404),
        ("K1 unknown", &k1, unknown, 404, 404),
    ] {
        let reply = send(
            address,
            "GET",
            &format!("/connections/{connection}/data"),
            &[bearer(key)],
        )
        .await;
        assert_eq!(reply.status, read_status, "{name} read");
        match read_status {
            200 => {
                allowed += 1;
                assert_eq!(reply.body["connection_id"], connection.to_string());
            }
            403 => assert_eq!(reply.body, forbidden, "{name}"),
            _ => assert_eq!(reply.body, not_found, "{name}"),
        }
        assert!(reply.header("www-authenticate").is_none(), "{name}");
        let reply = send(
            address,
            "POST",
            &format!("/connections/{connection}/refresh"),
            &[bearer(key)],
        )
        .await;
        assert_eq!(reply.status, refresh_status, "{name} refresh");
        match refresh_status {
            202 => allowed += 1,
            403 => assert_eq!(reply.body, forbidden, "{name}"),
            _ => assert_eq!(reply.body, not_found, "{name}"),
        }
    }
    // Every request reached its handler; only the allowed ones went past authorization.
    assert_eq!(probe.counts(), (14, allowed));
    assert_eq!(allowed, 4);

    // The handler sees the authenticated key and no Authorization header.
    let reply = send(address, "GET", "/whoami", &[bearer(&k3)]).await;
    assert_eq!(
        (reply.status, reply.body),
        (
            200,
            json!({"api_key_id": k3.id().to_string(), "authorization": false})
        )
    );

    // A revoked or expired key is refused by authentication, before any handler.
    store.revoke_api_key(k1.id()).await.unwrap();
    let expired = issue_expired(&store, "old").await;
    let before = probe.counts();
    for key in [&k1, &expired] {
        for (method, path) in [
            ("GET", format!("/connections/{c1}/data")),
            ("POST", format!("/connections/{c1}/refresh")),
            ("GET", "/whoami".to_owned()),
        ] {
            let reply = send(address, method, &path, &[bearer(key)]).await;
            assert_unauthorized(&reply, &path);
        }
    }
    assert_eq!(probe.counts(), before);
}

/// Route and method are decided before authentication; a matched route without a valid key is
/// 401 whatever the connection. No credential is read from anywhere but `Authorization`.
#[tokio::test]
async fn requests_without_a_valid_key_never_reach_a_handler() {
    if reexec_without_pg_environment(
        "auth_http::requests_without_a_valid_key_never_reach_a_handler",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "C1").await;
    let key = issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let (address, probe) = serve_protected(store.clone()).await;
    let path = format!("/connections/{connection}/data");
    let text = key_text(&key);
    let unknown = ApiKeySecret::generate().unwrap();
    let other = issue(&store, "other", None).await;
    let hash_hex: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    let refused = [
        vec![],
        vec![bearer(&key), bearer(&key)],
        vec![bearer(&key), bearer(&other)],
        vec![format!("Authorization: Basic {text}")],
        vec![format!("Authorization: Bearer\t{text}")],
        vec![format!("Authorization: Bearer {text} {text}")],
        vec![format!("Authorization: Bearer {hash_hex}")],
        vec![format!("Authorization: Bearer {}", &text[..82])],
        vec![bearer(&unknown)],
        // The ID of the key with another key's secret.
        vec![format!(
            "Authorization: Bearer {}{}",
            &text[..40],
            &key_text(&other)[40..]
        )],
        vec![format!("Cookie: api_key={text}")],
        vec![format!("X-API-Key: {text}")],
    ];
    for headers in &refused {
        let reply = send(address, "GET", &path, headers).await;
        assert_unauthorized(&reply, &format!("{headers:?}"));
    }
    let reply = send(address, "GET", &format!("{path}?api_key={text}"), &[]).await;
    assert_unauthorized(&reply, "query");
    // Without a valid key the response is the same for a connection that does not exist.
    let reply = send(
        address,
        "GET",
        &format!("/connections/{}/data", ConnectionId::generate()),
        &[],
    )
    .await;
    assert_unauthorized(&reply, "unknown connection");
    assert_eq!(probe.counts(), (0, 0));

    // Unknown routes and methods are decided first, with or without a key.
    for headers in [vec![], vec![bearer(&key)]] {
        let reply = send(address, "GET", "/connections", &headers).await;
        assert_eq!(
            (reply.status, &reply.body),
            (404, &error("not_found", "Resource not found."))
        );
        let reply = send(address, "DELETE", &path, &headers).await;
        assert_eq!(
            (reply.status, &reply.body),
            (405, &error("method_not_allowed", "Method not allowed."))
        );
        assert_eq!(reply.header("allow"), Some("GET,HEAD"));
        assert!(reply.header("www-authenticate").is_none());
    }
    assert_eq!(probe.counts(), (0, 0));

    // The scheme is case-insensitive and may be followed by several spaces.
    for header in [
        format!("Authorization: bearer {text}"),
        format!("Authorization: BEARER    {text}"),
    ] {
        assert_eq!(send(address, "GET", &path, &[header]).await.status, 200);
    }
    assert_eq!(probe.counts(), (2, 2));
    admin.close().await;
}

/// PostgreSQL that cannot answer in time is 503 and frees the pool's only connection for the
/// next request; stored data that breaks an invariant is 500. Neither response carries
/// internal details.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn database_failures_are_503_and_invalid_data_is_500() {
    if reexec_without_pg_environment("auth_http::database_failures_are_503_and_invalid_data_is_500")
    {
        return;
    }
    let mut db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "C1").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let (address, probe) = serve_protected(PostgresStore::new(pool.clone()).unwrap()).await;
    let path = format!("/connections/{connection}/data");
    let unavailable = error("service_unavailable", "Service unavailable.");
    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        200
    );

    // Authentication's answer is held, then authorization's.
    for prefix in ["SELECT key_hash", "SELECT k.created_at"] {
        db.proxy
            .inject_statement_fault(prefix, StatementFault::StallResponses);
        let started = Instant::now();
        let reply = send(address, "GET", &path, &[bearer(&key)]).await;
        let elapsed = started.elapsed();
        assert_eq!((reply.status, &reply.body), (503, &unavailable), "{prefix}");
        assert!(
            (ACCESS_TIMEOUT..ACCESS_TIMEOUT + Duration::from_secs(1)).contains(&elapsed),
            "{prefix}: {elapsed:?}"
        );
        eprintln!("{prefix} stalled: HTTP 503 in {elapsed:?}");
        let started = Instant::now();
        assert_eq!(
            send(address, "GET", &path, &[bearer(&key)]).await.status,
            200
        );
        eprintln!("{prefix}: next request served in {:?}", started.elapsed());
        db.proxy.resume_responses();
    }

    // PostgreSQL is stopped, then started again.
    db.stop();
    let reply = send(address, "GET", &path, &[bearer(&key)]).await;
    assert_eq!((reply.status, &reply.body), (503, &unavailable));
    db.start();
    let reply = poll("the database to answer again", || async {
        let reply = send(address, "GET", &path, &[bearer(&key)]).await;
        (reply.status == 200).then_some(reply)
    })
    .await;
    assert_eq!(reply.body["connection_id"], connection.to_string());

    // Invalid stored data: a permission Rust does not know, then a hash of the wrong length.
    let admin = admin_pool_after_restart(&db, admin).await;
    let internal = error("internal_error", "Internal server error.");
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "ALTER TABLE api_key_permissions \
             DROP CONSTRAINT api_key_permissions_permission_check; \
             INSERT INTO api_key_permissions VALUES ('{}', '{connection}', 'sudo-x')",
            key.id()
        )),
    )
    .await;
    let reply = send(address, "GET", &path, &[bearer(&key)]).await;
    assert_eq!((reply.status, &reply.body), (500, &internal));
    assert!(!reply.head.contains("sudo-x"));
    // Each stored time on its own outside the years RFC 3339 shows in UTC (P3-06), on every
    // protected route: authentication refuses the key's row before any handler runs.
    execute(
        &admin,
        "DELETE FROM api_key_permissions WHERE permission = 'sudo-x'",
    )
    .await;
    let refresh = format!("/connections/{connection}/refresh");
    let calls_before = probe.counts();
    for times in [
        "created_at = '10000-01-01 00:00:00+00'",
        "created_at = '0002-12-31 23:59:59+00 BC'",
        "expires_at = '10000-01-01 00:00:00+00'",
        "revoked_at = '10000-01-01 00:00:00+00'",
        "revoked_at = '0002-12-31 23:59:59+00 BC'",
    ] {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET {times} WHERE api_key_id = '{}'",
                key.id()
            )),
        )
        .await;
        for (method, route) in [
            ("GET", path.as_str()),
            ("POST", &refresh),
            ("GET", "/whoami"),
        ] {
            let reply = send(address, method, route, &[bearer(&key)]).await;
            assert_eq!(
                (reply.status, &reply.body),
                (500, &internal),
                "{times}: {route}"
            );
            assert!(!reply.head.contains("10000") && !reply.head.contains("BC"));
            assert!(!reply.head.contains(&key_text(&key)[40..]));
        }
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET created_at = now() - interval '1 day', expires_at = NULL, \
                 revoked_at = NULL WHERE api_key_id = '{}'",
                key.id()
            )),
        )
        .await;
        assert_eq!(
            send(address, "GET", &path, &[bearer(&key)]).await.status,
            200
        );
    }
    assert_eq!(
        probe.counts().0,
        calls_before.0 + 5,
        "only the checks after a fix ran"
    );
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "ALTER TABLE api_keys DROP CONSTRAINT api_keys_key_hash_check; \
             UPDATE api_keys SET key_hash = '\\xdeadbeef'::bytea WHERE api_key_id = '{}'",
            key.id()
        )),
    )
    .await;
    let reply = send(address, "GET", &path, &[bearer(&key)]).await;
    assert_eq!((reply.status, &reply.body), (500, &internal));
    // Only the first request, the recovered ones and the five checks after each stored time
    // was fixed were performed.
    assert_eq!(probe.counts().1, 4 + 5);
}

async fn admin_pool_after_restart(db: &Cluster, stale: PgPool) -> PgPool {
    stale.close().await;
    crate::support::admin_pool(db).await
}

/// A client that disconnects while its key is checked: the server drops the check, which
/// closes its connection instead of returning it, so the next request is served at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disconnected_client_frees_the_connection_of_its_check() {
    if reexec_without_pg_environment(
        "auth_http::a_disconnected_client_frees_the_connection_of_its_check",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, _admin) = migrated(&db).await;
    let key = issue(&owner, "client", None).await;
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let (address, _probe) = serve_protected(PostgresStore::new(pool.clone()).unwrap()).await;
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();

    let holds = db.proxy.holds();
    db.proxy
        .inject_statement_fault("SELECT key_hash", StatementFault::StallResponses);
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream
        .write_all(
            format!(
                "GET /whoami HTTP/1.1\r\nHost: localhost\r\n{}\r\n\r\n",
                bearer(&key)
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    poll("the held answer", || async {
        (db.proxy.holds() > holds).then_some(())
    })
    .await;
    drop(stream);

    let started = Instant::now();
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );
    let elapsed = started.elapsed();
    eprintln!("next request after the disconnect served in {elapsed:?}");
    assert!(elapsed < ACCESS_TIMEOUT, "{elapsed:?}");
    let next: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(next, pid);
    db.proxy.resume_responses();
}

/// Shutdown starts while a key check waits for PostgreSQL. The server stops accepting, the
/// check ends at its deadline with 503, the pool closes, and the whole shutdown finishes
/// within the shutdown deadline. The server is composed as `api::serve` composes it: graceful
/// shutdown of Axum, then `pool.close()`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutdown_during_a_stalled_check_finishes_within_its_deadline() {
    if reexec_without_pg_environment(
        "auth_http::shutdown_during_a_stalled_check_finishes_within_its_deadline",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, _admin) = migrated(&db).await;
    let key = issue(&owner, "client", None).await;
    let pool = storage::connect(&db.config(PASSWORD), 2).await.unwrap();
    let probe = Probe {
        store: PostgresStore::new(pool.clone()).unwrap(),
        handled: Arc::default(),
        performed: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(
        axum::serve(listener, protected_router(probe))
            .with_graceful_shutdown(async move {
                let _ = stopped.await;
            })
            .into_future(),
    );
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );

    let holds = db.proxy.holds();
    db.proxy
        .inject_statement_fault("SELECT key_hash", StatementFault::StallResponses);
    let header = bearer(&key);
    let request = tokio::spawn(async move { send(address, "GET", "/whoami", &[header]).await });
    poll("the held answer", || async {
        (db.proxy.holds() > holds).then_some(())
    })
    .await;
    let started = Instant::now();
    stop.send(()).unwrap();
    timeout(api::SHUTDOWN_TIMEOUT, async {
        let reply = request.await.unwrap();
        assert_eq!(reply.status, 503);
        let answered = started.elapsed();
        server.await.unwrap().unwrap();
        pool.close().await;
        eprintln!(
            "shutdown during a stalled check: 503 after {answered:?}, pool closed after {:?}",
            started.elapsed()
        );
    })
    .await
    .expect("shutdown exceeded its deadline");
    assert!(pool.is_closed());
    db.proxy.resume_responses();
}

async fn backend_pid(pool: &PgPool) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A request whose connection never answers SQLx's ping on the way back to the pool: the
/// request itself succeeds. Until the return's deadline frees the pool's only slot, the next
/// request is 503 at the access deadline; then requests are served on a new connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_return_is_503_until_its_slot_is_freed() {
    if reexec_without_pg_environment("auth_http::a_stalled_return_is_503_until_its_slot_is_freed") {
        return;
    }
    let db = Cluster::start_new();
    let (owner, _admin) = migrated(&db).await;
    let connection = add_connection(&owner, "C1").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
        .await
        .unwrap();
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let (address, probe) = serve_protected(PostgresStore::new(pool.clone()).unwrap()).await;
    let path = format!("/connections/{connection}/data");
    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        200
    );
    all_idle(&pool).await;
    let pid = backend_pid(&pool).await;
    all_idle(&pool).await;

    let holds = db.proxy.holds();
    db.proxy.stall_next_return_ping();
    let started = Instant::now();
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );
    let served = started.elapsed();
    let returned = Instant::now();
    poll("the held return ping", || async {
        (db.proxy.holds() > holds).then_some(())
    })
    .await;
    assert!(!db.proxy.return_ping_fault_pending());

    let started = Instant::now();
    let reply = send(address, "GET", &path, &[bearer(&key)]).await;
    let exhausted = started.elapsed();
    assert_eq!(
        (reply.status, &reply.body),
        (503, &error("service_unavailable", "Service unavailable."))
    );
    assert!(
        (ACCESS_TIMEOUT..ACCESS_TIMEOUT + Duration::from_secs(1)).contains(&exhausted),
        "{exhausted:?}"
    );

    poll("the freed slot", || async {
        (pool.size() == 0).then_some(())
    })
    .await;
    let freed = returned.elapsed();
    assert!(
        (RETURN_TIMEOUT - Duration::from_millis(100)..RETURN_TIMEOUT + Duration::from_secs(1))
            .contains(&freed),
        "{freed:?}"
    );
    let started = Instant::now();
    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        200
    );
    let next = started.elapsed();
    assert!(next < ACCESS_TIMEOUT, "{next:?}");
    assert_ne!(backend_pid(&pool).await, pid);
    // Every request but the 503 reached its handler.
    assert_eq!(probe.counts(), (3, 2));
    eprintln!(
        "stalled return: request served in {served:?}; exhausted pool 503 after {exhausted:?}; \
         slot freed {freed:?} after the request; next request {next:?}"
    );
    db.proxy.resume_responses();
}

/// Shutdown starts while the connection of a finished request is on its way back to the pool
/// and its ping is never answered. The server stops at once, the return's deadline frees the
/// slot, and the pool closes within the shutdown deadline. The server is composed as
/// `api::serve` composes it: graceful shutdown of Axum, then `pool.close()`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutdown_during_a_stalled_return_finishes_within_its_deadline() {
    if reexec_without_pg_environment(
        "auth_http::shutdown_during_a_stalled_return_finishes_within_its_deadline",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, _admin) = migrated(&db).await;
    let key = issue(&owner, "client", None).await;
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let probe = Probe {
        store: PostgresStore::new(pool.clone()).unwrap(),
        handled: Arc::default(),
        performed: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(
        axum::serve(listener, protected_router(probe))
            .with_graceful_shutdown(async move {
                let _ = stopped.await;
            })
            .into_future(),
    );
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );
    all_idle(&pool).await;

    let holds = db.proxy.holds();
    db.proxy.stall_next_return_ping();
    assert_eq!(
        send(address, "GET", "/whoami", &[bearer(&key)])
            .await
            .status,
        200
    );
    let returned = Instant::now();
    poll("the held return ping", || async {
        (db.proxy.holds() > holds).then_some(())
    })
    .await;
    assert!(!db.proxy.return_ping_fault_pending());
    assert_eq!(pool.size(), 1);

    let started = Instant::now();
    stop.send(()).unwrap();
    timeout(api::SHUTDOWN_TIMEOUT, async {
        server.await.unwrap().unwrap();
        let stopped = started.elapsed();
        pool.close().await;
        eprintln!(
            "shutdown during a stalled return: server stopped after {stopped:?}, pool closed \
             after {:?} ({:?} after the return started)",
            started.elapsed(),
            returned.elapsed()
        );
    })
    .await
    .expect("shutdown exceeded its deadline");
    assert!(pool.is_closed());
    assert!(returned.elapsed() < RETURN_TIMEOUT + Duration::from_secs(1));
    db.proxy.resume_responses();
}

/// The production router is unchanged: it serves only the public health checks, starts with
/// no API key, and has no protected or test route.
#[tokio::test]
async fn the_production_router_has_only_the_public_health_checks() {
    if reexec_without_pg_environment(
        "auth_http::the_production_router_has_only_the_public_health_checks",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    assert_eq!(
        crate::support::scalar_i64(&admin, "SELECT count(*) FROM api_keys").await,
        0
    );
    let pool = storage::connect(&db.config(PASSWORD), 2).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(api::serve(listener, pool, async {
        stopped.await.unwrap();
        Instant::now() + api::SHUTDOWN_TIMEOUT
    }));
    assert_status(request(address, "/health").await.unwrap(), 200, "ok");
    assert_status(request(address, "/ready").await.unwrap(), 200, "ready");

    let connection = add_connection(&owner, "C1").await;
    let key = issue(&owner, "client", None).await;
    owner
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Read, Refresh]))
        .await
        .unwrap();
    for (method, path) in [
        ("GET", format!("/connections/{connection}/data")),
        ("POST", format!("/connections/{connection}/refresh")),
        ("GET", "/whoami".to_owned()),
    ] {
        let reply = send(address, method, &path, &[bearer(&key)]).await;
        assert_eq!(reply.status, 404, "{path}");
        assert!(reply.header("www-authenticate").is_none(), "{path}");
    }
    let reply = send(address, "GET", "/health", &[bearer(&key)]).await;
    assert_eq!((reply.status, reply.body), (200, json!({"status": "ok"})));
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// Collects every log line written by the subscriber of this test's thread.
#[derive(Clone, Default)]
struct Captured(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Every target at TRACE, on the one thread that runs the server and its requests, in a process
/// that runs no other test: allowed, refused, timed out and failed checks log neither the key
/// nor its hash nor the header.
#[tokio::test]
async fn logs_at_trace_never_contain_the_key_or_its_hash() {
    if reexec_alone("auth_http::logs_at_trace_never_contain_the_key_or_its_hash") {
        return;
    }
    let db = Cluster::start_new();
    let (owner, admin) = migrated(&db).await;
    let connection = add_connection(&owner, "C1").await;
    let key = issue(&owner, "client", None).await;
    let other = issue(&owner, "other", None).await;
    for key in [&key, &other] {
        owner
            .grant_api_key_permissions(key.id(), connection, &permissions(&[Read]))
            .await
            .unwrap();
    }
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(captured.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let pool = storage::connect(&db.config(PASSWORD), 2).await.unwrap();
    let (address, _probe) = serve_protected(PostgresStore::new(pool).unwrap()).await;
    let path = format!("/connections/{connection}/data");
    let text = key_text(&key).to_owned();
    let wrong = format!("{}{}", &text[..40], "A".repeat(43));

    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        200
    );
    let refresh = format!("/connections/{connection}/refresh");
    assert_eq!(
        send(address, "POST", &refresh, &[bearer(&key)])
            .await
            .status,
        403
    );
    let reply = send(
        address,
        "GET",
        &path,
        &[format!("Authorization: Bearer {wrong}")],
    )
    .await;
    assert_eq!(reply.status, 401);
    db.proxy
        .inject_statement_fault("SELECT key_hash", StatementFault::StallResponses);
    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        503
    );
    db.proxy.resume_responses();
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "ALTER TABLE api_keys DROP CONSTRAINT api_keys_key_hash_check; \
             UPDATE api_keys SET key_hash = substring(key_hash from 1 for 31) \
             WHERE api_key_id = '{}'",
            key.id()
        )),
    )
    .await;
    assert_eq!(
        send(address, "GET", &path, &[bearer(&key)]).await.status,
        500
    );
    // A valid hash next to an expiry Rust cannot decode.
    execute(
        &admin,
        sqlx::AssertSqlSafe(format!(
            "UPDATE api_keys SET expires_at = 'infinity' WHERE api_key_id = '{}'",
            other.id()
        )),
    )
    .await;
    let reply = send(address, "GET", &path, &[bearer(&other)]).await;
    assert_eq!(
        (reply.status, &reply.body),
        (500, &error("internal_error", "Internal server error."))
    );

    let logs = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(
        logs.contains("access check could not reach PostgreSQL"),
        "{logs}"
    );
    assert!(
        logs.contains("access check found invalid stored data"),
        "{logs}"
    );
    let hex = |key: &ApiKeySecret| -> String {
        key.hash()
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };
    let other_text = key_text(&other);
    for secret in [
        &text[40..],
        &wrong[40..],
        &other_text[40..],
        &hex(&key),
        &hex(&other),
        "Bearer ie_",
    ] {
        assert!(!logs.contains(secret), "the logs contain a secret");
    }
    assert!(!logs.to_lowercase().contains("authorization:"));
}
