use super::*;
use crate::transport::test_support::TOKEN_MARKER;

const MIB: u64 = 1024 * 1024;

#[test]
fn authorization_is_a_sensitive_bearer_header() {
    let token = ExternalAccessToken::new(TOKEN_MARKER.to_owned()).unwrap();
    let value = authorization(&token).unwrap();
    assert!(value.is_sensitive());
    assert_eq!(
        value.as_bytes(),
        format!("Bearer {TOKEN_MARKER}").as_bytes()
    );
    assert!(!format!("{value:?}").contains(TOKEN_MARKER));
}

#[test]
fn user_agent_names_the_crate_version() {
    assert_eq!(
        USER_AGENT,
        format!("integration-engine/{}", env!("CARGO_PKG_VERSION"))
    );
}

fn verdict(result: Option<BodyRead>) -> &'static str {
    match result {
        None => "fits",
        Some(BodyRead::OverResponseLimit) => "response",
        Some(BodyRead::OverResourceLimit) => "resource",
        Some(BodyRead::Complete(_) | BodyRead::Failed(_)) => unreachable!(),
    }
}

#[test]
fn limits_accept_exactly_the_limit() {
    let success = Limits::PRODUCTION.success_body;
    let error = Limits::PRODUCTION.error_body;
    let resource = BodyBudget::RESOURCE_LIMIT;
    assert_eq!((success, error, resource), (32 * MIB, 64 * 1024, 128 * MIB));
    let cases = [
        // (stored, chunk, response limit, budget left)
        (0, success, success, resource, "fits"),
        (0, success + 1, success, resource, "response"),
        (success - 1, 1, success, resource, "fits"),
        (success - 1, 2, success, resource, "response"),
        (0, error, error, resource, "fits"),
        (0, error + 1, error, resource, "response"),
        (0, 10, success, 10, "fits"),
        (0, 11, success, 10, "resource"),
        (5, 6, success, 5, "resource"),
        // Over both: the response's limit is reported.
        (0, success + 1, success, 1, "response"),
        // An overflow is over the limit, never a wrap-around.
        (u64::MAX, 1, u64::MAX, u64::MAX, "response"),
        (1, u64::MAX, u64::MAX, u64::MAX, "response"),
    ];
    for (stored, chunk, limit, remaining, expected) in cases {
        assert_eq!(
            verdict(over_limit(stored, chunk, limit, remaining)),
            expected,
            "{stored} + {chunk} within {limit}, {remaining} left"
        );
    }
}

#[test]
fn a_resource_budget_spans_four_full_responses() {
    let success = Limits::PRODUCTION.success_body;
    let mut remaining = BodyBudget::new().remaining();
    for _ in 0..4 {
        assert!(over_limit(0, success, success, remaining).is_none());
        remaining -= success;
    }
    assert_eq!(remaining, 0);
    assert_eq!(verdict(over_limit(0, 1, success, remaining)), "resource");
    assert!(over_limit(0, 0, success, remaining).is_none());
}

#[test]
fn the_buffer_never_grows_past_its_limit() {
    let mut body = Vec::new();
    for _ in 0..100 {
        reserve_within(&mut body, 7, 500);
        body.extend_from_slice(&[0; 7]);
        assert!(body.capacity() <= 500, "{}", body.capacity());
        if body.len() + 7 > 500 {
            break;
        }
    }
    let mut exact = Vec::with_capacity(4);
    reserve_within(&mut exact, 6, 10);
    assert!(exact.capacity() >= 6 && exact.capacity() <= 10);
}
