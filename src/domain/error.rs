use thiserror::Error;

/// A value that violates a domain invariant.
///
/// Messages name the rejected field only. They never include the input value, which may come
/// from an external service.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("connection ID must be an RFC 9562 UUID version 7")]
    ConnectionId,
    #[error("{0} must not be empty")]
    Empty(&'static str),
    #[error("priority must be from 1 to 4")]
    Priority,
    #[error("duration amount must be positive")]
    DurationAmount,
    #[error("{0} is more precise than one microsecond")]
    SubMicrosecond(&'static str),
    #[error("{0} is a leap second")]
    LeapSecond(&'static str),
    #[error("{0} is outside the PostgreSQL date and time range")]
    OutOfRange(&'static str),
    #[error("unknown {0}")]
    Unknown(&'static str),
    #[error("{0} is not an RFC 3339 date and time")]
    Rfc3339(&'static str),
    #[error("{0} has more than nine fractional second digits")]
    FractionDigits(&'static str),
    #[error("{0} is outside the years 0000 to 9999 that RFC 3339 can show in UTC")]
    Rfc3339Year(&'static str),
    #[error("{0} is not a date in the form YYYY-MM-DD")]
    Date(&'static str),
    #[error("{0} is not a local date and time in the form YYYY-MM-DDThh:mm:ss")]
    LocalDateTime(&'static str),
    #[error("API key ID must be an RFC 9562 UUID version 7")]
    ApiKeyId,
    #[error("API key name must be from 1 to 100 characters")]
    ApiKeyNameLength,
    #[error("API key name must not consist of white space only")]
    ApiKeyNameBlank,
    #[error("API key name must not contain control or bidirectional control characters")]
    ApiKeyNameCharacter,
    #[error("API key name must not be an API key or a hash")]
    ApiKeyNameSecret,
    #[error("expires_at must be later than created_at")]
    ExpiresAt,
}
