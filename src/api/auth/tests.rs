use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{
    Extension, Router,
    http::{HeaderName, header::ALLOW},
    middleware,
    routing::get,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use super::*;
use crate::{domain::ConnectionId, storage::StorageError};

const KEY: &str =
    "ie_0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn headers(values: &[&str]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for value in values {
        headers.append(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
    }
    headers
}

#[test]
fn the_bearer_scheme_is_case_insensitive_and_followed_by_spaces() {
    for value in ["Bearer t", "bearer t", "BEARER t", "bEaReR    t"] {
        assert_eq!(bearer_token(&headers(&[value])), Some(&b"t"[..]), "{value}");
    }
    let key = format!("Bearer {KEY}");
    let map = headers(&[&key]);
    let token = bearer_token(&map).unwrap();
    assert_eq!(
        PresentedApiKey::parse(token).unwrap().id().to_string(),
        &KEY[3..39]
    );
}

#[test]
fn other_authorization_forms_are_refused() {
    let key = format!("Bearer {KEY}");
    for values in [
        &[][..],
        &[key.as_str(), key.as_str()],
        &["Bearer"],
        &["Bearer "],
        &[&format!("Bearer{KEY}")],
        &[&format!("Bearer\t{KEY}")],
        &[&format!("Basic {KEY}")],
        &[&format!("Token {KEY}")],
        &[&format!("Bearer: {KEY}")],
        &[KEY],
    ] {
        let map = headers(values);
        let token = bearer_token(&map);
        assert!(
            token.is_none_or(|token| PresentedApiKey::parse(token).is_err()),
            "{values:?}"
        );
    }
    // Values whose token is not exactly one canonical key.
    for value in [
        format!("Bearer {KEY} {KEY}"),
        format!("Bearer {KEY},{KEY}"),
        format!("Bearer {KEY} "),
        format!("Bearer {}", &KEY[..82]),
        format!("Bearer {}", KEY.to_uppercase()),
    ] {
        let map = headers(&[&value]);
        let token = bearer_token(&map).unwrap();
        assert!(PresentedApiKey::parse(token).is_err(), "{value}");
    }
}

async fn body(error: ApiError) -> (StatusCode, HeaderMap, serde_json::Value) {
    let response = error.into_response();
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, 1024).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&bytes).unwrap(),
    )
}

#[tokio::test]
async fn errors_follow_the_json_contract() {
    for (error, status, code, message) in [
        (ApiError::BadRequest, 400, "bad_request", "Invalid request."),
        (
            ApiError::Unauthorized,
            401,
            "unauthorized",
            "Invalid or missing API key.",
        ),
        (ApiError::Forbidden, 403, "forbidden", "Permission denied."),
        (ApiError::NotFound, 404, "not_found", "Resource not found."),
        (
            ApiError::MethodNotAllowed,
            405,
            "method_not_allowed",
            "Method not allowed.",
        ),
        (
            ApiError::Internal,
            500,
            "internal_error",
            "Internal server error.",
        ),
        (
            ApiError::ServiceUnavailable,
            503,
            "service_unavailable",
            "Service unavailable.",
        ),
    ] {
        let (actual, headers, json) = body(error).await;
        assert_eq!(actual.as_u16(), status);
        assert_eq!(
            json,
            serde_json::json!({"error": {"code": code, "message": message}})
        );
        assert_eq!(headers["content-type"], "application/json");
        let challenge = headers.get(WWW_AUTHENTICATE);
        if error == ApiError::Unauthorized {
            assert_eq!(challenge.unwrap(), "Bearer");
        } else {
            assert!(challenge.is_none(), "{error:?}");
        }
    }
}

#[test]
fn access_errors_map_to_the_http_contract() {
    for (error, expected) in [
        (
            AccessError::Denied(AccessDenied::InvalidKey),
            ApiError::Unauthorized,
        ),
        (
            AccessError::Denied(AccessDenied::NotFound),
            ApiError::NotFound,
        ),
        (
            AccessError::Denied(AccessDenied::Forbidden),
            ApiError::Forbidden,
        ),
        (AccessError::TimedOut, ApiError::ServiceUnavailable),
        (
            AccessError::Store(StoreError::Database(StorageError::AcquireTimeout)),
            ApiError::ServiceUnavailable,
        ),
        (
            AccessError::Store(StoreError::Database(StorageError::PoolClosed)),
            ApiError::ServiceUnavailable,
        ),
        (
            AccessError::Store(StoreError::Database(StorageError::Io(
                std::io::ErrorKind::ConnectionReset,
            ))),
            ApiError::ServiceUnavailable,
        ),
        (
            AccessError::Store(StoreError::Database(StorageError::Failed)),
            ApiError::ServiceUnavailable,
        ),
        (
            AccessError::Store(StoreError::InvalidStoredData {
                table: "api_keys",
                reason: None,
            }),
            ApiError::Internal,
        ),
        (
            AccessError::Store(StoreError::InvariantViolation("x")),
            ApiError::Internal,
        ),
    ] {
        assert_eq!(ApiError::from(error), expected);
    }
}

