//! HTTP transport for external services: one read-only GET per call, with retries, a rate
//! limit per Connection, a shared 429 cooldown, a process-wide limit on requests in flight,
//! deadlines and body size limits ([Phase 4 spec](../../docs/phase-4.md), chapter 3).
//!
//! The URL, query, token, headers and bodies never reach an error, a log record or a
//! `Debug` output: requests and responses do not implement `Debug`, and errors keep only
//! the classification of what failed.

mod classify;
mod client;
mod deadline;
mod error;
mod rate_limit;
mod retry;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, SystemTime},
};

use reqwest::{StatusCode, header::AUTHORIZATION};
use thiserror::Error;
use tokio::{sync::Semaphore, time::Instant};
use tracing::{debug, info};
use url::Url;

pub use error::{TransportError, TransportErrorKind};
pub use retry::RetryAfterKind;

use crate::{domain::ConnectionId, security::ExternalAccessToken};
use client::BodyRead;
use deadline::Timed;
use rate_limit::RateLimiter;
use retry::{MAX_ATTEMPTS, Next, RetryAfter, RetryBasis};

/// The number of HTTP requests IE has in flight at once, over all Connections. Only
/// [`MaxConcurrentRequests::new`] and [`MaxConcurrentRequests::DEFAULT`] make one, so every
/// value is within 1 to 128.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaxConcurrentRequests(NonZeroU32);

impl MaxConcurrentRequests {
    pub const MAX: u32 = 128;
    // Evaluated at compile time: a zero here would fail the build, not a run.
    pub const DEFAULT: Self = Self(NonZeroU32::new(16).unwrap());

    pub fn new(value: u32) -> Result<Self, OutOfRange> {
        match NonZeroU32::new(value) {
            Some(value) if value.get() <= Self::MAX => Ok(Self(value)),
            _ => Err(OutOfRange),
        }
    }

    pub fn get(self) -> u32 {
        self.0.get()
    }

    /// The value as a count of permits and pooled connections. At most 128, so lossless.
    fn as_usize(self) -> usize {
        self.0.get() as usize
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("the maximum number of concurrent HTTP requests must be from 1 to 128")]
pub struct OutOfRange;

/// The transport's limits. Production always uses [`Limits::PRODUCTION`]; other values are
/// made only by `cfg(test)` code, so no setting can change them.
#[derive(Clone, Copy, Debug)]
struct Limits {
    connect_timeout: Duration,
    attempt_timeout: Duration,
    /// The normal wait before the first and the second retry.
    backoff: [Duration; MAX_ATTEMPTS - 1],
    /// The longest wait for a retry, and the longest total wait for the rate limit and the
    /// cooldown before one attempt.
    max_wait: Duration,
    /// The cooldown after a 429 without a usable `Retry-After`.
    default_cooldown: Duration,
    success_body: u64,
    error_body: u64,
    pool_idle_timeout: Duration,
    max_rate_states: usize,
}

impl Limits {
    const PRODUCTION: Self = Self {
        connect_timeout: Duration::from_secs(10),
        attempt_timeout: Duration::from_secs(30),
        backoff: [Duration::from_secs(1), Duration::from_secs(2)],
        max_wait: Duration::from_secs(60),
        default_cooldown: Duration::from_secs(60),
        success_body: 32 * 1024 * 1024,
        error_body: 64 * 1024,
        pool_idle_timeout: Duration::from_secs(90),
        max_rate_states: 65_536,
    };
}

/// Made once per process and cloned to share. No `Debug`.
#[derive(Clone)]
pub(crate) struct HttpClient {
    inner: Arc<Inner>,
}

struct Inner {
    client: reqwest::Client,
    permits: Arc<Semaphore>,
    limiter: RateLimiter,
    limits: Limits,
    /// Runs after a request is built, before its deadline is checked again, to stand in
    /// for slow request construction in tests.
    #[cfg(test)]
    after_build: Option<Box<dyn Fn() + Send + Sync>>,
}

/// One page's GET. The token is borrowed for the call and never kept. No `Debug`: the URL
/// may carry a cursor.
pub(crate) struct HttpRequest<'a> {
    pub(crate) url: Url,
    pub(crate) token: &'a ExternalAccessToken,
    pub(crate) connection: ConnectionId,
    /// The absolute deadline of the whole resource fetch.
    pub(crate) deadline: Instant,
}

