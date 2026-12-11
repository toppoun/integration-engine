//! `HttpClient::get` against the scripted server on 127.0.0.1, in real time (spec 10.2–10.4).

use std::{io, net::TcpListener as StdListener, sync::Mutex, thread};

use tokio::{
    sync::{Notify, mpsc, watch},
    time::sleep,
};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{Layer as _, layer::SubscriberExt as _};

use super::{test_support::*, *};

const MILLI: Duration = Duration::from_millis(1);
const SECOND: Duration = Duration::from_secs(1);

impl HttpClient {
    /// The approved configuration with `configure` applied on top, and `limits`.
    fn for_test(
        max: u32,
        limits: Limits,
        configure: impl FnOnce(reqwest::ClientBuilder) -> reqwest::ClientBuilder,
    ) -> Self {
        let max = MaxConcurrentRequests::new(max).unwrap();
        Self::build(max, limits, configure(client::builder(max, &limits))).unwrap()
    }

    fn available_permits(&self) -> usize {
        self.inner.permits.available_permits()
    }

    fn limiter(&self) -> &RateLimiter {
        &self.inner.limiter
    }

    /// Runs `hook` after each request is built, before its deadline is checked again.
    fn with_after_build(mut self, hook: impl Fn() + Send + Sync + 'static) -> Self {
        Arc::get_mut(&mut self.inner).unwrap().after_build = Some(Box::new(hook));
        self
    }

    /// Whether nothing holds the Connection's state or its turn (M1).
    fn idle(&self, connection: ConnectionId) -> bool {
        self.inner.limiter.idle(connection) == Some(true)
    }
}

/// A client whose resolver reports each lookup of `HANGING_NAME` on the receiver, and
/// never answers it.
fn signalling(limits: Limits) -> (HttpClient, mpsc::UnboundedReceiver<()>) {
    let (lookups, looked_up) = mpsc::unbounded_channel();
    let client = HttpClient::for_test(1, limits, |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(SignallingResolver { lookups }))
    });
    (client, looked_up)
}

fn hanging_url() -> Url {
    format!("http://{HANGING_NAME}:9/").parse().unwrap()
}

fn request_for<'a>(
    url: Url,
    token: &'a ExternalAccessToken,
    connection: ConnectionId,
) -> HttpRequest<'a> {
    HttpRequest {
        url,
        token,
        connection,
        deadline: Instant::now() + 30 * SECOND,
    }
}

/// Production limits with a short backoff and small body limits.
fn short_limits() -> Limits {
    Limits {
        backoff: [20 * MILLI, 40 * MILLI],
        success_body: 4096,
        error_body: 256,
        ..Limits::PRODUCTION
    }
}

fn plain(limits: Limits) -> HttpClient {
    HttpClient::for_test(4, limits, |builder| builder.https_only(false))
}

fn token() -> ExternalAccessToken {
    ExternalAccessToken::new(TOKEN_MARKER.to_owned()).unwrap()
}

struct Call {
    connection: ConnectionId,
    result: Result<HttpResponse, TransportError>,
    budget: BodyBudget,
    elapsed: Duration,
}

impl Call {
    fn response(&self) -> &HttpResponse {
        match &self.result {
            Ok(response) => response,
            Err(error) => panic!("unexpected error {error:?}"),
        }
    }

    fn error(&self) -> &TransportError {
        match &self.result {
            Ok(response) => panic!("unexpected response {}", response.status),
            Err(error) => error,
        }
    }

    fn report(&self) -> &AttemptReport {
        match &self.result {
            Ok(response) => &response.report,
            Err(error) => error.report(),
        }
    }

    fn body(&self) -> &[u8] {
        match &self.response().body {
            ResponseBody::Complete(body) => body,
            other => panic!("body is {}", body_kind(other)),
        }
    }
}

fn body_kind(body: &ResponseBody) -> &'static str {
    match body {
        ResponseBody::Complete(_) => "Complete",
        ResponseBody::TooLarge => "TooLarge",
        ResponseBody::Unavailable => "Unavailable",
        ResponseBody::NotRead => "NotRead",
    }
}

async fn fetch(client: &HttpClient, url: Url, within: Duration) -> Call {
    fetch_with(
        client,
        url,
        ConnectionId::generate(),
        within,
        BodyBudget::new(),
    )
    .await
}

async fn fetch_with(
    client: &HttpClient,
    url: Url,
    connection: ConnectionId,
    within: Duration,
    mut budget: BodyBudget,
) -> Call {
    let token = token();
    let start = Instant::now();
    let request = HttpRequest {
        url,
        token: &token,
        connection,
        deadline: start + within,
    };
    let result = client.get(&request, &mut budget).await;
    Call {
        connection,
        result,
        budget,
        elapsed: start.elapsed(),
    }
}

fn ok(body: &[u8]) -> Reply {
    Reply::Send(response(200, &[], body))
}

fn status(code: u16, headers: &[(&str, &str)]) -> Reply {
    Reply::Send(response(code, headers, b"status body"))
}

fn granted(client: &HttpClient, connection: ConnectionId) -> u64 {
    client
        .limiter()
        .granted(connection)
        .map_or(0, |(granted, _)| granted)
}

#[test]
fn max_concurrent_requests_is_1_to_128() {
    assert_eq!(MaxConcurrentRequests::DEFAULT.get(), 16);
    for value in [1, 16, 128] {
        assert_eq!(MaxConcurrentRequests::new(value).unwrap().get(), value);
    }
    for value in [0, 129, u32::MAX] {
        assert_eq!(MaxConcurrentRequests::new(value), Err(OutOfRange));
    }
}

#[test]
fn error_codes_are_stable_and_distinct() {
    use TransportErrorKind as K;
    let kinds = [
        K::ClientBuild,
        K::DeadlineExceeded,
        K::RateLimitWaitExceeded,
        K::CoolingDown,
        K::RateStateExhausted,
        K::Timeout,
        K::ConnectFailed,
        K::ConnectionLost,
        K::DnsFailed,
        K::TlsError,
        K::ConnectError,
        K::ResponseError,
        K::BodyTooLarge,
        K::ResourceBytesExceeded,
        K::Internal,
    ];
    let codes: std::collections::HashSet<_> = kinds.iter().map(|kind| kind.code()).collect();
    assert_eq!(codes.len(), kinds.len());
    assert!(codes.iter().all(|code| code.starts_with("transport.")));
    let retryable: Vec<_> = kinds
        .into_iter()
        .filter(|kind| kind.is_retryable())
        .collect();
    assert_eq!(retryable, [K::Timeout, K::ConnectFailed, K::ConnectionLost]);
}

#[tokio::test]
async fn the_production_client_refuses_plain_http_before_sending() {
    let server = MockServer::start([ok(b"never")]).await;
    let client = HttpClient::new(MaxConcurrentRequests::DEFAULT).unwrap();
    let call = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(call.error().kind(), TransportErrorKind::ResponseError);
    assert_eq!(call.report().attempts, 1);
    assert_eq!(server.requests(), 0);
}

#[tokio::test]
async fn requests_are_http_1_1_gets_with_the_approved_headers() {
    let server = MockServer::start([ok(BODY_MARKER.as_bytes())]).await;
    let client = plain(short_limits());
    let path = format!("/api/v1/tasks?cursor={CURSOR_MARKER}&limit=200");
    let call = fetch(&client, server.url(&path), 5 * SECOND).await;
    assert_eq!(call.response().status, StatusCode::OK);
    assert_eq!(call.body(), BODY_MARKER.as_bytes());
    let report = call.report();
    assert_eq!(report.attempts, 1);
    assert_eq!(report.last_status, Some(StatusCode::OK));
    assert_eq!(report.stopped, None);
    let marker_length = BODY_MARKER.len() as u64;
    assert_eq!(
        (report.body_bytes_read, report.body_bytes_stored),
        (marker_length, marker_length)
    );
    assert_eq!(
        call.budget.remaining(),
        BodyBudget::RESOURCE_LIMIT - marker_length
    );

    let request = server.request(0);
    assert_eq!(request.request_line, format!("GET {path} HTTP/1.1"));
    assert_eq!(
        request.header("user-agent"),
        Some(concat!("integration-engine/", env!("CARGO_PKG_VERSION")))
    );
    assert_eq!(
        request.header("authorization"),
        Some(format!("Bearer {TOKEN_MARKER}").as_str())
    );
    for absent in [
        "accept-encoding",
        "referer",
        "proxy-authorization",
        "cookie",
    ] {
        assert_eq!(request.header(absent), None, "{absent}");
    }
}

#[tokio::test]
async fn redirects_are_returned_not_followed() {
    let target = MockServer::start([ok(b"moved")]).await;
    let location = target.url("/elsewhere").to_string();
    let server = MockServer::start([status(302, &[("location", &location)])]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.response().status, StatusCode::FOUND);
    assert_eq!(call.body(), b"status body");
    assert_eq!(target.requests(), 0);
}

#[tokio::test]
async fn nothing_is_sent_without_time_left() {
    let server = MockServer::start([ok(b"never")]).await;
    let client = plain(short_limits());
    let call = fetch(&client, server.url("/"), Duration::ZERO).await;
    assert_eq!(call.error().kind(), TransportErrorKind::DeadlineExceeded);
    let report = call.report();
    assert_eq!(report.attempts, 0);
    assert_eq!(
        report.stopped,
        Some(StopReason::DeadlineExceeded(Stage::BeforeSend))
    );
    assert_eq!(server.requests(), 0);
    assert_eq!(granted(&client, call.connection), 0);
}

