use std::time::UNIX_EPOCH;

use reqwest::header::HeaderValue;

use super::*;
use crate::transport::test_support::latest_instant;

const SECOND: Duration = Duration::from_secs(1);

fn headers(entries: &[(&str, &[u8])]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in entries {
        map.append(
            reqwest::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_bytes(value).unwrap(),
        );
    }
    map
}

fn parse(entries: &[(&str, &[u8])]) -> RetryAfter {
    RetryAfter::parse(&headers(entries), SystemTime::now(), Instant::now())
}

/// Parses as received at the wall clock `received`.
fn parse_at(entries: &[(&str, &[u8])], received: SystemTime) -> RetryAfter {
    RetryAfter::parse(&headers(entries), received, Instant::now())
}

/// 1994-11-06 08:49:07 UTC, 30 seconds before the dates in `DATES`.
fn reference() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(784_111_747)
}

/// 1994-11-06 08:49:37 UTC in the three formats of RFC 9110.
const DATES: [&str; 3] = [
    "Sun, 06 Nov 1994 08:49:37 GMT",
    "Sunday, 06-Nov-94 08:49:37 GMT",
    "Sun Nov  6 08:49:37 1994",
];

#[test]
fn delay_seconds() {
    assert_eq!(parse(&[]), RetryAfter::Missing);
    for (text, seconds) in [
        ("0", 0),
        ("1", 1),
        ("60", 60),
        ("61", 61),
        (" 5\t", 5),
        ("007", 7),
    ] {
        assert_eq!(
            parse(&[("retry-after", text.as_bytes())]),
            RetryAfter::Valid(Duration::from_secs(seconds), RetryAfterKind::Seconds),
            "{text:?}"
        );
    }
    // `u64::MAX` seconds parse, but cannot be added to any instant (L1).
    for text in [
        "18446744073709551615",
        "18446744073709551616",
        "99999999999999999999999999999999",
    ] {
        assert_eq!(
            parse(&[("retry-after", text.as_bytes())]),
            RetryAfter::Unrepresentable
        );
    }
}

#[test]
fn http_dates_use_the_servers_clock() {
    for date in DATES {
        let with_server_date = parse_at(
            &[
                ("retry-after", date.as_bytes()),
                ("date", b"Sun, 06 Nov 1994 08:49:07 GMT"),
            ],
            // The local clock is far off; the server's `Date` wins.
            UNIX_EPOCH,
        );
        assert_eq!(
            with_server_date,
            RetryAfter::Valid(30 * SECOND, RetryAfterKind::Date),
            "{date}"
        );
        let local = parse_at(&[("retry-after", date.as_bytes())], reference());
        assert_eq!(local, RetryAfter::Valid(30 * SECOND, RetryAfterKind::Date));
    }
    // An unusable `Date` falls back to the local clock.
    for date in [
        &[b"not a date" as &[u8]][..],
        &[
            b"Sun, 06 Nov 1994 08:49:07 GMT",
            b"Sun, 06 Nov 1994 08:49:07 GMT",
        ],
    ] {
        let mut entries = vec![("retry-after", DATES[0].as_bytes())];
        entries.extend(date.iter().map(|value| ("date", *value)));
        assert_eq!(
            parse_at(&entries, reference()),
            RetryAfter::Valid(30 * SECOND, RetryAfterKind::Date)
        );
    }
    // A date in the past means no wait.
    assert_eq!(
        parse_at(
            &[("retry-after", DATES[0].as_bytes())],
            reference() + 3600 * SECOND
        ),
        RetryAfter::Valid(Duration::ZERO, RetryAfterKind::Date)
    );
}

/// L1: a number that parses but cannot be added to the time the response arrived is
/// `Unrepresentable`, so the report, the logs, the cooldown and the retry decision agree.
#[test]
fn a_wait_past_the_end_of_time_is_unrepresentable() {
    let latest = latest_instant();
    let five = headers(&[("retry-after", b"5")]);
    assert_eq!(
        RetryAfter::parse(&five, SystemTime::now(), latest),
        RetryAfter::Unrepresentable
    );
    // The same value from an ordinary instant is five seconds.
    assert_eq!(
        RetryAfter::parse(&five, SystemTime::now(), Instant::now()),
        RetryAfter::Valid(5 * SECOND, RetryAfterKind::Seconds)
    );
    // Its kind, cooldown and retry decision are all those of an unrepresentable value.
    let parsed = RetryAfter::parse(&five, SystemTime::now(), latest);
    assert_eq!(parsed.kind(), Some(RetryAfterKind::Unrepresentable));
    assert_eq!(parsed.cooldown(60 * SECOND), None);
    let now = Instant::now();
    assert_eq!(
        next(1, now, parsed, now + 3600 * SECOND, &Limits::PRODUCTION),
        Next::Stop(StopReason::WaitTooLong)
    );
}