/// What is left of the body bytes one resource fetch may store, shared by all its pages
/// and attempts. No `Debug`.
pub(crate) struct BodyBudget {
    remaining: u64,
    /// The total of stored bytes charged, published so a test can stop a fetch mid-body.
    #[cfg(test)]
    charged: Option<tokio::sync::watch::Sender<u64>>,
}

impl BodyBudget {
    pub(crate) const RESOURCE_LIMIT: u64 = 128 * 1024 * 1024;

    pub(crate) fn new() -> Self {
        Self {
            remaining: Self::RESOURCE_LIMIT,
            #[cfg(test)]
            charged: None,
        }
    }

    pub(crate) fn remaining(&self) -> u64 {
        self.remaining
    }

    /// Takes stored bytes off what is left; the caller has checked that they fit. Never
    /// given back, even if the fetch is dropped.
    fn charge(&mut self, length: u64) {
        self.remaining -= length;
        #[cfg(test)]
        if let Some(charged) = &self.charged {
            charged.send_modify(|total| *total += length);
        }
    }

    #[cfg(test)]
    fn with_remaining(remaining: u64) -> Self {
        Self {
            remaining,
            charged: None,
        }
    }

    /// A budget of `remaining` that publishes on `charged` the total of stored bytes taken
    /// from it.
    #[cfg(test)]
    fn observed(remaining: u64, charged: tokio::sync::watch::Sender<u64>) -> Self {
        Self {
            remaining,
            charged: Some(charged),
        }
    }
}

/// The response of the last attempt. No `Debug`: the body may hold user data.
pub(crate) struct HttpResponse {
    pub(crate) status: StatusCode,
    pub(crate) body: ResponseBody,
    pub(crate) report: AttemptReport,
}

pub(crate) enum ResponseBody {
    /// A 2xx body, or a non-2xx body read within its limit.
    Complete(Vec<u8>),
    /// A non-2xx body over 64 KiB. The status is kept.
    TooLarge,
    /// A non-2xx body that could not be read. The status is kept.
    Unavailable,
    /// A retryable status that was not retried. The body was dropped unread.
    NotRead,
}

/// The record of one page's attempts, on the success and the failure path alike.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttemptReport {
    /// Calls of reqwest's `send`. Zero when the first attempt failed before it.
    pub attempts: u8,
    pub last_status: Option<StatusCode>,
    /// The `Retry-After` of the last response, if it had one.
    pub retry_after: Option<RetryAfterKind>,
    /// Why the transport did not try again, when a retryable result was the last one.
    pub stopped: Option<StopReason>,
    pub waited: WaitBreakdown,
    /// From the start of `get` to its return.
    pub elapsed: Duration,
    /// Bytes `chunk()` returned over all attempts, with the chunk that went over a limit.
    pub body_bytes_read: u64,
    /// Bytes kept in a body buffer over all attempts; what the `BodyBudget` lost.
    pub body_bytes_stored: u64,
}

/// Time spent waiting before attempts, by cause, summed over the page's attempts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitBreakdown {
    pub turn: Duration,
    pub rate_limit: Duration,
    pub cooldown: Duration,
    pub permit: Duration,
    pub backoff: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    AttemptsExhausted,
    WaitTooLong,
    InvalidRetryAfter,
    DeadlineExceeded(Stage),
    CoolingDown,
    RateLimitWaitExceeded,
    /// A response obtained after its attempt's deadline had a status that is not retried
    /// (3xx, 400, 401, 403, 404 and the like): the fetch ends as a timeout, not retried
    /// (spec 3.4, B-1). In time, such a status is the final response, with no reason.
    NonRetryableStatus,
}

