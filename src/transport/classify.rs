//! Classification of reqwest errors (spec 3.5). Only types and `io::ErrorKind` are used,
//! never a message, `Display` or `Debug`.

use std::{
    error::Error,
    io::{self, ErrorKind},
};

use super::TransportErrorKind;

/// The most error nodes looked at, counting the errors inside `io::Error`s. Guards against
/// a cyclic or unreasonably deep chain.
const MAX_CHAIN_NODES: usize = 16;

/// What the walk over the source chain found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Findings {
    pub(super) rustls: bool,
    pub(super) incomplete_message: bool,
    /// An `io::Error` of a kind that identifies a transient connect failure.
    pub(super) connect_failure: bool,
    /// An `io::Error` of a kind that identifies a lost connection.
    pub(super) connection_lost: bool,
}

/// Classifies in the approved order: DNS, TLS, timeout, then the rest.
pub(super) fn classify(error: &reqwest::Error) -> TransportErrorKind {
    if error.is_dns() {
        return TransportErrorKind::DnsFailed;
    }
    let findings = scan(error);
    if findings.rustls {
        return TransportErrorKind::TlsError;
    }
    if error.is_timeout() {
        return TransportErrorKind::Timeout;
    }
    if error.is_connect() {
        return if findings.connect_failure {
            TransportErrorKind::ConnectFailed
        } else {
            TransportErrorKind::ConnectError
        };
    }
    if findings.incomplete_message || findings.connection_lost {
        return TransportErrorKind::ConnectionLost;
    }
    TransportErrorKind::ResponseError
}

/// Walks the chain from `root`. At an `io::Error` that wraps an error, the wrapped error is
/// the next node: `io::Error::source` would skip it and return the wrapped error's source.
pub(super) fn scan(root: &(dyn Error + 'static)) -> Findings {
    let mut findings = Findings::default();
    let mut node = Some(root);
    for _ in 0..MAX_CHAIN_NODES {
        let Some(current) = node else {
            break;
        };
        findings.rustls |= current.is::<rustls::Error>();
        findings.incomplete_message |= current
            .downcast_ref::<hyper::Error>()
            .is_some_and(hyper::Error::is_incomplete_message);
        let io = current.downcast_ref::<io::Error>();
        if let Some(io) = io {
            let kind = io.kind();
            findings.connect_failure |= matches!(
                kind,
                ErrorKind::ConnectionRefused
                    | ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::HostUnreachable
                    | ErrorKind::NetworkUnreachable
            );
            findings.connection_lost |= matches!(
                kind,
                ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::BrokenPipe
                    | ErrorKind::UnexpectedEof
            );
        }
        node = match io.and_then(io::Error::get_ref) {
            Some(inner) => Some(inner as &(dyn Error + 'static)),
            None => current.source(),
        };
    }
    findings
}

#[cfg(test)]
mod tests;
