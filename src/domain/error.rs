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
}
