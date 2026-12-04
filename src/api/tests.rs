use std::sync::Arc;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::Notify,
    task::JoinHandle,
};

use super::*;

fn lazy_pool() -> PgPool {
    PgPoolOptions::new().connect_lazy_with(PgConnectOptions::new_without_pgpass())
}

#[tokio::test]
async fn closed_pool_only_affects_readiness() {
    let pool = lazy_pool();
    pool.close().await;

    let Json(liveness) = health().await;
    assert_eq!(
        serde_json::to_value(liveness).unwrap(),
        serde_json::json!({"status": "ok"})
    );
    let (code, Json(readiness)) = ready(State(pool)).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        serde_json::to_value(readiness).unwrap(),
        serde_json::json!({"status": "not_ready"})
    );
}

#[tokio::test]
async fn shutdown_stops_accepting_then_drains_requests_and_closes_pool() {
    let mut request = BlockingRequest::start().await;
    let address = request.client.peer_addr().unwrap();
    request.stop.send(()).unwrap();
    timeout(Duration::from_secs(2), async {
        while matches!(
            timeout(Duration::from_millis(300), TcpStream::connect(address)).await,
            Ok(Ok(_))
        ) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("listener still accepting connections");

    assert!(!request.server.is_finished());
    assert!(!request.pool.is_closed());
    request.release.notify_one();
    let mut response = String::new();
    timeout(
        Duration::from_secs(2),
        request.client.read_to_string(&mut response),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    request.server.await.unwrap().unwrap();
    assert!(request.pool.is_closed());
}

#[tokio::test]
async fn shutdown_times_out_with_an_unfinished_request() {
    let request = BlockingRequest::start().await;
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    request.stop.send(()).unwrap();
    let result = request.server.await.unwrap();
    assert!(matches!(result, Err(ServerError::ShutdownTimeout)));
    assert!(
        (SHUTDOWN_TIMEOUT..SHUTDOWN_TIMEOUT + Duration::from_millis(50))
            .contains(&started.elapsed())
    );
}

struct BlockingRequest {
    server: JoinHandle<Result<(), ServerError>>,
    client: TcpStream,
    pool: PgPool,
    stop: oneshot::Sender<()>,
    release: Arc<Notify>,
}

impl BlockingRequest {
    async fn start() -> Self {
        let pool = lazy_pool();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let router = Router::new().route(
            "/",
            get({
                let entered = entered.clone();
                let release = release.clone();
                move || async move {
                    entered.notify_one();
                    release.notified().await;
                    StatusCode::OK
                }
            }),
        );
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(serve_with_router(listener, router, pool.clone(), async {
            stopped.await.unwrap();
            Instant::now() + SHUTDOWN_TIMEOUT
        }));
        let mut client = TcpStream::connect(address).await.unwrap();
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        Self {
            server,
            client,
            pool,
            stop,
            release,
        }
    }
}
