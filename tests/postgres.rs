#[path = "postgres/cluster.rs"]
mod cluster;
mod common;
#[path = "postgres/concurrency.rs"]
mod concurrency;
#[path = "postgres/migration.rs"]
mod migration;
#[path = "postgres/migration_cli.rs"]
mod migration_cli;
#[path = "postgres/proxy.rs"]
mod proxy;
#[path = "postgres/repository.rs"]
mod repository;
#[path = "postgres/shutdown.rs"]
mod shutdown;
#[path = "postgres/support.rs"]
mod support;

use std::{
    env, fs, io,
    net::{SocketAddr, TcpListener},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use cluster::{Cluster, PASSWORD};
use common::ie_command;
use integration_engine::{
    api,
    storage::{self, StorageError},
};
use serde_json::{Value, json};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tempfile::tempdir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Instant, sleep, timeout},
};

const WRONG_PASSWORD: &str = "phase1-invalid-password";

#[tokio::test]
async fn storage_connects_and_reports_authentication_failure() {
    if reexec_without_pg_environment("storage_connects_and_reports_authentication_failure") {
        return;
    }
    let db = Cluster::start_new();
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    storage::check(&pool).await.unwrap();
    pool.close().await;

    let err = storage::connect(&db.config(WRONG_PASSWORD), 1)
        .await
        .unwrap_err();
    assert_eq!(err, StorageError::Authentication);
    assert!(!format!("{err:?} {err}").contains(WRONG_PASSWORD));
}

#[tokio::test]
async fn acquire_and_readiness_have_distinct_timeouts() {
    if reexec_without_pg_environment("acquire_and_readiness_have_distinct_timeouts") {
        return;
    }
    let db = Cluster::start_new();
    let pool = storage::connect(&db.config(PASSWORD), 1).await.unwrap();
    let connection = pool.acquire().await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(api::serve(listener, pool.clone(), async {
        stopped.await.unwrap();
        Instant::now() + api::SHUTDOWN_TIMEOUT
    }));

    let db_check = async {
        let start = Instant::now();
        assert_eq!(
            storage::check(&pool).await,
            Err(StorageError::AcquireTimeout)
        );
        assert!(start.elapsed() >= storage::ACQUIRE_TIMEOUT);
    };
    let http_check = async {
        let start = Instant::now();
        assert_status(request(address, "/ready").await.unwrap(), 503, "not_ready");
        assert!(start.elapsed() >= api::READY_TIMEOUT);
        assert!(start.elapsed() < storage::ACQUIRE_TIMEOUT);
        assert_status(request(address, "/health").await.unwrap(), 200, "ok");
    };
    timeout(Duration::from_secs(8), async {
        tokio::join!(db_check, http_check)
    })
    .await
    .unwrap();
    drop(connection);
    assert_status(request(address, "/ready").await.unwrap(), 200, "ready");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[tokio::test]
async fn readiness_times_out_waiting_for_query_response() {
    if reexec_without_pg_environment("readiness_times_out_waiting_for_query_response") {
        return;
    }
    let db = Cluster::start_new();
    // With the one connection already established, SQLx skips the acquisition ping.
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .test_before_acquire(false)
        .connect_with(db.url(PASSWORD).parse::<PgConnectOptions>().unwrap())
        .await
        .unwrap();
    drop(pool.acquire().await.unwrap());
    timeout(Duration::from_secs(2), async {
        while pool.num_idle() != 1 {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(api::serve(listener, pool, async {
        stopped.await.unwrap();
        Instant::now() + api::SHUTDOWN_TIMEOUT
    }));
    db.proxy.pause_responses();
    let started = Instant::now();
    let response = request(address, "/ready").await.unwrap();
    let elapsed = started.elapsed();
    assert!(
        db.proxy.response_blocked(),
        "no query response reached the proxy"
    );
    assert_status(response, 503, "not_ready");
    assert!((api::READY_TIMEOUT..api::READY_TIMEOUT + Duration::from_secs(1)).contains(&elapsed));
    eprintln!("/ready query response stalled: HTTP 503 in {elapsed:?}");
    assert_status(request(address, "/health").await.unwrap(), 200, "ok");
    db.proxy.resume_responses();
    assert_status(request(address, "/ready").await.unwrap(), 200, "ready");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[tokio::test]
async fn test_clusters_do_not_share_data() {
    if reexec_without_pg_environment("test_clusters_do_not_share_data") {
        return;
    }
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(Cluster::start_new);
        let second = Cluster::start_new();
        (first.join().unwrap(), second)
    });
    assert_ne!(first.proxy.address(), second.proxy.address());
    let first_pool = storage::connect(&first.config(PASSWORD), 1).await.unwrap();
    let second_pool = storage::connect(&second.config(PASSWORD), 1).await.unwrap();
    sqlx::query("CREATE TABLE isolation_probe (id integer)")
        .execute(&first_pool)
        .await
        .unwrap();
    for (pool, expected) in [(&first_pool, true), (&second_pool, false)] {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT to_regclass('public.isolation_probe') IS NOT NULL",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(exists, expected);
        pool.close().await;
    }
}

#[test]
fn doctor_succeeds_and_reports_database_failure() {
    let db = Cluster::start_new();
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join(".env"),
        format!("IE_DATABASE_URL={}\n", db.url(PASSWORD)),
    )
    .unwrap();
    migrate_with_cli(&db);
    let output = ie_command(dir.path()).arg("doctor").output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [
            "Configuration valid. PostgreSQL is reachable.",
            "Database migrations are up to date."
        ]
    );

    let output = ie_command(dir.path())
        .arg("doctor")
        .env("IE_DATABASE_URL", db.url(WRONG_PASSWORD))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("PostgreSQL authentication failed"),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
    assert!(!stderr.contains(WRONG_PASSWORD));
    assert!(!stderr.contains(PASSWORD));
    assert!(!stderr.contains("postgres://"));
}

#[test]
fn serve_fails_when_the_http_port_is_occupied() {
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let dir = tempdir().unwrap();
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let output = serve_command(dir.path(), &db, occupied.local_addr().unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("could not bind HTTP listener"), "{stderr}");
    assert!(!stderr.contains(PASSWORD));
}

#[tokio::test]
async fn serve_stays_alive_when_postgres_stops_and_recovers() {
    // Reserve the same TCP port number as the backend's private local socket.
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let mut db = Cluster::start_at_port(decoy.local_addr().unwrap().port());
    migrate_with_cli(&db);
    let http = available_address();
    let dir = tempdir().unwrap();
    let mut child = ServerProcess(serve_command(dir.path(), &db, http).spawn().unwrap());

    wait_until_ready(http).await;
    assert_status(request(http, "/health").await.unwrap(), 200, "ok");
    assert_eq!(request(http, "/api/v1/").await.unwrap().0, 404);
    db.stop();
    assert!(TcpListener::bind(db.proxy.address()).is_err());
    assert_status(request(http, "/health").await.unwrap(), 200, "ok");
    assert_status(request(http, "/ready").await.unwrap(), 503, "not_ready");
    assert!(matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));

    db.start();
    wait_until_ready(http).await;
    assert!(matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    assert!(child.0.try_wait().unwrap().is_none());
}

#[test]
fn inherited_pg_settings_are_isolated_from_test_connections() {
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "storage_connects_and_reports_authentication_failure",
            "--nocapture",
        ])
        .env("PGHOSTADDR", "127.0.0.1")
        .env("PGHOST", "127.0.0.1")
        .env("PGPORT", decoy.local_addr().unwrap().port().to_string())
        .env("PGUSER", "unexpected_user")
        .env("PGPASSWORD", "unexpected_password")
        .env("PGSSLMODE", "require")
        .env("PGOPTIONS", "-c unknown_variable=bad")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
}