#[tokio::test]
async fn stalls_end_by_the_deadline() {
    let within = 400 * MILLI;
    // Before the connection: the name never resolves, and the connect timeout is longer.
    let client = HttpClient::for_test(4, short_limits(), |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(HangingResolver))
    });
    let unresolved = fetch(
        &client,
        "http://ie-test.invalid:9/".parse().unwrap(),
        within,
    )
    .await;
    // Before the headers.
    let silent = MockServer::start([Reply::Hang]).await;
    let headless = fetch(&plain(short_limits()), silent.url("/"), within).await;
    // In the body.
    let mut partial = head(200, &[], Some(100));
    partial.extend_from_slice(&[b'x'; 10]);
    let stuck = MockServer::start([Reply::SendThenHang(partial)]).await;
    let bodiless = fetch(&plain(short_limits()), stuck.url("/"), within).await;

    for call in [&unresolved, &headless, &bodiless] {
        assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
        assert!(
            call.elapsed >= within && call.elapsed < within + SECOND,
            "{:?}",
            call.elapsed
        );
        assert_eq!(
            call.report().stopped,
            Some(StopReason::DeadlineExceeded(Stage::Backoff))
        );
    }
    let report = bodiless.report();
    assert_eq!((report.body_bytes_read, report.body_bytes_stored), (10, 10));
    assert_eq!(bodiless.budget.remaining(), BodyBudget::RESOURCE_LIMIT - 10);
}

/// H1, M1: the deadline passes after the grant, while the request is built. It is not
/// sent and not counted as an attempt, and its token stays spent. The resolver, the first
/// thing a sent request reaches, is never asked.
#[tokio::test]
async fn a_request_built_after_the_deadline_is_not_sent() {
    let within = 200 * MILLI;
    let (client, mut looked_up) = signalling(short_limits());
    let client = client.with_after_build(move || thread::sleep(within + 50 * MILLI));
    let call = fetch(&client, hanging_url(), within).await;
    assert_eq!(call.error().kind(), TransportErrorKind::DeadlineExceeded);
    let report = call.report();
    assert_eq!(report.attempts, 0);
    assert_eq!(
        report.stopped,
        Some(StopReason::DeadlineExceeded(Stage::BeforeSend))
    );
    assert!(looked_up.try_recv().is_err(), "the request was sent");
    assert_eq!(
        granted(&client, call.connection),
        1,
        "the token was returned"
    );
    assert_eq!(client.available_permits(), 1);
    assert!(client.idle(call.connection));
}

/// H1: time spent building the request counts toward its attempt. reqwest's relative
/// timeout starts only inside `send`, after the build; before the fix the attempt ended
/// that much past its deadline, and a response that arrived in that time was a success.
/// The build here ends before the deadline, so the request is sent.
#[tokio::test]
async fn slow_construction_cannot_extend_the_attempt() {
    let within = 1500 * MILLI;
    let build = SECOND;
    let late = 700 * MILLI;
    let mut partial = head(200, &[], Some(100));
    partial.extend_from_slice(&[b'x'; 10]);
    for reply in [
        // No response: the send itself must end at the deadline.
        Reply::Hang,
        // A response at about `build + late`, past the deadline: no success.
        Reply::Delay(late, response(200, &[], b"too late")),
        // The headers in time, the body never.
        Reply::SendThenHang(partial),
    ] {
        let server = MockServer::start([reply]).await;
        let client = plain(short_limits()).with_after_build(move || thread::sleep(build));
        let call = fetch(&client, server.url("/"), within).await;
        server.wait_for_requests(1).await;
        assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
        assert_eq!(call.report().attempts, 1);
        assert!(
            call.elapsed >= within && call.elapsed < within + 500 * MILLI,
            "{:?}",
            call.elapsed
        );
    }
}

/// H1, with a synthesized URL of the greatest length reqwest accepts (`http::Uri` takes
/// at most 65,534 bytes) and the signalling resolver: the URL is copied and converted
/// before reqwest's own timer starts, the request is sent, as the lookup shows, and the
/// attempt ends by its deadline. At this length the conversion takes milliseconds, so the
/// build hook above is what reproduces a slow build reliably.
#[tokio::test]
async fn a_long_url_cannot_extend_the_attempt() {
    let mut url = hanging_url();
    let room = 65_534 - url.as_str().len() - 1;
    url.set_query(Some(&"q".repeat(room)));
    assert_eq!(url.as_str().len(), 65_534);
    let (client, mut looked_up) = signalling(short_limits());
    let within = 300 * MILLI;
    let call = fetch(&client, url, within).await;
    assert_eq!(looked_up.try_recv(), Ok(()), "the request was not sent");
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    assert_eq!(call.report().attempts, 1);
    assert!(
        call.elapsed >= within && call.elapsed < within + 500 * MILLI,
        "{:?}",
        call.elapsed
    );
}

/// Limits whose attempt deadline (300 ms) comes well before a fetch's deadline of a few
/// seconds, to tell the two apart.
fn short_attempts() -> Limits {
    Limits {
        attempt_timeout: 300 * MILLI,
        ..short_limits()
    }
}

/// R2-H1: a 429 obtained just after its attempt's deadline (the late seam) still cools the
/// Connection down, with any `Retry-After`, and keeps its status and `Retry-After` in the
/// report. The fetch fails as a timeout. Its retry is decided by the `Retry-After` as in
/// time, and the cooldown outlasts the fetch's deadline, so nothing more is granted, to
/// this fetch or the next.
#[tokio::test]
async fn a_late_429_still_cools_the_connection_down() {
    let cases: [(&[(&str, &str)], _, _); 4] = [
        (
            &[("retry-after", "30")],
            Some(RetryAfterKind::Seconds),
            StopReason::DeadlineExceeded(Stage::Backoff),
        ),
        // The backoff alone, then the 60-second cooldown outlasts the fetch.
        (&[], None, StopReason::DeadlineExceeded(Stage::Cooldown)),
        (
            &[("retry-after", "5.0")],
            Some(RetryAfterKind::Invalid),
            StopReason::InvalidRetryAfter,
        ),
        (
            &[("retry-after", "18446744073709551615")],
            Some(RetryAfterKind::Unrepresentable),
            StopReason::WaitTooLong,
        ),
    ];
    for (headers, kind, stopped) in cases {
        let server = MockServer::start([status(429, headers), ok(b"never")]).await;
        let client = plain(short_attempts());
        deadline::late::arm();
        let call = fetch(&client, server.url("/"), 2 * SECOND).await;
        assert!(!deadline::late::armed());
        assert_eq!(call.error().kind(), TransportErrorKind::Timeout, "{kind:?}");
        let report = call.report();
        assert_eq!(report.attempts, 1, "{kind:?}");
        assert_eq!(
            report.last_status,
            Some(StatusCode::TOO_MANY_REQUESTS),
            "{kind:?}"
        );
        assert_eq!(report.retry_after, kind);
        assert_eq!(report.stopped, Some(stopped), "{kind:?}");
        assert_eq!(report.body_bytes_read, 0);
        assert_eq!(call.budget.remaining(), BodyBudget::RESOURCE_LIMIT);
        assert_eq!(granted(&client, call.connection), 1);

        let next = fetch_with(
            &client,
            server.url("/"),
            call.connection,
            SECOND,
            BodyBudget::new(),
        )
        .await;
        assert_eq!(next.error().kind(), TransportErrorKind::CoolingDown);
        assert_eq!(next.report().attempts, 0);
        assert_eq!(
            granted(&client, call.connection),
            1,
            "granted in a cooldown"
        );
        assert_eq!(server.requests(), 1);
        assert_eq!(client.available_permits(), 4);
        assert!(client.idle(call.connection));
    }
}

/// R2-H1: when only the attempt's deadline has passed, a late 429 is retried within the
/// fetch's deadline and after its cooldown, and the retry, in time, succeeds.
#[tokio::test]
async fn a_late_429_with_time_left_is_retried_after_its_cooldown() {
    let server = MockServer::start([status(429, &[("retry-after", "1")]), ok(b"ok")]).await;
    let client = plain(short_attempts());
    deadline::late::arm();
    let call = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"ok");
    let report = call.report();
    assert_eq!(report.attempts, 2);
    assert_eq!(report.last_status, Some(StatusCode::OK));
    // Not before the `Retry-After` of 1 s.
    assert!(
        report.waited.backoff + report.waited.cooldown >= 990 * MILLI,
        "{:?}",
        report.waited
    );
    assert_eq!(granted(&client, call.connection), 2);
}

/// R2-H1: a response obtained after the attempt's deadline is no success, whatever its
/// status; its status is kept and its body is not read. With the fetch's deadline spent
/// too, the 200 is not retried for want of time (`DeadlineExceeded`), and the 404 because
/// its status is not retried (`NonRetryableStatus`, B-1).
#[tokio::test]
async fn a_late_response_is_recorded_but_never_a_success() {
    let cases = [
        (200, Some(StopReason::DeadlineExceeded(Stage::Backoff))),
        (404, Some(StopReason::NonRetryableStatus)),
    ];
    for (code, stopped) in cases {
        let server = MockServer::start([status(code, &[]), ok(b"never")]).await;
        let client = plain(short_limits());
        deadline::late::arm();
        let call = fetch(&client, server.url("/"), 500 * MILLI).await;
        assert_eq!(call.error().kind(), TransportErrorKind::Timeout, "{code}");
        let report = call.report();
        assert_eq!(
            report.last_status,
            Some(StatusCode::from_u16(code).unwrap())
        );
        assert_eq!(report.attempts, 1);
        assert_eq!(report.stopped, stopped, "{code}");
        assert_eq!((report.body_bytes_read, report.body_bytes_stored), (0, 0));
        assert_eq!(call.budget.remaining(), BodyBudget::RESOURCE_LIMIT);
        assert_eq!(server.requests(), 1);
        assert_eq!(client.available_permits(), 4);
    }
}