#[test]
fn malformed_ambiguous_and_repeated_values_are_invalid() {
    for value in [
        &b""[..],
        b" ",
        b"+5",
        b"-1",
        b"5.0",
        b"5s",
        b"5, 10",
        b"0x10",
        b"Sun, 06 Nov 1994 08:49:37 GMT, Sun, 06 Nov 1994 08:49:38 GMT",
        "\u{ff15}".as_bytes(),
        b"\xff",
    ] {
        assert_eq!(
            parse(&[("retry-after", value)]),
            RetryAfter::Invalid,
            "{value:?}"
        );
    }
    assert_eq!(
        parse(&[("retry-after", b"5"), ("retry-after", b"5")]),
        RetryAfter::Invalid
    );
}

#[test]
fn kinds_and_cooldowns() {
    let default = 60 * SECOND;
    let cases = [
        (RetryAfter::Missing, None, Some(default)),
        (
            RetryAfter::Valid(5 * SECOND, RetryAfterKind::Seconds),
            Some(RetryAfterKind::Seconds),
            Some(5 * SECOND),
        ),
        (
            RetryAfter::Valid(3600 * SECOND, RetryAfterKind::Date),
            Some(RetryAfterKind::Date),
            Some(3600 * SECOND),
        ),
        (
            RetryAfter::Unrepresentable,
            Some(RetryAfterKind::Unrepresentable),
            None,
        ),
        (
            RetryAfter::Invalid,
            Some(RetryAfterKind::Invalid),
            Some(default),
        ),
    ];
    for (retry_after, kind, cooldown) in cases {
        assert_eq!(retry_after.kind(), kind);
        assert_eq!(retry_after.cooldown(default), cooldown);
    }
}

#[test]
fn retryable_statuses() {
    for status in 100..=599 {
        let status = StatusCode::from_u16(status).unwrap();
        assert_eq!(
            is_retryable(status),
            [429, 500, 502, 503, 504].contains(&status.as_u16()),
            "{status}"
        );
    }
}

#[test]
fn next_uses_the_longer_of_the_backoff_and_retry_after() {
    let limits = Limits::PRODUCTION;
    let at = Instant::now();
    let deadline = at + 300 * SECOND;
    let seconds = |n| RetryAfter::Valid(n * SECOND, RetryAfterKind::Seconds);
    let cases = [
        (1, RetryAfter::Missing, Next::Retry(at + SECOND)),
        (2, RetryAfter::Missing, Next::Retry(at + 2 * SECOND)),
        (1, seconds(0), Next::Retry(at + SECOND)),
        (2, seconds(1), Next::Retry(at + 2 * SECOND)),
        (1, seconds(5), Next::Retry(at + 5 * SECOND)),
        (1, seconds(60), Next::Retry(at + 60 * SECOND)),
        (1, seconds(61), Next::Stop(StopReason::WaitTooLong)),
        (
            1,
            RetryAfter::Unrepresentable,
            Next::Stop(StopReason::WaitTooLong),
        ),
        (
            1,
            RetryAfter::Invalid,
            Next::Stop(StopReason::InvalidRetryAfter),
        ),
        (
            3,
            RetryAfter::Missing,
            Next::Stop(StopReason::AttemptsExhausted),
        ),
        // Out of attempts outranks the other reasons.
        (
            3,
            RetryAfter::Invalid,
            Next::Stop(StopReason::AttemptsExhausted),
        ),
        (
            0,
            RetryAfter::Missing,
            Next::Stop(StopReason::AttemptsExhausted),
        ),
    ];
    for (attempts, retry_after, expected) in cases {
        assert_eq!(
            next(attempts, at, retry_after, deadline, &limits),
            expected,
            "{attempts} {retry_after:?}"
        );
    }
}

#[test]
fn next_stops_when_the_wait_reaches_the_deadline() {
    let limits = Limits::PRODUCTION;
    let at = Instant::now();
    let wait = RetryAfter::Valid(10 * SECOND, RetryAfterKind::Seconds);
    assert_eq!(
        next(1, at, wait, at + 10 * SECOND, &limits),
        Next::Stop(StopReason::DeadlineExceeded(Stage::Backoff))
    );
    assert_eq!(
        next(
            1,
            at,
            wait,
            at + 10 * SECOND + Duration::from_nanos(1),
            &limits
        ),
        Next::Retry(at + 10 * SECOND)
    );
}

#[test]
fn next_treats_an_unrepresentable_time_as_too_long() {
    let latest = latest_instant();
    assert_eq!(
        next(1, latest, RetryAfter::Missing, latest, &Limits::PRODUCTION),
        Next::Stop(StopReason::WaitTooLong)
    );
}
