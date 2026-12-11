use super::*;

const MARKER: &str = "ie-test-secret-token-marker";

#[test]
fn accepts_b64tokens_within_the_length_limit() {
    for value in [
        "a".to_owned(),
        "A1-._~+/".to_owned(),
        "abc=".to_owned(),
        "abc==".to_owned(),
        MARKER.to_owned(),
        "x".repeat(MAX_EXTERNAL_TOKEN_LEN),
        format!("{}=", "x".repeat(MAX_EXTERNAL_TOKEN_LEN - 1)),
    ] {
        let token = ExternalAccessToken::new(value.clone()).unwrap();
        assert_eq!(token.expose(), value.as_bytes());
    }
}

#[test]
fn rejects_lengths_outside_the_limit() {
    assert_eq!(
        ExternalAccessToken::new(String::new()).unwrap_err(),
        InvalidExternalToken::Length
    );
    assert_eq!(
        ExternalAccessToken::new("x".repeat(MAX_EXTERNAL_TOKEN_LEN + 1)).unwrap_err(),
        InvalidExternalToken::Length
    );
}

#[test]
fn rejects_values_that_are_not_b64tokens() {
    for value in [
        "=", "==", "=a", "a=b", "a=b=", "a b", " a", "a ", "a\t", "a\nb", "a\"", "a,b", "a;b",
        "a%20", "a\u{7f}", "é", "a\0",
    ] {
        assert_eq!(
            ExternalAccessToken::new(value.to_owned()).unwrap_err(),
            InvalidExternalToken::Format,
            "accepted {value:?}"
        );
    }
}

#[test]
fn takes_over_the_buffer_without_copying() {
    let mut value = String::with_capacity(64);
    value.push_str(MARKER);
    let pointer = value.as_ptr();
    let capacity = value.capacity();
    let token = ExternalAccessToken::new(value).unwrap();
    assert_eq!(token.bytes.as_ptr(), pointer);
    assert_eq!(token.bytes.capacity(), capacity);
}

/// The initialized bytes are checked; the spare capacity cannot be read without `unsafe`,
/// and the freed buffer cannot be read at all, so those parts are a stated limit of the test.
#[test]
fn erase_zeroes_the_contents_in_place() {
    let mut bytes = Vec::with_capacity(64);
    bytes.extend_from_slice(MARKER.as_bytes());
    let pointer = bytes.as_ptr();
    erase(&mut bytes);
    assert_eq!(bytes.as_ptr(), pointer);
    assert_eq!(bytes.capacity(), 64);
    assert!(bytes.iter().all(|&b| b == 0));
}

#[test]
fn debug_and_errors_never_show_the_value() {
    let token = ExternalAccessToken::new(MARKER.to_owned()).unwrap();
    assert_eq!(format!("{token:?}"), "ExternalAccessToken(<redacted>)");
    let error = ExternalAccessToken::new(format!("{MARKER} ")).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(MARKER));
}