/// Limits for late responses with time and attempts left: a 200 ms attempt, and a
/// 200 ms default cooldown, so a 429 without a usable `Retry-After` can be seen to end.
fn late_limits() -> Limits {
    Limits {
        attempt_timeout: 200 * MILLI,
        default_cooldown: 200 * MILLI,
        ..short_limits()
    }
}

/// How a late retryable response should end, by its `Retry-After`.
#[derive(Clone, Copy, Debug)]
enum LateEnd {
    /// Retried, not before `at_least` after the late response, and the retry succeeds.
    Retried { at_least: Duration },
    /// Not retried: the fetch fails as a timeout with this reason.
    Stopped(StopReason),
}

/// A `Retry-After` of a late retryable response, and how the fetch should end.
struct LateCase {
    name: &'static str,
    headers: &'static [(&'static str, &'static str)],
    kind: Option<RetryAfterKind>,
    end: LateEnd,
}

/// The late cases of one retryable status, with time and attempts left (R2 follow-up).
async fn late_retryable(code: u16) {
    let cases = [
        LateCase {
            name: "valid",
            headers: &[("retry-after", "1")],
            kind: Some(RetryAfterKind::Seconds),
            end: LateEnd::Retried {
                at_least: 990 * MILLI,
            },
        },
        LateCase {
            name: "missing",
            headers: &[],
            kind: None,
            end: LateEnd::Retried {
                at_least: Duration::ZERO,
            },
        },
        LateCase {
            name: "invalid",
            headers: &[("retry-after", "5.0")],
            kind: Some(RetryAfterKind::Invalid),
            end: LateEnd::Stopped(StopReason::InvalidRetryAfter),
        },
        LateCase {
            name: "repeated",
            headers: &[("retry-after", "5"), ("retry-after", "5")],
            kind: Some(RetryAfterKind::Invalid),
            end: LateEnd::Stopped(StopReason::InvalidRetryAfter),
        },
        LateCase {
            name: "over 60 s",
            headers: &[("retry-after", "61")],
            kind: Some(RetryAfterKind::Seconds),
            end: LateEnd::Stopped(StopReason::WaitTooLong),
        },
        LateCase {
            name: "unrepresentable",
            headers: &[("retry-after", "18446744073709551615")],
            kind: Some(RetryAfterKind::Unrepresentable),
            end: LateEnd::Stopped(StopReason::WaitTooLong),
        },
    ];
    let is_429 = code == 429;
    for LateCase {
        name,
        headers,
        kind,
        end,
    } in cases
    {
        let case = format!("{code} with a {name} Retry-After");
        let server = MockServer::start([status(code, headers), ok(b"ok"), ok(b"other")]).await;
        let client = plain(late_limits());
        let connection = ConnectionId::generate();
        deadline::late::arm();
        let call = fetch_with(
            &client,
            server.url("/"),
            connection,
            5 * SECOND,
            BodyBudget::new(),
        )
        .await;
        assert!(!deadline::late::armed(), "{case}");
        let report = call.report();
        match end {
            LateEnd::Retried { at_least } => {
                assert_eq!(call.body(), b"ok", "{case}");
                assert_eq!(report.attempts, 2, "{case}");
                assert_eq!(report.last_status, Some(StatusCode::OK), "{case}");
                let waited = report.waited.backoff + report.waited.cooldown;
                assert!(waited >= at_least, "{case}: {:?}", report.waited);
            }
            LateEnd::Stopped(reason) => {
                assert_eq!(call.error().kind(), TransportErrorKind::Timeout, "{case}");
                assert_eq!(report.attempts, 1, "{case}");
                assert_eq!(report.stopped, Some(reason), "{case}");
                assert_eq!(
                    report.last_status,
                    Some(StatusCode::from_u16(code).unwrap()),
                    "{case}"
                );
                assert_eq!(report.retry_after, kind, "{case}");
                // Only a 429 cools the Connection down (Q-11).
                assert_eq!(client.limiter().cooling_down(connection), is_429, "{case}");
                // Another fetch of the Connection: after a 429 it still meets the
                // cooldown; after a 5xx it is sent at once.
                let other = fetch_with(
                    &client,
                    server.url("/"),
                    connection,
                    SECOND,
                    BodyBudget::new(),
                )
                .await;
                match (is_429, reason) {
                    (true, StopReason::InvalidRetryAfter) => {
                        // The 200 ms default cooldown, then the send.
                        assert_eq!(other.body(), b"ok", "{case}");
                        assert!(
                            other.report().waited.cooldown >= 100 * MILLI,
                            "{case}: {:?}",
                            other.report().waited
                        );
                    }
                    (true, _) => {
                        assert_eq!(
                            other.error().kind(),
                            TransportErrorKind::CoolingDown,
                            "{case}"
                        );
                    }
                    (false, _) => {
                        assert_eq!(other.body(), b"ok", "{case}");
                        assert_eq!(other.report().waited.cooldown, Duration::ZERO, "{case}");
                    }
                }
                // The late fetch itself never came back, even once the cooldown ended.
                if is_429 && reason == StopReason::InvalidRetryAfter {
                    sleep(300 * MILLI).await;
                }
                let sent_by_other = usize::from(other.report().attempts);
                assert_eq!(server.requests(), 1 + sent_by_other, "{case}");
            }
        }
    }
}

/// R2 follow-up: with time and attempts left, a late 429, 500, 502, 503 or 504 is retried
/// or not as in time, by its `Retry-After` (valid, missing, invalid, repeated, over 60 s,
/// unrepresentable). Classifying the late response as a timeout does not get round the
/// `Retry-After`. Each status runs on a thread of its own, since the late seam is per
/// thread.
#[test]
fn late_retryable_statuses_follow_their_retry_after() {
    let threads: Vec<_> = [429, 500, 502, 503, 504]
        .into_iter()
        .map(|code| {
            thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(late_retryable(code));
            })
        })
        .collect();
    for thread in threads {
        if let Err(panic) = thread.join() {
            std::panic::resume_unwind(panic);
        }
    }
}

/// R2 follow-up, B-1: a late final status is not retried, as in time, though time and
/// attempts are left. The fetch fails as a timeout with `stopped = NonRetryableStatus`;
/// `last_status` and `retry_after` keep what was obtained, and `attempts` is 1. The
/// `Retry-After` of a 401 is not used either. In time, the same statuses are final
/// responses with no reason (`final_statuses_get_one_attempt`).
#[tokio::test]
async fn late_final_statuses_are_not_retried() {
    for code in [301, 302, 400, 401, 403, 404, 501] {
        let server = MockServer::start([status(code, &[("retry-after", "1")]), ok(b"never")]).await;
        let client = plain(late_limits());
        deadline::late::arm();
        let call = fetch(&client, server.url("/"), 5 * SECOND).await;
        assert_eq!(call.error().kind(), TransportErrorKind::Timeout, "{code}");
        let report = call.report();
        assert_eq!(report.attempts, 1, "{code}");
        assert_eq!(
            report.last_status,
            Some(StatusCode::from_u16(code).unwrap())
        );
        assert_eq!(report.retry_after, Some(RetryAfterKind::Seconds), "{code}");
        assert_eq!(
            report.stopped,
            Some(StopReason::NonRetryableStatus),
            "{code}"
        );
        assert_eq!(server.requests(), 1, "{code}");
        assert_eq!(granted(&client, call.connection), 1, "{code}");
    }
}

/// R2 follow-up: a late 200 is a timeout and, with time and attempts left, is retried
/// like one; the retry, in time, succeeds.
#[tokio::test]
async fn a_late_success_is_retried_as_a_timeout() {
    let server = MockServer::start([ok(b"late"), ok(b"in time")]).await;
    let client = plain(late_limits());
    deadline::late::arm();
    let call = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"in time");
    let report = call.report();
    assert_eq!(report.attempts, 2);
    // Only the retry's body was read.
    assert_eq!((report.body_bytes_read, report.body_bytes_stored), (7, 7));
}

/// R2 follow-up: DNS and TLS failures obtained after the attempt's deadline keep their
/// classification and are not retried, though time and attempts are left.
#[tokio::test]
async fn late_dns_and_tls_errors_are_not_retried() {
    let unresolved = HttpClient::for_test(4, late_limits(), |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(FailingResolver(io::ErrorKind::Other)))
    });
    deadline::late::arm();
    let call = fetch(
        &unresolved,
        "http://ie-test.invalid:9/".parse().unwrap(),
        5 * SECOND,
    )
    .await;
    assert!(!deadline::late::armed());
    assert_eq!(call.error().kind(), TransportErrorKind::DnsFailed);
    assert_eq!((call.report().attempts, call.report().stopped), (1, None));

    let pki = Pki::generate();
    let ca = pki.ca_certificate();
    let client = HttpClient::for_test(4, late_limits(), |builder| builder.tls_certs_only([ca]));
    let server = MockServer::start_tls(pki.expired.acceptor(), [ok(b"never")]).await;
    deadline::late::arm();
    let call = fetch(&client, server.https_url("/"), 5 * SECOND).await;
    assert!(!deadline::late::armed());
    assert_eq!(call.error().kind(), TransportErrorKind::TlsError);
    assert_eq!((call.report().attempts, call.report().stopped), (1, None));
    assert_eq!(server.requests(), 0);
}