/// Where the deadline ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Backoff,
    Turn,
    RateLimit,
    Cooldown,
    Permit,
    BeforeSend,
}

/// The result of an attempt that is kept while the transport waits to try again, so that
/// a retry that never gets sent still returns it.
#[derive(Clone, Copy)]
enum Previous {
    Status(StatusCode),
    Failed(TransportErrorKind),
}

type Outcome = Result<(StatusCode, ResponseBody), TransportErrorKind>;

impl Previous {
    /// The fetch's result when this attempt is its last.
    fn outcome(self) -> Outcome {
        match self {
            Self::Status(status) => Ok((status, ResponseBody::NotRead)),
            Self::Failed(kind) => Err(kind),
        }
    }
}

impl HttpClient {
    pub(crate) fn new(max: MaxConcurrentRequests) -> Result<Self, TransportError> {
        let limits = Limits::PRODUCTION;
        Self::build(max, limits, client::builder(max, &limits))
    }

    fn build(
        max: MaxConcurrentRequests,
        limits: Limits,
        builder: reqwest::ClientBuilder,
    ) -> Result<Self, TransportError> {
        let client = builder.build().map_err(|_| {
            TransportError::new(TransportErrorKind::ClientBuild, AttemptReport::default())
        })?;
        Ok(Self {
            inner: Arc::new(Inner {
                client,
                permits: Arc::new(Semaphore::new(max.as_usize())),
                limiter: RateLimiter::new(limits.max_rate_states),
                limits,
                #[cfg(test)]
                after_build: None,
            }),
        })
    }

    /// Sends the GET, with up to 3 attempts, and reads the final response's body.
    /// `Ok` means the last attempt received an HTTP response, whatever its status; `Err`
    /// means the last attempt failed in transport, or the first one was never sent.
    pub(crate) async fn get(
        &self,
        request: &HttpRequest<'_>,
        budget: &mut BodyBudget,
    ) -> Result<HttpResponse, TransportError> {
        let started = Instant::now();
        let mut report = AttemptReport::default();
        let outcome = self.attempts(request, budget, &mut report).await;
        report.elapsed = started.elapsed();
        match outcome {
            Ok((status, body)) => Ok(HttpResponse {
                status,
                body,
                report,
            }),
            Err(kind) => Err(TransportError::new(kind, report)),
        }
    }

