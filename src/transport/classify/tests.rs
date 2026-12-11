use std::fmt;

use rustls::CertificateError;

use super::*;

/// A link of a test chain. Its text never matters: classification does not read it.
#[derive(Debug)]
struct Link(Option<Box<dyn Error + Send + Sync>>);

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("link")
    }
}

impl Error for Link {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0
            .as_deref()
            .map(|error| error as &(dyn Error + 'static))
    }
}

/// An error whose source is itself.
#[derive(Debug)]
struct Cycle;

impl fmt::Display for Cycle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cycle")
    }
}

impl Error for Cycle {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self)
    }
}

fn tls_error() -> Box<dyn Error + Send + Sync> {
    Box::new(rustls::Error::InvalidCertificate(
        CertificateError::UnknownIssuer,
    ))
}

/// Puts `tail` at node number `position` of a chain, counting the root as 1.
fn at_node(position: usize, tail: Box<dyn Error + Send + Sync>) -> Box<dyn Error + Send + Sync> {
    (1..position).fold(tail, |error, _| Box::new(Link(Some(error))))
}

fn scan_boxed(error: &(dyn Error + Send + Sync + 'static)) -> Findings {
    scan(error)
}

#[test]
fn io_source_skips_the_wrapped_error() {
    // The library fact the walk works around (spec 3.5, I-11).
    let wrapped = io::Error::new(ErrorKind::InvalidData, rustls::Error::DecryptError);
    assert!(wrapped.source().is_none());
    assert!(wrapped.get_ref().unwrap().is::<rustls::Error>());
    assert!(scan(&wrapped).rustls);
}

#[test]
fn finds_errors_inside_nested_io_errors() {
    let nested = io::Error::other(io::Error::new(ErrorKind::InvalidData, tls_error()));
    assert!(scan(&nested).rustls);
    let behind_links = at_node(
        3,
        Box::new(io::Error::new(ErrorKind::InvalidData, tls_error())),
    );
    assert!(scan_boxed(&*behind_links).rustls);
}

#[test]
fn walks_at_most_16_nodes() {
    assert!(scan_boxed(&*at_node(16, tls_error())).rustls);
    assert!(!scan_boxed(&*at_node(17, tls_error())).rustls);
    assert!(!scan_boxed(&*at_node(40, tls_error())).rustls);

    // The error inside an `io::Error` counts as a node of its own.
    let wrapped = || Box::new(io::Error::new(ErrorKind::InvalidData, tls_error()));
    assert!(scan_boxed(&*at_node(15, wrapped())).rustls);
    assert!(!scan_boxed(&*at_node(16, wrapped())).rustls);
}

#[test]
fn a_cyclic_chain_ends() {
    assert_eq!(scan(&Cycle), Findings::default());
}

#[test]
fn io_kinds_are_identified() {
    let cases = [
        (ErrorKind::ConnectionRefused, true, false),
        (ErrorKind::ConnectionReset, true, true),
        (ErrorKind::ConnectionAborted, true, true),
        (ErrorKind::HostUnreachable, true, false),
        (ErrorKind::NetworkUnreachable, true, false),
        (ErrorKind::BrokenPipe, false, true),
        (ErrorKind::UnexpectedEof, false, true),
        (ErrorKind::TimedOut, false, false),
        (ErrorKind::InvalidData, false, false),
        (ErrorKind::Other, false, false),
    ];
    for (kind, connect_failure, connection_lost) in cases {
        let findings = scan_boxed(&*at_node(3, Box::new(io::Error::from(kind))));
        assert_eq!(
            (findings.connect_failure, findings.connection_lost),
            (connect_failure, connection_lost),
            "{kind:?}"
        );
        assert!(!findings.rustls && !findings.incomplete_message);
    }
}