/// R2: the attempt's deadline and the fetch's are distinct. Attempts that run out of their
/// own time are retried while the fetch has time left; when the fetch's deadline comes
/// first, there is no retry.
#[tokio::test]
async fn the_attempt_deadline_and_the_fetch_deadline_are_distinct() {
    let server = MockServer::start([Reply::Hang, Reply::Hang, ok(b"third")]).await;
    let call = fetch(&plain(short_attempts()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"third");
    assert_eq!(call.report().attempts, 3);

    let server = MockServer::start([Reply::Hang, ok(b"never")]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 300 * MILLI).await;
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    assert_eq!(call.report().attempts, 1);
    assert_eq!(
        call.report().stopped,
        Some(StopReason::DeadlineExceeded(Stage::Backoff))
    );
}

/// Runs a 200 whose body is 10 bytes and then, once those are stored, 20 more, against a
/// response limit and a budget. With `late`, the chunk after the first 10 bytes is
/// obtained just after the deadline.
async fn split_body(limits: Limits, remaining: u64, late: bool) -> Call {
    let gate = Arc::new(Notify::new());
    let mut first = head(200, &[], None);
    first.extend_from_slice(b"0123456789");
    let server = MockServer::start([Reply::Split(first, Arc::clone(&gate), vec![b'y'; 20])]).await;
    let client = HttpClient::for_test(1, limits, |builder| builder.https_only(false));
    let connection = ConnectionId::generate();
    let token = token();
    let start = Instant::now();
    let request = HttpRequest {
        url: server.url("/"),
        token: &token,
        connection,
        deadline: start + SECOND,
    };
    let (charged, mut stored) = watch::channel(0);
    let mut budget = BodyBudget::observed(remaining, charged);
    let (result, ()) = tokio::join!(client.get(&request, &mut budget), async {
        bounded("the first 10 bytes", stored.wait_for(|total| *total >= 10))
            .await
            .unwrap();
        if late {
            deadline::late::arm();
        }
        gate.notify_one();
    });
    assert!(!deadline::late::armed());
    assert_eq!(client.available_permits(), 1);
    assert!(client.idle(connection));
    Call {
        connection,
        result,
        budget,
        elapsed: start.elapsed(),
    }
}

/// R2-M1: a chunk obtained after the deadline counts toward `body_bytes_read` only. It is
/// not stored, `body_bytes_stored` and the budget keep the 10 bytes stored before, and
/// the read is a timeout.
#[tokio::test]
async fn a_late_chunk_is_counted_as_read_only() {
    let call = split_body(short_limits(), BodyBudget::RESOURCE_LIMIT, true).await;
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    let report = call.report();
    assert_eq!(report.body_bytes_stored, 10);
    assert!(
        (11..=30).contains(&report.body_bytes_read),
        "{}",
        report.body_bytes_read
    );
    assert_eq!(call.budget.remaining(), BodyBudget::RESOURCE_LIMIT - 10);
    assert_eq!(report.attempts, 1);

    // In time, the 20 bytes are stored too, and the read ends at the deadline, since the
    // body has no length and the server never closes.
    let call = split_body(short_limits(), BodyBudget::RESOURCE_LIMIT, false).await;
    let report = call.report();
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    assert_eq!((report.body_bytes_read, report.body_bytes_stored), (30, 30));
    assert_eq!(call.budget.remaining(), BodyBudget::RESOURCE_LIMIT - 30);
}

/// R2-M1: a late chunk that would also break a limit is a timeout, not a limit: limits
/// apply to bytes that may be stored. In time, the same chunk breaks the limit. Either
/// way, nothing past the 10 stored bytes is stored or charged.
#[tokio::test]
async fn a_late_chunk_over_a_limit_is_a_timeout() {
    let response_limit = Limits {
        success_body: 10,
        ..short_limits()
    };
    let cases = [
        (
            response_limit,
            BodyBudget::RESOURCE_LIMIT,
            TransportErrorKind::BodyTooLarge,
        ),
        (
            short_limits(),
            10,
            TransportErrorKind::ResourceBytesExceeded,
        ),
    ];
    for (limits, remaining, in_time) in cases {
        for (late, expected) in [(true, TransportErrorKind::Timeout), (false, in_time)] {
            let call = split_body(limits, remaining, late).await;
            assert_eq!(call.error().kind(), expected, "late: {late}");
            let report = call.report();
            assert_eq!(report.body_bytes_stored, 10);
            assert!(
                (11..=30).contains(&report.body_bytes_read),
                "{}",
                report.body_bytes_read
            );
            assert_eq!(call.budget.remaining(), remaining - 10);
        }
    }
}

/// F-2: the grant and `send` happen, but the request never reaches the server, and the
/// token stays spent.
#[tokio::test]
async fn a_sent_request_may_never_reach_the_server() {
    // A listener that never accepts: the kernel completes the connection, nobody reads.
    let listener = StdListener::bind("127.0.0.1:0").unwrap();
    let url: Url = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let client = plain(short_limits());
    let start = Instant::now();
    let call = fetch(&client, url, 300 * MILLI).await;
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    assert_eq!(call.report().attempts, 1);
    let (grants, tat) = client.limiter().granted(call.connection).unwrap();
    assert_eq!(grants, 1);
    assert!(tat > start, "the spent token was not returned");

    // A name that never resolves: no connection at all.
    let client = HttpClient::for_test(4, short_limits(), |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(HangingResolver))
    });
    let call = fetch(
        &client,
        "http://ie-test.invalid:9/".parse().unwrap(),
        300 * MILLI,
    )
    .await;
    assert_eq!(call.report().attempts, 1);
    assert_eq!(granted(&client, call.connection), 1);
}

#[tokio::test]
async fn retryable_statuses_get_three_attempts() {
    for code in [429, 500, 502, 503, 504] {
        let reply = status(code, &[("retry-after", "0")]);
        let server = MockServer::start([reply.clone(), reply.clone(), reply]).await;
        let client = plain(short_limits());
        let call = fetch(&client, server.url("/"), 5 * SECOND).await;
        let response = call.response();
        assert_eq!(response.status.as_u16(), code);
        assert_eq!(body_kind(&response.body), "NotRead");
        let report = &response.report;
        assert_eq!(report.attempts, 3, "{code}");
        assert_eq!(report.stopped, Some(StopReason::AttemptsExhausted));
        assert_eq!(report.retry_after, Some(RetryAfterKind::Seconds));
        assert_eq!((report.body_bytes_read, report.body_bytes_stored), (0, 0));
        assert!(report.waited.backoff >= 60 * MILLI);
        assert_eq!(server.requests(), 3);
        assert_eq!(
            granted(&client, call.connection),
            3,
            "one token per attempt"
        );
    }
}

#[tokio::test]
async fn final_statuses_get_one_attempt() {
    for code in [200, 204, 301, 400, 401, 403, 404, 409, 501] {
        let server = MockServer::start([status(code, &[("retry-after", "1")])]).await;
        let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
        assert_eq!(call.response().status.as_u16(), code);
        assert_eq!(call.report().attempts, 1);
        assert_eq!(call.report().stopped, None);
        assert_eq!(server.requests(), 1);
    }
}

#[tokio::test]
async fn a_retry_succeeds() {
    let server = MockServer::start([status(503, &[]), ok(b"ok")]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"ok");
    let report = call.report();
    assert_eq!(report.attempts, 2);
    assert_eq!(report.last_status, Some(StatusCode::OK));
    assert_eq!(report.retry_after, None);
    assert!(report.waited.backoff >= 20 * MILLI);
}

#[tokio::test]
async fn retry_after_seconds_are_waited_for() {
    let server = MockServer::start([status(503, &[("retry-after", "1")]), ok(b"ok")]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"ok");
    assert!(
        call.report().waited.backoff >= 990 * MILLI,
        "{:?}",
        call.report().waited
    );
}

#[tokio::test]
async fn unusable_retry_after_stops_at_once() {
    let cases = [
        (
            "5.0",
            StopReason::InvalidRetryAfter,
            RetryAfterKind::Invalid,
        ),
        ("61", StopReason::WaitTooLong, RetryAfterKind::Seconds),
        (
            "99999999999999999999999",
            StopReason::WaitTooLong,
            RetryAfterKind::Unrepresentable,
        ),
        // L1: a number that parses but cannot be added to the time of receipt.
        (
            "18446744073709551615",
            StopReason::WaitTooLong,
            RetryAfterKind::Unrepresentable,
        ),
    ];
    for (value, stopped, kind) in cases {
        let server = MockServer::start([status(503, &[("retry-after", value)])]).await;
        let client = plain(short_limits());
        let call = fetch(&client, server.url("/"), 5 * SECOND).await;
        assert_eq!(call.response().status, StatusCode::SERVICE_UNAVAILABLE);
        let report = call.report();
        assert_eq!(
            (report.attempts, report.stopped, report.retry_after),
            (1, Some(stopped), Some(kind))
        );
        // A 503 records no cooldown: the next fetch is sent at once.
        let server = MockServer::start([ok(b"ok")]).await;
        let next = fetch_with(
            &client,
            server.url("/"),
            call.connection,
            5 * SECOND,
            BodyBudget::new(),
        )
        .await;
        assert_eq!(next.body(), b"ok");
    }
}

#[tokio::test]
async fn a_retry_after_past_the_deadline_stops() {
    let server = MockServer::start([status(503, &[("retry-after", "3")])]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 2 * SECOND).await;
    assert_eq!(call.report().attempts, 1);
    assert_eq!(
        call.report().stopped,
        Some(StopReason::DeadlineExceeded(Stage::Backoff))
    );
    assert!(call.elapsed < SECOND);
}

