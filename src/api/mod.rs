use std::{future::Future, io, time::Duration};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::Serialize;
use sqlx::PgPool;
use thiserror::Error;
use tokio::{
    net::TcpListener,
    sync::oneshot,
    time::{Instant, timeout, timeout_at},
};

use crate::storage;

mod auth;
pub use auth::{ApiError, authenticate, method_not_allowed, not_found};

pub const READY_TIMEOUT: Duration = Duration::from_secs(2);
pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Serialize)]
struct Status {
    status: &'static str,
}

fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .with_state(pool)
}

async fn health() -> Json<Status> {
    Json(Status { status: "ok" })
}

async fn ready(State(pool): State<PgPool>) -> (StatusCode, Json<Status>) {
    match timeout(READY_TIMEOUT, storage::check(&pool)).await {
        Ok(Ok(())) => (StatusCode::OK, Json(Status { status: "ready" })),
        Ok(Err(_)) | Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Status {
                status: "not_ready",
            }),
        ),
    }
}

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("could not register shutdown signal handlers")]
    Signal(#[source] io::Error),
    #[error("HTTP server failed")]
    Serve(#[source] io::Error),
    #[error("graceful shutdown exceeded {SHUTDOWN_TIMEOUT:?}")]
    ShutdownTimeout,
}

#[cfg(unix)]
pub fn shutdown_signal() -> Result<impl Future<Output = ()> + Send + 'static, ServerError> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt()).map_err(ServerError::Signal)?;
    let mut terminate = signal(SignalKind::terminate()).map_err(ServerError::Signal)?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
}

#[cfg(windows)]
pub fn shutdown_signal() -> Result<impl Future<Output = ()> + Send + 'static, ServerError> {
    let mut interrupt = tokio::signal::windows::ctrl_c().map_err(ServerError::Signal)?;
    Ok(async move {
        interrupt.recv().await;
    })
}

pub async fn serve(
    listener: TcpListener,
    pool: PgPool,
    shutdown: impl Future<Output = Instant>,
) -> Result<(), ServerError> {
    serve_with_router(listener, router(pool.clone()), pool, shutdown).await
}

async fn serve_with_router(
    listener: TcpListener,
    router: Router,
    pool: PgPool,
    shutdown: impl Future<Output = Instant>,
) -> Result<(), ServerError> {
    let (stop, stopped) = oneshot::channel();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        let _ = stopped.await;
    });
    let server = server.into_future();
    tokio::pin!(server);

    let (completed, deadline) = tokio::select! {
        result = &mut server => (Some(result), Instant::now() + SHUTDOWN_TIMEOUT),
        deadline = shutdown => {
            let _ = stop.send(());
            (None, deadline)
        }
    };

    timeout_at(deadline, async {
        let result = match completed {
            Some(result) => result,
            None => server.await,
        };
        pool.close().await;
        result.map_err(ServerError::Serve)
    })
    .await
    .map_err(|_| ServerError::ShutdownTimeout)?
}

#[cfg(test)]
mod tests;