    async fn attempts(
        &self,
        request: &HttpRequest<'_>,
        budget: &mut BodyBudget,
        report: &mut AttemptReport,
    ) -> Outcome {
        let inner = &*self.inner;
        let limits = &inner.limits;
        let connection = request.connection;
        let deadline = request.deadline;
        let authorization =
            client::authorization(request.token).ok_or(TransportErrorKind::Internal)?;
        // Held over the retries, so the state cannot be reclaimed while this page waits.
        let state = inner.limiter.state(connection)?;
        let mut not_before = None;
        let mut previous = None;

        loop {
            let slot = match RateLimiter::acquire(
                &state,
                &inner.permits,
                not_before,
                deadline,
                limits.max_wait,
                &mut report.waited,
            )
            .await
            {
                Ok(slot) => slot,
                Err(refusal) => {
                    report.stopped = refusal.stop_reason();
                    return match (refusal.first_attempt_error(), previous) {
                        (TransportErrorKind::Internal, _) => Err(TransportErrorKind::Internal),
                        (first, previous) => give_up(previous, first),
                    };
                }
            };
            // The attempt's deadline is fixed at the grant, as an instant, and bounds the
            // send and the body alike: time spent from here on cannot extend it.
            let granted_at = Instant::now();
            let Some(attempt_deadline) =
                deadline::attempt_deadline(granted_at, deadline, limits.attempt_timeout)
            else {
                // The token is spent and not returned: the grant already counted.
                drop(slot);
                report.stopped = Some(StopReason::DeadlineExceeded(Stage::BeforeSend));
                return give_up(previous, TransportErrorKind::DeadlineExceeded);
            };
            // Copies the URL and builds the request, then checks the deadline again:
            // a request built too late is not sent and is not an attempt (3.7.7). The token
            // stays spent.
            let builder = inner
                .client
                .get(request.url.clone())
                .header(AUTHORIZATION, authorization.clone())
                .timeout(attempt_deadline.duration_since(granted_at));
            #[cfg(test)]
            if let Some(after_build) = &inner.after_build {
                after_build();
            }
            if Instant::now() >= attempt_deadline {
                drop(builder);
                drop(slot);
                report.stopped = Some(StopReason::DeadlineExceeded(Stage::BeforeSend));
                return give_up(previous, TransportErrorKind::DeadlineExceeded);
            }

            report.attempts += 1;
            let attempt = report.attempts;
            // reqwest's `send` converts the URL and assembles the HTTP request synchronously,
            // then starts its own timer for the relative timeout, and returns a future that
            // has not touched the network. That timer starts no earlier than the grant, so it
            // never ends before `attempt_deadline`. `before` checks the deadline before it
            // first polls the future, so time spent in `send` cannot extend the attempt.
            let sent = match deadline::before(attempt_deadline, builder.send()).await {
                Timed::InTime(Ok(response)) => Ok((response, false)),
                Timed::Late(Ok(response)) => Ok((response, true)),
                // An error is no success, in time or not: it is classified as it is.
                Timed::InTime(Err(error)) | Timed::Late(Err(error)) => {
                    Err(classify::classify(&error))
                }
                Timed::Expired => Err(TransportErrorKind::Timeout),
            };
            let (response, late) = match sent {
                Ok(received) => received,
                Err(kind) => {
                    let failed_at = Instant::now();
                    drop(slot);
                    debug!(%connection, attempt, code = kind.code(), "HTTP attempt failed");
                    let basis = RetryBasis::of_failure(kind);
                    let last = Previous::Failed(kind);
                    match decide_retry(
                        connection, attempt, basis, failed_at, deadline, limits, report,
                    ) {
                        Some(at) => {
                            not_before = Some(at);
                            previous = Some(last);
                            continue;
                        }
                        None => return last.outcome(),
                    }
                }
            };

            // A response obtained after the deadline is recorded like one in time, its 429
            // cooldown included, and is never a success (R2-H1).
            let received_at = Instant::now();
            let status = response.status();
            let mut retry_after =
                RetryAfter::parse(response.headers(), SystemTime::now(), received_at);
            report.last_status = Some(status);
            if status == StatusCode::TOO_MANY_REQUESTS {
                // First, before any log, the body, the release of the permit, the drop of
                // the response and the retry decision, so the cooldown holds for every fetch
                // of the Connection as soon as possible and whatever stops this fetch later.
                let representable =
                    RateLimiter::on_429(&state, retry_after.cooldown(limits.default_cooldown))?;
                if !representable {
                    retry_after = RetryAfter::Unrepresentable;
                }
            }
            report.retry_after = retry_after.kind();
            debug!(%connection, attempt, status = status.as_u16(), late, "HTTP attempt received a response");
            if status == StatusCode::TOO_MANY_REQUESTS {
                info!(
                    %connection,
                    attempt,
                    retry_after = ?retry_after.kind(),
                    "recorded a 429 cooldown for the connection"
                );
            }

            // In time or late, the retry is decided here, by the same rule: a late response
            // cannot get round its status or `Retry-After` (spec 3.4, 3.6). Its result is a
            // timeout: never a success, and its body is not read.
            let basis = RetryBasis::of_response(status, retry_after, late);
            if late || matches!(basis, RetryBasis::Status(_)) {
                drop(response);
                drop(slot);
                let last = if late {
                    let kind = TransportErrorKind::Timeout;
                    debug!(%connection, attempt, code = kind.code(), "HTTP response arrived after the attempt's deadline");
                    Previous::Failed(kind)
                } else {
                    Previous::Status(status)
                };
                match decide_retry(
                    connection,
                    attempt,
                    basis,
                    received_at,
                    deadline,
                    limits,
                    report,
                ) {
                    Some(at) => {
                        not_before = Some(at);
                        previous = Some(last);
                        continue;
                    }
                    None => return last.outcome(),
                }
            }

            let success = status.is_success();
            let response_limit = if success {
                limits.success_body
            } else {
                limits.error_body
            };
            let body =
                client::read_body(response, response_limit, attempt_deadline, budget, report).await;
            let finished_at = Instant::now();
            drop(slot);
            // No success after the deadline: a body completed in time but checked here at or
            // after it, with no `await` in between, still counts as a timeout.
            let body = match body {
                BodyRead::Complete(_) if success && finished_at >= attempt_deadline => {
                    BodyRead::Failed(TransportErrorKind::Timeout)
                }
                body => body,
            };
            return match (success, body) {
                (_, BodyRead::OverResourceLimit) => Err(TransportErrorKind::ResourceBytesExceeded),
                (true, BodyRead::Complete(body)) => Ok((status, ResponseBody::Complete(body))),
                (true, BodyRead::OverResponseLimit) => Err(TransportErrorKind::BodyTooLarge),
                (true, BodyRead::Failed(kind)) => {
                    debug!(%connection, attempt, code = kind.code(), "reading the HTTP body failed");
                    let basis = RetryBasis::of_failure(kind);
                    let last = Previous::Failed(kind);
                    match decide_retry(
                        connection,
                        attempt,
                        basis,
                        finished_at,
                        deadline,
                        limits,
                        report,
                    ) {
                        Some(at) => {
                            not_before = Some(at);
                            previous = Some(last);
                            continue;
                        }
                        None => last.outcome(),
                    }
                }
                (false, BodyRead::Complete(body)) => Ok((status, ResponseBody::Complete(body))),
                (false, BodyRead::OverResponseLimit) => Ok((status, ResponseBody::TooLarge)),
                (false, BodyRead::Failed(_)) => Ok((status, ResponseBody::Unavailable)),
            };
        }
    }
}