#[tokio::test]
async fn a_429_cools_the_connection_down_for_every_fetch() {
    let server = MockServer::start([status(429, &[])]).await;
    let client = plain(short_limits());
    let first = fetch(&client, server.url("/"), SECOND).await;
    let response = first.response();
    assert_eq!(response.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_kind(&response.body), "NotRead");
    assert_eq!(
        response.report.stopped,
        Some(StopReason::DeadlineExceeded(Stage::Cooldown))
    );
    assert_eq!(response.report.attempts, 1);

    // Another fetch of the Connection sends nothing during the 60 s cooldown.
    let other = fetch_with(
        &client,
        server.url("/"),
        first.connection,
        SECOND,
        BodyBudget::new(),
    )
    .await;
    assert_eq!(other.error().kind(), TransportErrorKind::CoolingDown);
    assert_eq!(other.report().attempts, 0);
    assert!(other.elapsed < 500 * MILLI, "refused without waiting");
    assert_eq!(server.requests(), 1);

    // Other Connections are not affected.
    let server = MockServer::start([ok(b"ok")]).await;
    assert_eq!(fetch(&client, server.url("/"), SECOND).await.body(), b"ok");
}

#[tokio::test]
async fn the_last_429_is_recorded_even_without_attempts_left() {
    let server = MockServer::start([
        status(429, &[("retry-after", "0")]),
        status(429, &[("retry-after", "0")]),
        status(429, &[("retry-after", "30")]),
    ])
    .await;
    let client = plain(short_limits());
    let first = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(first.report().stopped, Some(StopReason::AttemptsExhausted));
    let next = fetch_with(
        &client,
        server.url("/"),
        first.connection,
        SECOND,
        BodyBudget::new(),
    )
    .await;
    assert_eq!(next.error().kind(), TransportErrorKind::CoolingDown);
    assert_eq!(server.requests(), 3);
}

/// Beyond `u64` seconds, or a number that parses but cannot be added to the time of
/// receipt (L1): reported as unrepresentable, and the Connection stops until restart.
#[tokio::test]
async fn an_unrepresentable_429_stops_the_connection_until_restart() {
    for value in ["99999999999999999999", "18446744073709551615"] {
        let server = MockServer::start([status(429, &[("retry-after", value)])]).await;
        let client = plain(short_limits());
        let first = fetch(&client, server.url("/"), 5 * SECOND).await;
        let report = first.report();
        assert_eq!(
            (report.stopped, report.retry_after),
            (
                Some(StopReason::WaitTooLong),
                Some(RetryAfterKind::Unrepresentable)
            ),
            "{value}"
        );
        let next = fetch_with(
            &client,
            server.url("/"),
            first.connection,
            300 * SECOND,
            BodyBudget::new(),
        )
        .await;
        assert_eq!(next.error().kind(), TransportErrorKind::CoolingDown);
        assert_eq!(next.report().stopped, Some(StopReason::CoolingDown));
        assert!(next.elapsed < 500 * MILLI);
    }
}

#[tokio::test]
async fn transport_failures_are_classified_and_retried_as_approved() {
    let refused = {
        let listener = StdListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        format!("http://{address}/").parse::<Url>().unwrap()
    };
    let mut partial_head = b"HTTP/1.1 200 OK\r\ncontent-le".to_vec();
    partial_head.truncate(25);
    let mut short_body = head(200, &[], Some(100));
    short_body.extend_from_slice(&[b'x'; 50]);
    let cases: Vec<(&str, Vec<Reply>, TransportErrorKind)> = vec![
        (
            "closed before the response",
            vec![Reply::Close; 3],
            TransportErrorKind::ConnectionLost,
        ),
        (
            "closed in the headers",
            vec![Reply::Send(partial_head); 3],
            TransportErrorKind::ConnectionLost,
        ),
        (
            "closed in the body",
            vec![Reply::Send(short_body); 3],
            TransportErrorKind::ConnectionLost,
        ),
        (
            "reset",
            vec![Reply::Reset; 3],
            TransportErrorKind::ConnectionLost,
        ),
        (
            "malformed response",
            vec![Reply::Send(b"NOT HTTP AT ALL\r\n\r\n".to_vec())],
            TransportErrorKind::ResponseError,
        ),
    ];
    for (name, script, kind) in cases {
        let attempts = script.len() as u8;
        let server = MockServer::start(script).await;
        let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
        assert_eq!(call.error().kind(), kind, "{name}");
        assert_eq!(call.report().attempts, attempts, "{name}");
        let expected_stop = kind.is_retryable().then_some(StopReason::AttemptsExhausted);
        assert_eq!(call.report().stopped, expected_stop, "{name}");
    }

    let client = plain(short_limits());
    // Windows retries a refused connect for about 2 s before it reports it.
    let call = fetch(&client, refused, 30 * SECOND).await;
    assert_eq!(call.error().kind(), TransportErrorKind::ConnectFailed);
    assert_eq!(call.report().attempts, 3);
    assert_eq!(granted(&client, call.connection), 3);
}

#[tokio::test]
async fn a_lost_connection_keeps_the_last_status() {
    let server = MockServer::start([status(503, &[]), Reply::Close, Reply::Close]).await;
    let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.error().kind(), TransportErrorKind::ConnectionLost);
    let report = call.report();
    assert_eq!(report.attempts, 3);
    assert_eq!(report.last_status, Some(StatusCode::SERVICE_UNAVAILABLE));
    assert_eq!(report.stopped, Some(StopReason::AttemptsExhausted));
}

#[tokio::test]
async fn a_retry_that_cannot_be_sent_returns_the_last_result() {
    // A 503, and then the cooldown of another fetch's 429 blocks the retry. The order is
    // set by signals, not by time (M2): the 429 is fetched once the first request is at
    // its server, and the 503 is answered once the 429's fetch has returned.
    let connection = ConnectionId::generate();
    let client = plain(short_limits());
    let recorded = Arc::new(Notify::new());
    let server =
        MockServer::start([Reply::Gate(Arc::clone(&recorded), response(503, &[], b""))]).await;
    let blocked = MockServer::start([status(429, &[("retry-after", "30")])]).await;
    let (first, second) = tokio::join!(
        fetch_with(
            &client,
            server.url("/"),
            connection,
            5 * SECOND,
            BodyBudget::new()
        ),
        async {
            server.wait_for_requests(1).await;
            let second = fetch_with(
                &client,
                blocked.url("/"),
                connection,
                5 * SECOND,
                BodyBudget::new(),
            )
            .await;
            recorded.notify_one();
            second
        },
    );
    assert_eq!(second.response().status, StatusCode::TOO_MANY_REQUESTS);
    let response = first.response();
    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body_kind(&response.body), "NotRead");
    assert_eq!(response.report.attempts, 1);
    assert_eq!(
        response.report.stopped,
        Some(StopReason::DeadlineExceeded(Stage::Cooldown))
    );
}

#[tokio::test]
async fn names_that_fail_to_resolve_are_not_retried() {
    for kind in [
        io::ErrorKind::Other,
        io::ErrorKind::NotFound,
        io::ErrorKind::TimedOut,
    ] {
        let client = HttpClient::for_test(4, short_limits(), |builder| {
            builder
                .https_only(false)
                .dns_resolver(Arc::new(FailingResolver(kind)))
        });
        let call = fetch(
            &client,
            "http://ie-test.invalid:9/".parse().unwrap(),
            5 * SECOND,
        )
        .await;
        assert_eq!(
            call.error().kind(),
            TransportErrorKind::DnsFailed,
            "{kind:?}"
        );
        assert_eq!(call.report().attempts, 1);
        assert_eq!(call.report().stopped, None);
    }
}

#[tokio::test]
async fn a_name_that_never_resolves_is_a_retried_timeout() {
    let limits = Limits {
        connect_timeout: 100 * MILLI,
        ..short_limits()
    };
    let client = HttpClient::for_test(4, limits, |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(HangingResolver))
    });
    let call = fetch(
        &client,
        "http://ie-test.invalid:9/".parse().unwrap(),
        5 * SECOND,
    )
    .await;
    assert_eq!(call.error().kind(), TransportErrorKind::Timeout);
    assert_eq!(call.report().attempts, 3);
    assert_eq!(call.report().stopped, Some(StopReason::AttemptsExhausted));
    assert!(call.elapsed < 2 * SECOND);
}

/// The identification itself, on reqwest's errors (spec 2.3): a close before the response
/// goes through `hyper::Error::is_incomplete_message`; a body short of its
/// `Content-Length` goes through an `io::Error` of kind `UnexpectedEof`.
#[tokio::test]
async fn lost_connections_are_identified_by_type() {
    let reqwest = client::builder(MaxConcurrentRequests::DEFAULT, &short_limits())
        .https_only(false)
        .build()
        .unwrap();

    let server = MockServer::start([Reply::Close]).await;
    let error = reqwest.get(server.url("/")).send().await.unwrap_err();
    let findings = classify::scan(&error);
    assert!(findings.incomplete_message, "{findings:?}");
    assert_eq!(
        classify::classify(&error),
        TransportErrorKind::ConnectionLost
    );

    let mut short_body = head(200, &[], Some(100));
    short_body.extend_from_slice(&[b'x'; 50]);
    let server = MockServer::start([Reply::Send(short_body)]).await;
    let mut response = reqwest.get(server.url("/")).send().await.unwrap();
    let error = loop {
        match response.chunk().await {
            Ok(Some(_)) => {}
            Ok(None) => panic!("the short body was accepted"),
            Err(error) => break error,
        }
    };
    let findings = classify::scan(&error);
    assert!(
        findings.connection_lost && !findings.incomplete_message,
        "{findings:?}"
    );
    assert_eq!(
        classify::classify(&error),
        TransportErrorKind::ConnectionLost
    );
}

