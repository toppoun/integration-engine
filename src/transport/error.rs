use thiserror::Error;

use super::AttemptReport;

/// What went wrong, as a stable code and a fixed message. It keeps no library error, URL,
/// header or body: only what classification needed was taken from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportErrorKind {
    ClientBuild,
    DeadlineExceeded,
    RateLimitWaitExceeded,
    CoolingDown,
    RateStateExhausted,
    Timeout,
    ConnectFailed,
    ConnectionLost,
    DnsFailed,
    TlsError,
    ConnectError,
    ResponseError,
    BodyTooLarge,
    ResourceBytesExceeded,
    Internal,
}

impl TransportErrorKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::ClientBuild => "transport.client_build",
            Self::DeadlineExceeded => "transport.deadline_exceeded",
            Self::RateLimitWaitExceeded => "transport.rate_limit_wait_exceeded",
            Self::CoolingDown => "transport.cooling_down",
            Self::RateStateExhausted => "transport.rate_state_exhausted",
            Self::Timeout => "transport.timeout",
            Self::ConnectFailed => "transport.connect_failed",
            Self::ConnectionLost => "transport.connection_lost",
            Self::DnsFailed => "transport.dns_failed",
            Self::TlsError => "transport.tls_error",
            Self::ConnectError => "transport.connect_error",
            Self::ResponseError => "transport.response_error",
            Self::BodyTooLarge => "transport.body_too_large",
            Self::ResourceBytesExceeded => "transport.resource_bytes_exceeded",
            Self::Internal => "transport.internal",
        }
    }

    /// Whether an attempt that failed this way is tried again (within the attempt limit,
    /// the wait limit and the deadline).
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::ConnectFailed | Self::ConnectionLost
        )
    }

    fn message(self) -> &'static str {
        match self {
            Self::ClientBuild => "could not build the HTTP client",
            Self::DeadlineExceeded => "the deadline passed before the request was sent",
            Self::RateLimitWaitExceeded => "the rate limit wait would exceed its limit",
            Self::CoolingDown => "the connection is cooling down after a 429 response",
            Self::RateStateExhausted => "too many connections hold rate limit state",
            Self::Timeout => "the HTTP request timed out",
            Self::ConnectFailed => "could not connect to the server",
            Self::ConnectionLost => "the connection was lost during the request",
            Self::DnsFailed => "could not resolve the server name",
            Self::TlsError => "the TLS connection failed",
            Self::ConnectError => "the connection to the server failed",
            Self::ResponseError => "the HTTP request or response failed",
            Self::BodyTooLarge => "the response body exceeded its size limit",
            Self::ResourceBytesExceeded => "the response bodies exceeded the resource size limit",
            Self::Internal => "internal transport error",
        }
    }
}

/// A failed `get`, with the record of the attempts made. It has no source. The report is
/// boxed to keep the `Err` of `get` small.
#[derive(Clone, Debug, Error)]
#[error("{}", .kind.message())]
pub struct TransportError {
    kind: TransportErrorKind,
    report: Box<AttemptReport>,
}

impl TransportError {
    pub(super) fn new(kind: TransportErrorKind, report: AttemptReport) -> Self {
        Self {
            kind,
            report: Box::new(report),
        }
    }

    pub fn kind(&self) -> TransportErrorKind {
        self.kind
    }

    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub fn report(&self) -> &AttemptReport {
        &self.report
    }
}
