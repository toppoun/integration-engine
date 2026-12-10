//! API key authentication for protected routes, and the JSON error contract of business APIs.
//!
//! [`authenticate`] is an Axum middleware for `middleware::from_fn_with_state` with a
//! [`PostgresStore`]. Attached with `Router::route_layer`, it runs only after the route and the
//! method matched, so an unknown path is 404 and a wrong method 405 before any key is checked.
//! On success the handler finds an [`AuthenticatedKey`] in the request extensions and no
//! `Authorization` header. Authentication only admits the request: handlers authorize every
//! operation again through Storage, which checks the key once more.

use axum::{
    Json,
    extract::{Request, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{AUTHORIZATION, WWW_AUTHENTICATE},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{
    domain::AccessDenied,
    security::{AuthenticatedKey, PresentedApiKey},
    storage::{AccessError, PostgresStore, StoreError},
};

const SCHEME: &[u8] = b"Bearer";

/// Errors of business APIs, as `{"error":{"code":"...","message":"..."}}` with a fixed code
/// and message per status. Internal causes are logged, never sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiError {
    BadRequest,
    /// The key is missing, malformed, unknown, wrong, revoked or expired. These are not told
    /// apart.
    Unauthorized,
    /// The key holds a permission on the connection, but not the one the operation needs.
    Forbidden,
    /// No such route, or no such connection for this key: a connection the key holds no
    /// permission on is reported as if it did not exist.
    NotFound,
    MethodNotAllowed,
    Internal,
    ServiceUnavailable,
}

impl ApiError {
    fn parts(self) -> (StatusCode, &'static str, &'static str) {
        match self {
            Self::BadRequest => (StatusCode::BAD_REQUEST, "bad_request", "Invalid request."),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Invalid or missing API key.",
            ),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden", "Permission denied."),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found."),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "Method not allowed.",
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "Internal server error.",
            ),
            Self::ServiceUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
                "Service unavailable.",
            ),
        }
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: &'static str,
    message: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = self.parts();
        let mut response = (
            status,
            Json(ErrorBody {
                error: ErrorDetail { code, message },
            }),
        )
            .into_response();
        if self == Self::Unauthorized {
            response
                .headers_mut()
                .insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        response
    }
}

/// Denials map to 401, 404 and 403. A database that cannot answer, or not in time, is 503;
/// stored data that breaks an invariant is 500. The cause of a 5xx is logged here.
impl From<AccessError> for ApiError {
    fn from(error: AccessError) -> Self {
        match error {
            AccessError::Denied(AccessDenied::InvalidKey) => Self::Unauthorized,
            AccessError::Denied(AccessDenied::NotFound) => Self::NotFound,
            AccessError::Denied(AccessDenied::Forbidden) => Self::Forbidden,
            AccessError::TimedOut | AccessError::Store(StoreError::Database(_)) => {
                tracing::warn!(error = ?error, "access check could not reach PostgreSQL");
                Self::ServiceUnavailable
            }
            AccessError::Store(_) => {
                tracing::error!(error = ?error, "access check found invalid stored data");
                Self::Internal
            }
        }
    }
}

/// Authenticates the request's API key; see the module documentation.
pub async fn authenticate(
    State(store): State<PostgresStore>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(key) =
        bearer_token(request.headers()).and_then(|token| PresentedApiKey::parse(token).ok())
    else {
        return ApiError::Unauthorized.into_response();
    };
    let subject = match store.authenticate(&key).await {
        Ok(subject) => subject,
        Err(error) => return ApiError::from(error).into_response(),
    };
    request.headers_mut().remove(AUTHORIZATION);
    request.extensions_mut().insert::<AuthenticatedKey>(subject);
    next.run(request).await
}

/// The token of the request's only `Authorization` header: the `Bearer` scheme in any ASCII
/// case, one or more spaces, then the rest of the value. The caller checks the token's form.
/// No other place of a request is read for credentials.
fn bearer_token(headers: &HeaderMap) -> Option<&[u8]> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let (Some(value), None) = (values.next(), values.next()) else {
        return None;
    };
    let (scheme, rest) = value.as_bytes().split_at_checked(SCHEME.len())?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let spaces = rest.iter().take_while(|&&byte| byte == b' ').count();
    (spaces > 0).then(|| &rest[spaces..])
}

/// A fallback for paths that match no route.
pub async fn not_found() -> ApiError {
    ApiError::NotFound
}

/// A fallback for a matched path with another method. Axum keeps the `Allow` header.
pub async fn method_not_allowed() -> ApiError {
    ApiError::MethodNotAllowed
}

#[cfg(test)]
mod tests;
