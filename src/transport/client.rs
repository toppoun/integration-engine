//! The reqwest client's configuration, the `Authorization` header and body reading
//! (spec 3.2, 3.9, chapter 4).

use reqwest::{ClientBuilder, Response, header::HeaderValue, redirect::Policy};

use tokio::time::Instant;

use super::{
    AttemptReport, BodyBudget, Limits, MaxConcurrentRequests, TransportErrorKind, classify,
    deadline::{self, Timed},
};
use crate::security::{ExternalAccessToken, erase};

const USER_AGENT: &str = concat!("integration-engine/", env!("CARGO_PKG_VERSION"));

/// The approved configuration. Production builds it as is; `cfg(test)` code may add a test
/// CA, a resolver or plain HTTP on top.
pub(super) fn builder(max: MaxConcurrentRequests, limits: &Limits) -> ClientBuilder {
    reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(Policy::none())
        .http1_only()
        .connect_timeout(limits.connect_timeout)
        .retry(reqwest::retry::never())
        .user_agent(USER_AGENT)
        .referer(false)
        .pool_max_idle_per_host(max.as_usize())
        .pool_idle_timeout(limits.pool_idle_timeout)
}

/// `Bearer <token>`, marked sensitive. Built in a buffer that has exactly the room it needs,
/// so it never reallocates, and that is erased before it is freed. `HeaderValue` keeps its
/// own copy, which IE cannot erase. `None` only if the token is not a valid header value,
/// which its validation rules out.
pub(super) fn authorization(token: &ExternalAccessToken) -> Option<HeaderValue> {
    const SCHEME: &[u8] = b"Bearer ";
    let secret = token.expose();
    let mut buffer = Vec::with_capacity(SCHEME.len() + secret.len());
    buffer.extend_from_slice(SCHEME);
    buffer.extend_from_slice(secret);
    let value = HeaderValue::from_bytes(&buffer);
    erase(&mut buffer);
    let mut value = value.ok()?;
    value.set_sensitive(true);
    Some(value)
}

pub(super) enum BodyRead {
    Complete(Vec<u8>),
    /// Over the limit of one response (32 MiB for 2xx, 64 KiB otherwise).
    OverResponseLimit,
    /// Over what is left of the resource's budget.
    OverResourceLimit,
    Failed(TransportErrorKind),
}

/// Reads the body within `response_limit` and the budget, by the attempt's deadline: the
/// same instant that bounded `send`. Every chunk read counts toward `body_bytes_read`; a
/// chunk is stored, counted toward `body_bytes_stored` and taken from the budget only when
/// it fits. A chunk that does not fit ends the read and is dropped.
///
/// By the deadline (R2-M1): no chunk is asked for once it has passed. A chunk obtained
/// late counts toward `body_bytes_read` only: it is not stored, `body_bytes_stored` and the
/// budget do not change, and what was stored before stays charged. The read is then a
/// timeout, whatever the limits would say of the late chunk: they apply to bytes that may
/// be stored, and a late chunk may not. The end of the body seen late is a timeout too.
pub(super) async fn read_body(
    mut response: Response,
    response_limit: u64,
    attempt_deadline: Instant,
    budget: &mut BodyBudget,
    report: &mut AttemptReport,
) -> BodyRead {
    if let Some(length) = response.content_length()
        && let Some(over) = over_limit(0, length, response_limit, budget.remaining)
    {
        return over;
    }
    // The buffer never grows past the bytes this response may store.
    let capacity_limit = to_usize(response_limit.min(budget.remaining));
    let mut body = Vec::with_capacity(
        response
            .content_length()
            .map_or(0, to_usize)
            .min(capacity_limit),
    );
    loop {
        let (chunk, late) = match deadline::before(attempt_deadline, response.chunk()).await {
            Timed::InTime(Ok(Some(chunk))) => (chunk, false),
            Timed::Late(Ok(Some(chunk))) => (chunk, true),
            Timed::InTime(Ok(None)) => return BodyRead::Complete(body),
            Timed::Late(Ok(None)) | Timed::Expired => {
                return BodyRead::Failed(TransportErrorKind::Timeout);
            }
            // An error is no success, in time or not: it is classified as it is.
            Timed::InTime(Err(error)) | Timed::Late(Err(error)) => {
                return BodyRead::Failed(classify::classify(&error));
            }
        };
        let length = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        report.body_bytes_read = report.body_bytes_read.saturating_add(length);
        if late {
            return BodyRead::Failed(TransportErrorKind::Timeout);
        }
        let stored = u64::try_from(body.len()).unwrap_or(u64::MAX);
        if let Some(over) = over_limit(stored, length, response_limit, budget.remaining) {
            return over;
        }
        reserve_within(&mut body, chunk.len(), capacity_limit);
        body.extend_from_slice(&chunk);
        report.body_bytes_stored += length;
        budget.charge(length);
    }
}

/// Whether `length` more bytes after `stored` break a limit; the response's limit first.
/// Exactly at a limit is within it; an overflow is over it.
fn over_limit(stored: u64, length: u64, response_limit: u64, remaining: u64) -> Option<BodyRead> {
    match stored.checked_add(length) {
        Some(total) if total <= response_limit => {
            (length > remaining).then_some(BodyRead::OverResourceLimit)
        }
        _ => Some(BodyRead::OverResponseLimit),
    }
}

fn to_usize(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Grows `body` for `additional` bytes by doubling, but never past `limit`. The caller has
/// checked that the bytes fit within `limit`.
fn reserve_within(body: &mut Vec<u8>, additional: usize, limit: usize) {
    let needed = body.len().saturating_add(additional);
    if needed > body.capacity() {
        let target = needed.max(body.capacity().saturating_mul(2)).min(limit);
        body.reserve_exact(target.max(needed) - body.len());
    }
}

#[cfg(test)]
mod tests;