#[tokio::test]
async fn requests_in_flight_never_exceed_the_limit() {
    let limit = 2;
    let script = (0..8).map(|_| Reply::Delay(100 * MILLI, response(200, &[], b"ok")));
    let server = Arc::new(MockServer::start(script).await);
    let client = HttpClient::for_test(limit, short_limits(), |builder| builder.https_only(false));
    let lowest = Arc::new(Mutex::new(usize::MAX));
    let sampler = {
        let (client, lowest) = (client.clone(), Arc::clone(&lowest));
        tokio::spawn(async move {
            loop {
                let available = client.available_permits();
                {
                    let mut lowest = lowest.lock().unwrap();
                    *lowest = (*lowest).min(available);
                }
                sleep(5 * MILLI).await;
            }
        })
    };
    let mut calls = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let (client, server) = (client.clone(), Arc::clone(&server));
        calls.spawn(async move {
            fetch(&client, server.url("/"), 10 * SECOND)
                .await
                .body()
                .to_vec()
        });
    }
    bounded("the fetches", async {
        while let Some(body) = calls.join_next().await {
            assert_eq!(body.unwrap(), b"ok");
        }
    })
    .await;
    sampler.abort();
    assert_eq!(server.max_in_flight(), limit as usize);
    assert_eq!(
        *lowest.lock().unwrap(),
        0,
        "the sampler saw the permits in use"
    );
    assert_eq!(client.available_permits(), limit as usize);
}

#[tokio::test]
async fn the_retry_wait_holds_no_permit() {
    let server = MockServer::start([
        status(503, &[("retry-after", "1")]),
        ok(b"other"),
        ok(b"retried"),
    ])
    .await;
    let client = HttpClient::for_test(1, short_limits(), |builder| builder.https_only(false));
    let first = {
        let (client, url) = (client.clone(), server.url("/first"));
        tokio::spawn(async move { fetch(&client, url, 5 * SECOND).await.body().to_vec() })
    };
    server.wait_for_requests(1).await;
    eventually("the first fetch to release its permit", || {
        client.available_permits() == 1
    })
    .await;
    // While the first fetch waits for its retry, another one uses the only permit.
    let other = fetch(&client, server.url("/other"), 500 * MILLI).await;
    assert_eq!(other.body(), b"other");
    assert_eq!(bounded("the first fetch", first).await.unwrap(), b"retried");
    assert_eq!(server.request(1).request_line, "GET /other HTTP/1.1");
}

#[tokio::test]
async fn body_limits_hold_at_their_boundaries() {
    let limits = short_limits();
    let client = plain(limits);
    let exactly = vec![b'x'; 4096];
    let over = vec![b'x'; 4097];
    // (name, reply, outcome, bytes read, bytes stored; `None` when over the limit)
    let cases: Vec<(&str, Reply, &str, u64, Option<u64>)> = vec![
        (
            "2xx at the limit",
            ok(&exactly),
            "Complete",
            4096,
            Some(4096),
        ),
        (
            "2xx at the limit, chunked",
            Reply::Send(chunked(200, &[&exactly[..4000], &exactly[4000..]])),
            "Complete",
            4096,
            Some(4096),
        ),
        (
            "2xx over, by Content-Length",
            ok(&over),
            "transport.body_too_large",
            0,
            Some(0),
        ),
        (
            "2xx over, chunked",
            Reply::Send(chunked(200, &[&over[..4000], &over[4000..]])),
            "transport.body_too_large",
            4097,
            None,
        ),
        (
            "404 at the limit",
            Reply::Send(response(404, &[], &exactly[..256])),
            "Complete",
            256,
            Some(256),
        ),
        (
            "404 over, by Content-Length",
            Reply::Send(response(404, &[], &over[..257])),
            "TooLarge",
            0,
            Some(0),
        ),
        (
            "404 over, chunked",
            Reply::Send(chunked(404, &[&over[..200], &over[200..257]])),
            "TooLarge",
            257,
            None,
        ),
    ];
    for (name, reply, outcome, read, stored) in cases {
        let limit = if name.starts_with("404") { 256 } else { 4096 };
        let server = MockServer::start([reply]).await;
        let call = fetch(&client, server.url("/"), 5 * SECOND).await;
        let found = match &call.result {
            Ok(response) => body_kind(&response.body),
            Err(error) => error.code(),
        };
        assert_eq!(found, outcome, "{name}");
        let report = call.report();
        assert_eq!(report.body_bytes_read, read, "{name}");
        match stored {
            Some(stored) => assert_eq!(report.body_bytes_stored, stored, "{name}"),
            // The chunk that went over is read but neither stored nor charged.
            None => assert!(report.body_bytes_stored <= limit && limit < read, "{name}"),
        }
        assert_eq!(
            call.budget.remaining(),
            BodyBudget::RESOURCE_LIMIT - report.body_bytes_stored,
            "{name}"
        );
        assert_eq!(report.attempts, 1, "{name}");
    }
}

#[tokio::test]
async fn the_resource_budget_spans_attempts_and_keeps_the_status() {
    let client = plain(short_limits());

    // Exactly the budget left is accepted; one byte more is not.
    for (length, outcome) in [
        (100, "Complete"),
        (101, "transport.resource_bytes_exceeded"),
    ] {
        let server = MockServer::start([ok(&vec![b'x'; length])]).await;
        let call = fetch_with(
            &client,
            server.url("/"),
            ConnectionId::generate(),
            5 * SECOND,
            BodyBudget::with_remaining(100),
        )
        .await;
        let found = match &call.result {
            Ok(response) => body_kind(&response.body),
            Err(error) => error.code(),
        };
        assert_eq!(found, outcome);
    }

    // A non-2xx over the budget keeps its status and `Retry-After`.
    let server = MockServer::start([Reply::Send(response(
        404,
        &[("retry-after", "5")],
        &[b'x'; 50],
    ))])
    .await;
    let call = fetch_with(
        &client,
        server.url("/"),
        ConnectionId::generate(),
        5 * SECOND,
        BodyBudget::with_remaining(10),
    )
    .await;
    assert_eq!(
        call.error().kind(),
        TransportErrorKind::ResourceBytesExceeded
    );
    let report = call.report();
    assert_eq!(report.last_status, Some(StatusCode::NOT_FOUND));
    assert_eq!(report.retry_after, Some(RetryAfterKind::Seconds));

    // Bytes stored by a failed attempt count; retryable statuses are not read at all.
    let mut cut = head(200, &[], Some(100));
    cut.extend_from_slice(&[b'x'; 30]);
    let server = MockServer::start([
        Reply::Send(response(503, &[("retry-after", "0")], &[b'y'; 100])),
        Reply::Send(cut),
        ok(b"ok"),
    ])
    .await;
    let call = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"ok");
    let report = call.report();
    assert_eq!(report.attempts, 3);
    assert_eq!((report.body_bytes_read, report.body_bytes_stored), (32, 32));
    assert_eq!(call.budget.remaining(), BodyBudget::RESOURCE_LIMIT - 32);

    // A non-2xx body that cannot be read keeps its status.
    let mut cut = head(404, &[], Some(100));
    cut.extend_from_slice(&[b'x'; 10]);
    let server = MockServer::start([Reply::Send(cut)]).await;
    let call = fetch(&client, server.url("/"), 5 * SECOND).await;
    assert_eq!(call.response().status, StatusCode::NOT_FOUND);
    assert_eq!(body_kind(&call.response().body), "Unavailable");
    assert_eq!(
        (
            call.report().body_bytes_read,
            call.report().body_bytes_stored
        ),
        (10, 10)
    );
}

#[tokio::test]
async fn the_production_body_limit_is_32_mib() {
    let limit = Limits::PRODUCTION.success_body as usize;
    let client = HttpClient::for_test(4, Limits::PRODUCTION, |builder| builder.https_only(false));
    let body = vec![b'x'; limit + 1];
    let server = MockServer::start([
        ok(&body[..limit]),
        Reply::Send(chunked(200, &[&body[..limit / 2], &body[limit / 2..]])),
    ])
    .await;
    let exact = fetch(&client, server.url("/"), 30 * SECOND).await;
    assert_eq!(exact.body().len(), limit);
    let over = fetch(&client, server.url("/"), 30 * SECOND).await;
    assert_eq!(over.error().kind(), TransportErrorKind::BodyTooLarge);
    let report = over.report();
    assert_eq!(report.body_bytes_read, limit as u64 + 1);
    assert!(report.body_bytes_stored <= limit as u64);
    assert_eq!(
        over.budget.remaining(),
        BodyBudget::RESOURCE_LIMIT - report.body_bytes_stored
    );
}

#[tokio::test]
async fn dropping_a_fetch_in_flight_frees_its_permit_and_turn_at_once() {
    let server = MockServer::start([Reply::AwaitClose, ok(b"next")]).await;
    let client = HttpClient::for_test(1, short_limits(), |builder| builder.https_only(false));
    let connection = ConnectionId::generate();
    let fetch = {
        let (client, url) = (client.clone(), server.url("/"));
        tokio::spawn(async move {
            fetch_with(&client, url, connection, 30 * SECOND, BodyBudget::new()).await;
        })
    };
    server.wait_for_requests(1).await;
    assert_eq!(client.available_permits(), 0);
    fetch.abort();
    assert!(
        bounded("the aborted fetch", fetch)
            .await
            .unwrap_err()
            .is_cancelled()
    );
    assert_eq!(client.available_permits(), 1);
    assert!(client.idle(connection));
    let next = fetch_with(
        &client,
        server.url("/"),
        connection,
        SECOND,
        BodyBudget::new(),
    )
    .await;
    assert_eq!(next.body(), b"next");
    assert_eq!(granted(&client, connection), 2);
    // Observation only (spec 10.3): when the server saw the dropped connection close.
    let observed = Instant::now();
    while server.closed_after().is_empty() && observed.elapsed() < 2 * SECOND {
        sleep(10 * MILLI).await;
    }
    println!(
        "observed: server saw the close {:?} after the request",
        server.closed_after()
    );
}