/// The result when no further attempt is sent: the last attempt's, or `first` when there
/// was none.
fn give_up(previous: Option<Previous>, first: TransportErrorKind) -> Outcome {
    previous.map_or(Err(first), Previous::outcome)
}

/// Whether to try again after attempt number `attempt`, which ended at `at` with `basis`:
/// the time of the next attempt, or `None` when the fetch ends with that attempt's result.
/// Every result goes through here, in time or late, so the rule is the same for all
/// (spec 3.6): a final basis is never retried, and a status that is not retried stops
/// with `NonRetryableStatus`; otherwise `retry::next` decides, with the `Retry-After` of a
/// retryable status. A stop is logged and recorded in `stopped`.
fn decide_retry(
    connection: ConnectionId,
    attempt: u8,
    basis: RetryBasis,
    at: Instant,
    deadline: Instant,
    limits: &Limits,
    report: &mut AttemptReport,
) -> Option<Instant> {
    let next = match basis {
        RetryBasis::Final => return None,
        // Not retried whatever the attempts, the `Retry-After` and the time left.
        RetryBasis::FinalStatus => Next::Stop(StopReason::NonRetryableStatus),
        RetryBasis::Failure => retry::next(attempt, at, RetryAfter::Missing, deadline, limits),
        RetryBasis::Status(retry_after) => retry::next(attempt, at, retry_after, deadline, limits),
    };
    match next {
        Next::Retry(not_before) => {
            log_retry(connection, attempt, not_before);
            Some(not_before)
        }
        Next::Stop(reason) => {
            debug!(%connection, attempt, stopped = ?reason, "not retrying the HTTP request");
            report.stopped = Some(reason);
            None
        }
    }
}

fn log_retry(connection: ConnectionId, attempt: u8, at: Instant) {
    let wait_ms = at.saturating_duration_since(Instant::now()).as_millis();
    info!(%connection, attempt, wait_ms, "retrying the HTTP request");
}