/// A protected route on a store whose pool is closed: any check that reaches PostgreSQL fails.
async fn serve_protected(calls: Arc<AtomicUsize>) -> SocketAddr {
    let pool = PgPoolOptions::new().connect_lazy_with(PgConnectOptions::new_without_pgpass());
    pool.close().await;
    let store = PostgresStore::new(pool).unwrap();
    let router = Router::new()
        .route(
            "/connections/{id}",
            get(
                move |Extension(_): Extension<AuthenticatedKey>| async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    "reached"
                },
            )
            .post(|| async { "reached" }),
        )
        .route_layer(middleware::from_fn_with_state(store, authenticate))
        .method_not_allowed_fallback(method_not_allowed)
        .fallback(not_found);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

struct Reply {
    status: u16,
    headers: Vec<(HeaderName, String)>,
    body: serde_json::Value,
}

impl Reply {
    fn header(&self, name: &HeaderName) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

async fn send(address: SocketAddr, method: &str, path: &str, extra: &[&str]) -> Reply {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for header in extra {
        request.push_str(header);
        request.push_str("\r\n");
    }
    request.push_str("Content-Length: 0\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    let mut lines = head.lines();
    let status = lines.next().unwrap()[9..12].parse().unwrap();
    let headers = lines
        .map(|line| {
            let (name, value) = line.split_once(": ").unwrap();
            (
                HeaderName::from_bytes(name.as_bytes()).unwrap(),
                value.to_owned(),
            )
        })
        .collect();
    Reply {
        status,
        headers,
        body: serde_json::from_str(body).unwrap(),
    }
}

fn error(code: &str) -> serde_json::Value {
    let message = match code {
        "unauthorized" => "Invalid or missing API key.",
        "not_found" => "Resource not found.",
        "method_not_allowed" => "Method not allowed.",
        "service_unavailable" => "Service unavailable.",
        _ => unreachable!(),
    };
    serde_json::json!({"error": {"code": code, "message": message}})
}

#[tokio::test]
async fn route_and_method_are_decided_before_authentication() {
    let calls = Arc::new(AtomicUsize::new(0));
    let address = serve_protected(calls.clone()).await;
    let id = ConnectionId::generate();

    let reply = send(address, "GET", "/unknown", &[]).await;
    assert_eq!((reply.status, &reply.body), (404, &error("not_found")));
    assert!(reply.header(&WWW_AUTHENTICATE).is_none());

    let reply = send(address, "DELETE", &format!("/connections/{id}"), &[]).await;
    assert_eq!(reply.status, 405);
    assert_eq!(reply.body, error("method_not_allowed"));
    assert_eq!(reply.header(&ALLOW), Some("GET,HEAD,POST"));
    assert!(reply.header(&WWW_AUTHENTICATE).is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn bad_credentials_are_refused_before_the_handler_and_the_database() {
    let calls = Arc::new(AtomicUsize::new(0));
    let address = serve_protected(calls.clone()).await;
    let path = format!("/connections/{}", ConnectionId::generate());
    let key = format!("Authorization: Bearer {KEY}");
    for extra in [
        &[][..],
        &["Authorization: Bearer"],
        &["Authorization: Basic dXNlcjpwYXNz"],
        &[&format!("Authorization: Bearer {}", &KEY[..82])],
        &[&format!("Authorization: Bearer {KEY} {KEY}")],
        &[key.as_str(), key.as_str()],
        &[&format!("Cookie: api_key={KEY}")],
        &[&format!("X-API-Key: {KEY}")],
    ] {
        // The pool is closed, so a 401 here means the database was not asked.
        let reply = send(address, "GET", &path, extra).await;
        assert_eq!(reply.status, 401, "{extra:?}");
        assert_eq!(reply.body, error("unauthorized"));
        assert_eq!(reply.header(&WWW_AUTHENTICATE), Some("Bearer"));
    }
    let reply = send(address, "GET", &format!("{path}?api_key={KEY}"), &[]).await;
    assert_eq!(reply.status, 401);

    // A well-formed key reaches the database, which cannot answer.
    let reply = send(address, "GET", &path, &[&key]).await;
    assert_eq!(
        (reply.status, &reply.body),
        (503, &error("service_unavailable"))
    );
    assert!(reply.header(&WWW_AUTHENTICATE).is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