async fn tls_call(client: &HttpClient, leaf: &Leaf) -> (Call, usize) {
    let server = MockServer::start_tls(leaf.acceptor(), [ok(b"secure")]).await;
    let call = fetch(client, server.https_url("/"), 10 * SECOND).await;
    (call, server.requests())
}

#[tokio::test]
async fn tls_certificates_are_verified() {
    let pki = Pki::generate();
    let ca = pki.ca_certificate();
    let with_ca = HttpClient::for_test(4, short_limits(), |builder| builder.tls_certs_only([ca]));

    let (trusted, requests) = tls_call(&with_ca, &pki.valid).await;
    assert_eq!(trusted.body(), b"secure");
    assert_eq!(requests, 1);

    let production = HttpClient::new(MaxConcurrentRequests::DEFAULT).unwrap();
    let cases = [
        (
            "the platform verifier and the test CA",
            &production,
            &pki.valid,
        ),
        ("a self-signed certificate", &with_ca, &pki.self_signed),
        ("a name mismatch", &with_ca, &pki.wrong_name),
        ("an expired certificate", &with_ca, &pki.expired),
    ];
    for (name, client, leaf) in cases {
        let (call, requests) = tls_call(client, leaf).await;
        assert_eq!(call.error().kind(), TransportErrorKind::TlsError, "{name}");
        assert_eq!(call.report().attempts, 1, "{name}");
        assert_eq!(call.report().stopped, None, "{name}");
        assert_eq!(requests, 0, "{name}");
    }
}

const PROXY_TEST: &str = "transport::tests::proxy_settings_in_the_environment_are_ignored";

/// L3: proxy settings in the environment are ignored, over HTTP and HTTPS. A child process
/// runs with every proxy variable pointing at a test proxy and nothing exempted from it:
/// `NO_PROXY`, `no_proxy` and `REQUEST_METHOD` (which makes the matcher ignore
/// `HTTP_PROXY`) are removed. There a control client with reqwest's defaults, which read
/// the environment, reaches the proxy over HTTP and HTTPS, so the setup works; IE's
/// clients go direct, and the proxy sees nothing more.
#[tokio::test]
async fn proxy_settings_in_the_environment_are_ignored() {
    if !is_child(PROXY_TEST) {
        let proxy = MockServer::start([ok(b"via proxy"), status(403, &[])]).await;
        let address = proxy.url("/").to_string();
        // The runtime keeps serving the proxy while the child runs.
        tokio::task::spawn_blocking(move || {
            let set: Vec<_> = [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
            ]
            .into_iter()
            .map(|name| (name, address.as_str()))
            .collect();
            run_child(
                PROXY_TEST,
                &set,
                &["NO_PROXY", "no_proxy", "REQUEST_METHOD"],
            );
        })
        .await
        .unwrap();
        assert_eq!(proxy.requests(), 2, "IE reached the proxy");
        let lines = [proxy.request(0).request_line, proxy.request(1).request_line];
        assert!(lines[0].starts_with("GET http://127.0.0.1:"), "{lines:?}");
        assert!(lines[1].starts_with("CONNECT 127.0.0.1:"), "{lines:?}");
        return;
    }
    for name in ["NO_PROXY", "no_proxy", "REQUEST_METHOD"] {
        assert!(std::env::var_os(name).is_none(), "{name}");
    }
    let server = MockServer::start([ok(b"direct")]).await;
    let pki = Pki::generate();
    let tls = MockServer::start_tls(pki.valid.acceptor(), [ok(b"secure")]).await;

    // The control: reqwest's defaults use the proxy, which answers the GET itself and
    // refuses the tunnel.
    let control = reqwest::Client::builder().build().unwrap();
    let via = control.get(server.url("/")).send().await.unwrap();
    assert_eq!(&via.bytes().await.unwrap()[..], b"via proxy");
    let control = reqwest::Client::builder()
        .tls_certs_only([pki.ca_certificate()])
        .build()
        .unwrap();
    assert!(control.get(tls.https_url("/")).send().await.is_err());
    assert_eq!((server.requests(), tls.requests()), (0, 0));

    // IE's settings go direct.
    let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
    assert_eq!(call.body(), b"direct");
    let client = HttpClient::for_test(4, short_limits(), |builder| {
        builder.tls_certs_only([pki.ca_certificate()])
    });
    assert_eq!(
        fetch(&client, tls.https_url("/"), 10 * SECOND).await.body(),
        b"secure"
    );
    // The production client, unchanged, connects directly and rejects the test
    // certificate; through the proxy it would have met the refused tunnel instead.
    let production = HttpClient::new(MaxConcurrentRequests::DEFAULT).unwrap();
    let call = fetch(&production, tls.https_url("/"), 10 * SECOND).await;
    assert_eq!(call.error().kind(), TransportErrorKind::TlsError);
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// L3: the production log filter, `cli::log_targets`, keeps IE's records and leaves out
/// every other target, `hyper_util`'s included, which logs where it connects. The same
/// fetches captured with every target show `hyper_util`'s records and the host, so the
/// comparison has something to find.
#[tokio::test]
async fn the_production_log_filter_keeps_only_ie_records() {
    if run_in_child(
        "transport::tests::the_production_log_filter_keeps_only_ie_records",
        &[],
    ) {
        return;
    }
    let (kept, everything) = (Captured::default(), Captured::default());
    let subscriber = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(kept.clone())
                .with_filter(crate::cli::log_targets(LevelFilter::TRACE)),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(everything.clone())
                .with_filter(LevelFilter::TRACE),
        );
    let logging = tracing::subscriber::set_default(subscriber);
    let server = MockServer::start([
        status(503, &[("retry-after", "0")]),
        ok(b"ok"),
        status(429, &[("retry-after", "30")]),
    ])
    .await;
    let client = plain(short_limits());
    assert_eq!(
        fetch(&client, server.url("/"), 5 * SECOND).await.body(),
        b"ok"
    );
    let limited = fetch(&client, server.url("/"), SECOND).await;
    assert_eq!(limited.response().status, StatusCode::TOO_MANY_REQUESTS);
    drop(logging);

    let (kept, everything) = (kept.text(), everything.text());
    assert!(everything.contains(" hyper_util::"), "{everything}");
    assert!(everything.contains("127.0.0.1"), "{everything}");
    for message in [
        "HTTP attempt received a response",
        "retrying the HTTP request",
        "recorded a 429 cooldown",
    ] {
        assert!(kept.contains(message), "{message} missing from {kept}");
    }
    for line in kept.lines() {
        assert!(line.contains(" integration_engine::transport"), "{line}");
    }
    assert!(!kept.contains("127.0.0.1"), "{kept}");
}

/// For each IE log record: its message and fields, whether the Connection it names had a
/// cooldown recorded when it was logged, and the free permits then.
#[derive(Clone)]
struct OrderProbe {
    client: HttpClient,
    connections: Vec<ConnectionId>,
    seen: Arc<Mutex<Vec<(String, bool, usize)>>>,
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for OrderProbe {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if !event.metadata().target().starts_with("integration_engine") {
            return;
        }
        let mut fields = String::new();
        let mut named = None;
        event.record(
            &mut |field: &tracing::field::Field, value: &dyn std::fmt::Debug| {
                let value = format!("{value:?}");
                if field.name() == "connection" {
                    named = self
                        .connections
                        .iter()
                        .find(|connection| connection.to_string() == value)
                        .copied();
                }
                fields.push_str(&format!("{}={value} ", field.name()));
            },
        );
        let cooling =
            named.is_some_and(|connection| self.client.limiter().cooling_down(connection));
        let permits = self.client.available_permits();
        self.seen.lock().unwrap().push((fields, cooling, permits));
    }
}