fn reexec_without_pg_environment(test: &str) -> bool {
    let mut pg_keys = env::vars_os()
        .map(|(key, _)| key)
        .filter(|key| key.to_string_lossy().to_ascii_uppercase().starts_with("PG"))
        .peekable();
    if pg_keys.peek().is_none() {
        return false;
    }
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", test, "--nocapture"]);
    for key in pg_keys {
        command.env_remove(key);
    }
    assert!(command.status().unwrap().success());
    true
}

/// Applies the embedded migrations with `ie migrate`, as an operator does before `serve`.
fn migrate_with_cli(db: &Cluster) {
    let dir = tempdir().unwrap();
    let output = ie_command(dir.path())
        .arg("migrate")
        .env("IE_DATABASE_URL", db.url(PASSWORD))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn serve_command(dir: &Path, db: &Cluster, http: SocketAddr) -> Command {
    let mut cmd = ie_command(dir);
    cmd.arg("serve")
        .env("IE_DATABASE_URL", db.url(PASSWORD))
        .env("IE_SERVER_PORT", http.port().to_string())
        .stdout(Stdio::null());
    cmd
}

fn available_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

struct ServerProcess(Child);

impl Drop for ServerProcess {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

async fn request(address: SocketAddr, path: &str) -> io::Result<(u16, String)> {
    timeout(Duration::from_secs(4), async {
        let mut stream = TcpStream::connect(address).await?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await?;
        let mut response = String::new();
        stream.read_to_string(&mut response).await?;
        let (headers, body) = response
            .split_once("\r\n\r\n")
            .ok_or(io::ErrorKind::InvalidData)?;
        let status = headers
            .split_whitespace()
            .nth(1)
            .and_then(|value| value.parse().ok())
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok((status, body.to_owned()))
    })
    .await?
}

fn assert_status(response: (u16, String), code: u16, status: &str) {
    assert_eq!(response.0, code);
    assert_eq!(
        serde_json::from_str::<Value>(&response.1).unwrap(),
        json!({"status": status})
    );
}

async fn wait_until_ready(address: SocketAddr) {
    timeout(Duration::from_secs(12), async {
        loop {
            if let Ok(response @ (200, _)) = request(address, "/ready").await {
                assert_status(response, 200, "ready");
                return;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("ie did not become ready");
}
