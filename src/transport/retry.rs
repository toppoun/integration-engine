//! Retry decisions and `Retry-After` (spec 3.6).

use std::time::{Duration, SystemTime};

use reqwest::{
    StatusCode,
    header::{DATE, HeaderMap, RETRY_AFTER},
};
use tokio::time::Instant;

use super::{Limits, Stage, StopReason, TransportErrorKind};

/// Attempts per page, the first one included.
pub(super) const MAX_ATTEMPTS: usize = 3;

/// The form of a response's `Retry-After`, for the report and logs. A missing header has
/// none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryAfterKind {
    Seconds,
    Date,
    /// Well formed, but beyond what IE can represent: past `u64` seconds, or too far to add
    /// to the time the response arrived.
    Unrepresentable,
    /// Malformed, empty, ambiguous or repeated.
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetryAfter {
    Missing,
    /// The wait the server asked for; the kind is `Seconds` or `Date`.
    Valid(Duration, RetryAfterKind),
    Unrepresentable,
    Invalid,
}

impl RetryAfter {
    /// `received` is the wall clock when the response arrived, used for an HTTP date when
    /// the response has no single valid `Date`; `received_at` is the same moment on the
    /// monotonic clock. A wait that cannot be added to `received_at` is `Unrepresentable`,
    /// so the report, the logs and a 429's cooldown all see the same value (L1).
    pub(super) fn parse(headers: &HeaderMap, received: SystemTime, received_at: Instant) -> Self {
        match Self::parse_value(headers, received) {
            Self::Valid(wait, _) if received_at.checked_add(wait).is_none() => {
                Self::Unrepresentable
            }
            parsed => parsed,
        }
    }

    fn parse_value(headers: &HeaderMap, received: SystemTime) -> Self {
        let mut values = headers.get_all(RETRY_AFTER).iter();
        let Some(value) = values.next() else {
            return Self::Missing;
        };
        if values.next().is_some() {
            return Self::Invalid;
        }
        let Ok(text) = value.to_str() else {
            return Self::Invalid;
        };
        let text = trim(text);
        if text.is_empty() {
            return Self::Invalid;
        }
        if text.bytes().all(|byte| byte.is_ascii_digit()) {
            // Only digits, so the parse fails only when the number is beyond `u64`.
            return match text.parse::<u64>() {
                Ok(seconds) => Self::Valid(Duration::from_secs(seconds), RetryAfterKind::Seconds),
                Err(_) => Self::Unrepresentable,
            };
        }
        let Ok(at) = httpdate::parse_http_date(text) else {
            return Self::Invalid;
        };
        // The server's clock when it has one, so clock skew does not shorten the wait.
        let now = server_date(headers).unwrap_or(received);
        let wait = at.duration_since(now).unwrap_or(Duration::ZERO);
        Self::Valid(wait, RetryAfterKind::Date)
    }

    pub(super) fn kind(self) -> Option<RetryAfterKind> {
        match self {
            Self::Missing => None,
            Self::Valid(_, kind) => Some(kind),
            Self::Unrepresentable => Some(RetryAfterKind::Unrepresentable),
            Self::Invalid => Some(RetryAfterKind::Invalid),
        }
    }

    /// The Connection's cooldown after a 429 with this `Retry-After`. `None` means until
    /// the process restarts.
    pub(super) fn cooldown(self, default: Duration) -> Option<Duration> {
        match self {
            Self::Valid(wait, _) => Some(wait),
            Self::Missing | Self::Invalid => Some(default),
            Self::Unrepresentable => None,
        }
    }
}

fn trim(text: &str) -> &str {
    text.trim_matches(|c| c == ' ' || c == '\t')
}

fn server_date(headers: &HeaderMap) -> Option<SystemTime> {
    let mut values = headers.get_all(DATE).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    httpdate::parse_http_date(trim(value.to_str().ok()?)).ok()
}

pub(super) fn is_retryable(status: StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504)
}

/// What decides whether an attempt is retried. It is kept apart from the attempt's result:
/// a response obtained after the attempt's deadline is a timeout, but whether it is retried
/// is decided by its status and `Retry-After`, as in time (spec 3.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetryBasis {
    /// Not retried, and no reason recorded: a success in time, or a failure of a kind that
    /// is not retried (DNS, TLS and the like).
    Final,
    /// A status that is not retried (3xx, 400, 401, 403, 404 and the like). In time it is
    /// the final response and no retry is decided; late, the fetch ends as a timeout with
    /// `StopReason::NonRetryableStatus` (B-1).
    FinalStatus,
    /// A failure of a kind that is retried, or a success obtained late, which counts as a
    /// timeout: the backoff alone.
    Failure,
    /// 429, 500, 502, 503 or 504, in time or late: the backoff and the `Retry-After`.
    Status(RetryAfter),
}

impl RetryBasis {
    pub(super) fn of_failure(kind: TransportErrorKind) -> Self {
        if kind.is_retryable() {
            Self::Failure
        } else {
            Self::Final
        }
    }

    /// For a response with `status` and `retry_after`, obtained in time or `late`.
    pub(super) fn of_response(status: StatusCode, retry_after: RetryAfter, late: bool) -> Self {
        if is_retryable(status) {
            Self::Status(retry_after)
        } else if !status.is_success() {
            Self::FinalStatus
        } else if late {
            Self::Failure
        } else {
            Self::Final
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Try again, not before this time.
    Retry(Instant),
    Stop(StopReason),
}

/// Whether to try again after attempt number `attempts` ended with a retryable result at
/// `at`. For a transport failure `retry_after` is `Missing`.
pub(super) fn next(
    attempts: u8,
    at: Instant,
    retry_after: RetryAfter,
    deadline: Instant,
    limits: &Limits,
) -> Next {
    let Some(&backoff) = usize::from(attempts)
        .checked_sub(1)
        .and_then(|index| limits.backoff.get(index))
    else {
        return Next::Stop(StopReason::AttemptsExhausted);
    };
    let wait = match retry_after {
        RetryAfter::Missing => backoff,
        RetryAfter::Valid(wait, _) => backoff.max(wait),
        RetryAfter::Unrepresentable => return Next::Stop(StopReason::WaitTooLong),
        RetryAfter::Invalid => return Next::Stop(StopReason::InvalidRetryAfter),
    };
    if wait > limits.max_wait {
        return Next::Stop(StopReason::WaitTooLong);
    }
    let Some(not_before) = at.checked_add(wait) else {
        return Next::Stop(StopReason::WaitTooLong);
    };
    if not_before >= deadline {
        return Next::Stop(StopReason::DeadlineExceeded(Stage::Backoff));
    }
    Next::Retry(not_before)
}

#[cfg(test)]
mod tests;