/// L2: a 429's cooldown is recorded before anything is logged about the response, and
/// so before the permit is released and the retry is decided, also when the 429 was
/// obtained after its attempt's deadline (R2-H1). Every record of the Connection sees the
/// cooldown; the first two still see the permit held. With a `Retry-After` that cannot be
/// represented (L1), the log, the report and the cooldown agree.
#[tokio::test]
async fn a_429_is_recorded_before_anything_is_logged() {
    if run_in_child(
        "transport::tests::a_429_is_recorded_before_anything_is_logged",
        &[],
    ) {
        return;
    }
    let limits = Limits {
        attempt_timeout: 300 * MILLI,
        ..short_limits()
    };
    let client = HttpClient::for_test(2, limits, |builder| builder.https_only(false));
    let (bounded_wait, forever, late) = (
        ConnectionId::generate(),
        ConnectionId::generate(),
        ConnectionId::generate(),
    );
    let probe = OrderProbe {
        client: client.clone(),
        connections: vec![bounded_wait, forever, late],
        seen: Arc::default(),
    };
    let logging =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(probe.clone()));
    // The third 429 is obtained after its attempt's deadline (R2-H1).
    let cases = [
        (bounded_wait, "30", false),
        (forever, "18446744073709551615", false),
        (late, "30", true),
    ];
    for (connection, value, is_late) in cases {
        let server = MockServer::start([status(429, &[("retry-after", value)])]).await;
        if is_late {
            deadline::late::arm();
        }
        let call = fetch_with(
            &client,
            server.url("/"),
            connection,
            5 * SECOND,
            BodyBudget::new(),
        )
        .await;
        assert_eq!(
            call.report().last_status,
            Some(StatusCode::TOO_MANY_REQUESTS)
        );
        assert_eq!(call.result.is_err(), is_late);
        let next = fetch_with(
            &client,
            server.url("/"),
            connection,
            SECOND,
            BodyBudget::new(),
        )
        .await;
        assert_eq!(next.error().kind(), TransportErrorKind::CoolingDown);
    }
    drop(logging);

    let seen = probe.seen.lock().unwrap().clone();
    for (connection, _, is_late) in cases {
        let name = format!("connection={connection} ");
        let records: Vec<_> = seen
            .iter()
            .filter(|(fields, ..)| fields.contains(&name))
            .collect();
        let messages: Vec<_> = records
            .iter()
            .map(|(fields, ..)| fields.split(" connection=").next().unwrap())
            .collect();
        let third = if is_late {
            "message=HTTP response arrived after the attempt's deadline"
        } else {
            "message=not retrying the HTTP request"
        };
        assert_eq!(
            messages[..3],
            [
                "message=HTTP attempt received a response",
                "message=recorded a 429 cooldown for the connection",
                third,
            ],
            "{records:?}"
        );
        assert!(
            records.iter().all(|(_, cooling, _)| *cooling),
            "{records:?}"
        );
        // The permit is held while the 429 is logged, and released after.
        let permits: Vec<_> = records[..3].iter().map(|(.., permits)| *permits).collect();
        assert_eq!(permits, [1, 1, 2], "{records:?}");
    }
    let forever_429 = seen
        .iter()
        .find(|(fields, ..)| {
            fields.contains(&format!("connection={forever} "))
                && fields.contains("recorded a 429 cooldown")
        })
        .unwrap();
    assert!(
        forever_429.0.contains("retry_after=Some(Unrepresentable)"),
        "{forever_429:?}"
    );
}

/// Every log record at TRACE, every error's `Display` and `Debug`, and every report of
/// fetches that succeed, retry, are rate limited and fail leave out the token, the cursor
/// and the bodies (spec 10.2, R-4). All targets are captured, the dependencies' included,
/// though production logging keeps only IE's; `hyper_util` logs the host and port at TRACE,
/// which are fixed per provider and not secret.
#[tokio::test]
async fn secrets_never_reach_logs_errors_or_reports() {
    if run_in_child(
        "transport::tests::secrets_never_reach_logs_errors_or_reports",
        &[],
    ) {
        return;
    }
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(captured.clone())
        .finish();
    let logging = tracing::subscriber::set_default(subscriber);

    let body = BODY_MARKER.as_bytes();
    let mut cut = head(200, &[], Some(1000));
    cut.extend_from_slice(body);
    let server = MockServer::start([
        Reply::Send(response(503, &[("retry-after", "0")], body)),
        Reply::Send(response(429, &[("retry-after", BODY_MARKER)], body)),
        Reply::Send(response(404, &[], body)),
        Reply::Send(cut.clone()),
        Reply::Send(cut.clone()),
        Reply::Send(cut),
        ok(body),
    ])
    .await;
    let client = plain(short_limits());
    let url = server.url(&format!("/tasks?cursor={CURSOR_MARKER}"));
    let mut outputs = Vec::new();
    for _ in 0..4 {
        let call = fetch(&client, url.clone(), 5 * SECOND).await;
        outputs.push(format!("{:?}", call.report()));
        if let Err(error) = &call.result {
            outputs.push(format!("{error} {error:?}"));
            assert!(std::error::Error::source(error).is_none());
        }
    }
    let unresolved = HttpClient::for_test(4, short_limits(), |builder| {
        builder
            .https_only(false)
            .dns_resolver(Arc::new(FailingResolver(io::ErrorKind::Other)))
    });
    let failed = fetch(
        &unresolved,
        format!("http://ie-test.invalid/?cursor={CURSOR_MARKER}")
            .parse()
            .unwrap(),
        5 * SECOND,
    )
    .await;
    let error = failed.error();
    outputs.push(format!("{error} {error:?}"));
    outputs.push(format!("{:?}", token()));
    drop(logging);

    let logs = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("HTTP attempt received a response"), "{logs}");
    assert!(logs.contains("recorded a 429 cooldown"), "{logs}");
    assert!(logs.contains("retrying the HTTP request"), "{logs}");
    for text in outputs.iter().chain([&logs]) {
        for marker in [TOKEN_MARKER, CURSOR_MARKER, BODY_MARKER] {
            assert!(!text.contains(marker), "{marker} in {text}");
        }
    }
}

/// F-2, M1: a fetch dropped once its request has reached the resolver, which shows that
/// the send began (the grant count alone would not), frees its permit, turn and state at
/// once and keeps its token spent; the Connection's next fetch goes ahead.
#[tokio::test]
async fn dropping_a_fetch_after_send_keeps_the_token_spent() {
    let (client, mut looked_up) = signalling(short_limits());
    let connection = ConnectionId::generate();
    let token = token();
    let request = request_for(hanging_url(), &token, connection);
    let mut budget = BodyBudget::new();
    tokio::select! {
        result = client.get(&request, &mut budget) => {
            panic!("the fetch ended: {:?}", result.map(|response| response.status));
        }
        lookup = bounded("the lookup", looked_up.recv()) => assert_eq!(lookup, Some(())),
    }
    // The fetch is dropped.
    assert_eq!(client.available_permits(), 1);
    assert!(client.idle(connection));
    assert_eq!(granted(&client, connection), 1, "the token was returned");
    assert_eq!(budget.remaining(), BodyBudget::RESOURCE_LIMIT);

    let server = MockServer::start([ok(b"next")]).await;
    let next = fetch_with(
        &client,
        server.url("/"),
        connection,
        5 * SECOND,
        BodyBudget::new(),
    )
    .await;
    assert_eq!(next.body(), b"next");
    assert_eq!(granted(&client, connection), 2);
}

/// M1: a fetch dropped after the headers and part of the body were read keeps the bytes
/// it stored charged to the budget and its token spent, frees its permit, turn and state,
/// and the Connection's next fetch goes ahead.
#[tokio::test]
async fn dropping_a_fetch_mid_body_keeps_what_it_spent() {
    let mut partial = head(200, &[], Some(100));
    partial.extend_from_slice(&[b'x'; 10]);
    let server = MockServer::start([Reply::SendThenHang(partial), ok(b"next")]).await;
    let client = HttpClient::for_test(1, short_limits(), |builder| builder.https_only(false));
    let connection = ConnectionId::generate();
    let token = token();
    let request = request_for(server.url("/"), &token, connection);
    let (charged, mut stored) = watch::channel(0);
    let mut budget = BodyBudget::observed(BodyBudget::RESOURCE_LIMIT, charged);
    tokio::select! {
        result = client.get(&request, &mut budget) => {
            panic!("the fetch ended: {:?}", result.map(|response| response.status));
        }
        ten = bounded("the partial body", stored.wait_for(|total| *total >= 10)) => {
            assert_eq!(*ten.unwrap(), 10);
        }
    }
    // The fetch is dropped mid-body.
    assert_eq!(budget.remaining(), BodyBudget::RESOURCE_LIMIT - 10);
    assert_eq!(client.available_permits(), 1);
    assert!(client.idle(connection));
    assert_eq!(granted(&client, connection), 1, "the token was returned");

    let next = fetch_with(
        &client,
        server.url("/"),
        connection,
        5 * SECOND,
        BodyBudget::new(),
    )
    .await;
    assert_eq!(next.body(), b"next");
    assert_eq!(granted(&client, connection), 2);
}

/// A handshake the server ends without a TLS alert is another connect failure: not a TLS
/// error, not retried.
#[tokio::test]
async fn other_connect_failures_are_not_retried() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let accepts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let server = {
        let accepts = Arc::clone(&accepts);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                accepts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                // Read the ClientHello so the close is a clean EOF, not a reset.
                let mut hello = [0; 4096];
                let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut hello).await;
                drop(stream);
            }
        })
    };
    let pki = Pki::generate();
    let ca = pki.ca_certificate();
    let client = HttpClient::for_test(4, short_limits(), |builder| builder.tls_certs_only([ca]));
    let url = format!("https://{address}/").parse().unwrap();
    let call = fetch(&client, url, 10 * SECOND).await;
    server.abort();
    assert_eq!(call.error().kind(), TransportErrorKind::ConnectError);
    assert_eq!(call.report().attempts, 1);
    assert_eq!(accepts.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn retry_after_is_used_for_every_retryable_server_error() {
    let calls = [500, 502, 504].map(|code| async move {
        let server = MockServer::start([status(code, &[("retry-after", "1")]), ok(b"ok")]).await;
        let call = fetch(&plain(short_limits()), server.url("/"), 5 * SECOND).await;
        (code, call)
    });
    for (code, call) in futures_join(calls).await {
        assert_eq!(call.body(), b"ok", "{code}");
        assert!(call.report().waited.backoff >= 990 * MILLI, "{code}");
    }
}

/// Runs the futures concurrently and returns their outputs in order.
async fn futures_join<F: std::future::Future>(futures: [F; 3]) -> [F::Output; 3] {
    let [a, b, c] = futures;
    let (a, b, c) = tokio::join!(a, b, c);
    [a, b, c]
}
