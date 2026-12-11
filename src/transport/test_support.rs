//! Test doubles for the transport: a scripted HTTP/1.1 server over TCP or TLS, certificates
//! made at run time, resolvers that fail or never answer, and running one test in a child
//! process. Nothing here touches a network beyond 127.0.0.1.

use std::{
    collections::VecDeque,
    env,
    error::Error,
    io,
    net::SocketAddr,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use rcgen::{
    BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    date_time_ymd,
};
use reqwest::dns::{Name, Resolve, Resolving};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Notify,
    task::{JoinHandle, JoinSet},
    time::Instant,
};
use tokio_rustls::TlsAcceptor;
use url::Url;

/// Marker values that must never appear in an error, a `Debug` output or a log record.
pub(super) const TOKEN_MARKER: &str = "ie-test-token-marker-5d1c";
pub(super) const CURSOR_MARKER: &str = "ie-test-cursor-marker-8b2e";
pub(super) const BODY_MARKER: &str = "ie-test-body-marker-3f7a";

/// What the server does after it has read one request.
#[derive(Clone)]
pub(super) enum Reply {
    /// Writes the bytes, then closes.
    Send(Vec<u8>),
    /// Waits, writes the bytes, then closes.
    Delay(Duration, Vec<u8>),
    /// Writes the bytes and keeps the connection open without writing more.
    SendThenHang(Vec<u8>),
    /// Never answers and keeps the connection open.
    Hang,
    /// Never answers, reads until the client closes, and records when it did.
    AwaitClose,
    /// Waits for the signal, writes the bytes, then closes.
    Gate(Arc<Notify>, Vec<u8>),
    /// Writes the first bytes, waits for the signal, writes the second, and keeps the
    /// connection open without writing more.
    Split(Vec<u8>, Arc<Notify>, Vec<u8>),
    /// Closes without answering.
    Close,
    /// Resets the connection (`SO_LINGER` 0). On TLS it only closes.
    Reset,
}

#[derive(Clone, Debug)]
pub(super) struct Recorded {
    pub(super) request_line: String,
    headers: Vec<(String, String)>,
}

impl Recorded {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Default)]
struct Shared {
    script: Mutex<VecDeque<Reply>>,
    requests: Mutex<Vec<Recorded>>,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
    received: Notify,
    /// For each `AwaitClose`, how long after the request the client closed.
    closed_after: Mutex<Vec<Duration>>,
}

/// Serves one scripted reply per request, each on its own connection (`connection: close`).
/// A request beyond the script gets a 500.
pub(super) struct MockServer {
    addr: SocketAddr,
    shared: Arc<Shared>,
    task: JoinHandle<()>,
}

impl MockServer {
    pub(super) async fn start(script: impl IntoIterator<Item = Reply>) -> Self {
        Self::spawn(script, None).await
    }

    pub(super) async fn start_tls(
        acceptor: TlsAcceptor,
        script: impl IntoIterator<Item = Reply>,
    ) -> Self {
        Self::spawn(script, Some(acceptor)).await
    }

    async fn spawn(script: impl IntoIterator<Item = Reply>, tls: Option<TlsAcceptor>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shared = Arc::new(Shared::default());
        shared.script.lock().unwrap().extend(script);
        let task = tokio::spawn(serve(listener, Arc::clone(&shared), tls));
        Self { addr, shared, task }
    }

    pub(super) fn url(&self, path_and_query: &str) -> Url {
        format!("http://{}{path_and_query}", self.addr)
            .parse()
            .unwrap()
    }

    pub(super) fn https_url(&self, path_and_query: &str) -> Url {
        format!("https://{}{path_and_query}", self.addr)
            .parse()
            .unwrap()
    }

    pub(super) fn requests(&self) -> usize {
        self.shared.requests.lock().unwrap().len()
    }

    pub(super) fn request(&self, index: usize) -> Recorded {
        self.shared.requests.lock().unwrap()[index].clone()
    }

    pub(super) fn closed_after(&self) -> Vec<Duration> {
        self.shared.closed_after.lock().unwrap().clone()
    }

    pub(super) fn max_in_flight(&self) -> usize {
        self.shared.max_in_flight.load(Ordering::SeqCst)
    }

    /// Returns once the server has read `count` requests in all; fails the test if that
    /// takes longer than `STEP_LIMIT`.
    pub(super) async fn wait_for_requests(&self, count: usize) {
        bounded("the server's requests", async {
            loop {
                let received = self.shared.received.notified();
                if self.requests() >= count {
                    return;
                }
                received.await;
            }
        })
        .await;
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        // Dropping the accept task drops its `JoinSet`, which aborts every connection task.
        self.task.abort();
    }
}

async fn serve(listener: TcpListener, shared: Arc<Shared>, tls: Option<TlsAcceptor>) {
    let mut connections = JoinSet::new();
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let shared = Arc::clone(&shared);
        let tls = tls.clone();
        connections.spawn(async move {
            match tls {
                None => handle(stream, &shared, reset).await,
                Some(acceptor) => {
                    if let Ok(stream) = acceptor.accept(stream).await {
                        handle(stream, &shared, drop).await;
                    }
                }
            }
        });
        while connections.try_join_next().is_some() {}
    }
}

fn reset(stream: TcpStream) {
    socket2::SockRef::from(&stream)
        .set_linger(Some(Duration::ZERO))
        .unwrap();
    drop(stream);
}

async fn handle<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    shared: &Shared,
    reset: impl FnOnce(S),
) {
    let Some(recorded) = read_request(&mut stream).await else {
        return;
    };
    let reply = shared
        .script
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or_else(|| Reply::Send(response(500, &[], b"unscripted request")));
    let in_flight = shared.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
    shared.max_in_flight.fetch_max(in_flight, Ordering::SeqCst);
    shared.requests.lock().unwrap().push(recorded);
    shared.received.notify_waiters();
    match reply {
        Reply::Send(bytes) => write_and_close(&mut stream, &bytes).await,
        Reply::Delay(delay, bytes) => {
            tokio::time::sleep(delay).await;
            write_and_close(&mut stream, &bytes).await;
        }
        Reply::SendThenHang(bytes) => {
            let _ = stream.write_all(&bytes).await;
            let _ = stream.flush().await;
            std::future::pending::<()>().await;
        }
        Reply::Hang => std::future::pending::<()>().await,
        Reply::AwaitClose => {
            let read_at = Instant::now();
            let mut rest = [0; 1024];
            while matches!(stream.read(&mut rest).await, Ok(read) if read > 0) {}
            shared.closed_after.lock().unwrap().push(read_at.elapsed());
        }
        Reply::Gate(signal, bytes) => {
            signal.notified().await;
            write_and_close(&mut stream, &bytes).await;
        }
        Reply::Split(first, signal, second) => {
            let _ = stream.write_all(&first).await;
            let _ = stream.flush().await;
            signal.notified().await;
            let _ = stream.write_all(&second).await;
            let _ = stream.flush().await;
            std::future::pending::<()>().await;
        }
        Reply::Close => drop(stream),
        Reply::Reset => reset(stream),
    }
    shared.in_flight.fetch_sub(1, Ordering::SeqCst);
}

async fn write_and_close<S: AsyncWrite + Unpin>(stream: &mut S, bytes: &[u8]) {
    let _ = stream.write_all(bytes).await;
    let _ = stream.shutdown().await;
}

async fn read_request<S: AsyncRead + Unpin>(stream: &mut S) -> Option<Recorded> {
    let mut buffer = Vec::new();
    let mut chunk = [0; 4096];
    while !buffer.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 || buffer.len() > 64 * 1024 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let text = String::from_utf8(buffer).ok()?;
    let mut lines = text.split("\r\n");
    let request_line = lines.next()?.to_owned();
    let headers = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect();
    Some(Recorded {
        request_line,
        headers,
    })
}

/// A complete response with `content-length` and `connection: close`.
pub(super) fn response(status: u16, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    let mut bytes = head(status, headers, Some(body.len()));
    bytes.extend_from_slice(body);
    bytes
}

/// The status line and headers only, with `content-length` when given.
pub(super) fn head(status: u16, headers: &[(&str, &str)], length: Option<usize>) -> Vec<u8> {
    let mut text = format!("HTTP/1.1 {status} Test\r\nconnection: close\r\n");
    if let Some(length) = length {
        text.push_str(&format!("content-length: {length}\r\n"));
    }
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("\r\n");
    text.into_bytes()
}

/// A response in chunked transfer coding, one HTTP chunk per slice.
pub(super) fn chunked(status: u16, chunks: &[&[u8]]) -> Vec<u8> {
    let mut bytes = head(status, &[("transfer-encoding", "chunked")], None);
    for chunk in chunks {
        bytes.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
        bytes.extend_from_slice(chunk);
        bytes.extend_from_slice(b"\r\n");
    }
    bytes.extend_from_slice(b"0\r\n\r\n");
    bytes
}

/// A server certificate and its key, made at run time and kept in memory only.
pub(super) struct Leaf {
    cert: CertificateDer<'static>,
    key: Vec<u8>,
}

impl Leaf {
    pub(super) fn acceptor(&self) -> TlsAcceptor {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()));
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![self.cert.clone()], key)
            .unwrap();
        TlsAcceptor::from(Arc::new(config))
    }
}

/// A test CA and the server certificates of the TLS tests (spec 10.4).
pub(super) struct Pki {
    pub(super) ca: CertificateDer<'static>,
    /// For 127.0.0.1 and localhost, issued by the CA.
    pub(super) valid: Leaf,
    /// For `example.invalid`, issued by the CA.
    pub(super) wrong_name: Leaf,
    /// For 127.0.0.1, issued by the CA, valid only in 2020.
    pub(super) expired: Leaf,
    /// For 127.0.0.1, self-signed, unrelated to the CA.
    pub(super) self_signed: Leaf,
}

impl Pki {
    pub(super) fn generate() -> Self {
        let ca_key = KeyPair::generate().unwrap();
        let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca_params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        ca_params
            .distinguished_name
            .push(DnType::CommonName, "IE transport test CA");
        let ca = ca_params.self_signed(&ca_key).unwrap().der().clone();
        let issuer = Issuer::new(ca_params, ca_key);
        let local = || vec!["127.0.0.1".to_owned(), "localhost".to_owned()];

        let issued = |names: Vec<String>, expired: bool| {
            let key = KeyPair::generate().unwrap();
            let mut params = CertificateParams::new(names).unwrap();
            if expired {
                params.not_before = date_time_ymd(2020, 1, 1);
                params.not_after = date_time_ymd(2021, 1, 1);
            }
            let cert = params.signed_by(&key, &issuer).unwrap().der().clone();
            Leaf {
                cert,
                key: key.serialize_der(),
            }
        };
        let self_signed = {
            let key = KeyPair::generate().unwrap();
            let cert = CertificateParams::new(local())
                .unwrap()
                .self_signed(&key)
                .unwrap()
                .der()
                .clone();
            Leaf {
                cert,
                key: key.serialize_der(),
            }
        };
        Self {
            ca,
            valid: issued(local(), false),
            wrong_name: issued(vec!["example.invalid".to_owned()], false),
            expired: issued(local(), true),
            self_signed,
        }
    }

    pub(super) fn ca_certificate(&self) -> reqwest::Certificate {
        reqwest::Certificate::from_der(&self.ca).unwrap()
    }
}

/// Fails every lookup with an `io::Error` of the given kind.
pub(super) struct FailingResolver(pub(super) io::ErrorKind);

impl Resolve for FailingResolver {
    fn resolve(&self, _: Name) -> Resolving {
        let kind = self.0;
        Box::pin(
            async move { Err(Box::new(io::Error::from(kind)) as Box<dyn Error + Send + Sync>) },
        )
    }
}

/// Never answers a lookup.
pub(super) struct HangingResolver;

impl Resolve for HangingResolver {
    fn resolve(&self, _: Name) -> Resolving {
        Box::pin(std::future::pending())
    }
}

fn loopback() -> reqwest::dns::Addrs {
    // Port 0: the connector takes the port from the URL.
    Box::new(std::iter::once(SocketAddr::from(([127, 0, 0, 1], 0))))
}

/// Never resolves `hang.invalid`, and reports each lookup of it on `lookups`: the lookup
/// is the first thing a sent request does, so a report proves that the request was sent,
/// its future polled, and not only granted (M1). Every other name is 127.0.0.1.
pub(super) struct SignallingResolver {
    pub(super) lookups: tokio::sync::mpsc::UnboundedSender<()>,
}

/// The name `SignallingResolver` never resolves.
pub(super) const HANGING_NAME: &str = "hang.invalid";

impl Resolve for SignallingResolver {
    fn resolve(&self, name: Name) -> Resolving {
        if name.as_str() == HANGING_NAME {
            let _ = self.lookups.send(());
            return Box::pin(std::future::pending());
        }
        Box::pin(async { Ok(loopback()) })
    }
}

/// How long one awaited test step may take before the test fails instead of hanging.
pub(super) const STEP_LIMIT: Duration = Duration::from_secs(20);

/// Awaits `future`, failing the test if it takes longer than `STEP_LIMIT` (M2).
pub(super) async fn bounded<F: std::future::Future>(what: &str, future: F) -> F::Output {
    match tokio::time::timeout(STEP_LIMIT, future).await {
        Ok(output) => output,
        Err(_) => panic!("{what} did not finish within {STEP_LIMIT:?}"),
    }
}

/// Waits until `condition` holds, checking every millisecond, within `STEP_LIMIT`.
pub(super) async fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    bounded(what, async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
}

/// The latest `Instant` reachable from now in whole seconds: adding one more second to it
/// overflows.
pub(super) fn latest_instant() -> Instant {
    let now = Instant::now();
    let (mut low, mut high) = (0_u64, u64::MAX);
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if now.checked_add(Duration::from_secs(middle)).is_some() {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    now + Duration::from_secs(low)
}

const CHILD: &str = "IE_TRANSPORT_TEST_CHILD";
/// How long a child run may take before it is stopped and the test fails.
const CHILD_LIMIT: Duration = Duration::from_secs(180);

/// Whether this process is the child run of the test named `test` (its path from the
/// crate root).
pub(super) fn is_child(test: &str) -> bool {
    env::var_os(CHILD).is_some_and(|name| name == test)
}

/// Runs only the test named `test` in a child process, with `set` added to and `remove`
/// taken out of the environment, and fails unless it passes. Blocks the calling thread.
/// A child that runs past `CHILD_LIMIT` is killed through the handle this function owns.
///
/// For tests that need environment variables (setting them in this process would race
/// other tests) or a `tracing` subscriber of their own (`tracing` caches per process
/// whether each log site is enabled).
pub(super) fn run_child(test: &str, set: &[(&str, &str)], remove: &[&str]) {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CHILD, test)
        .envs(set.iter().copied());
    for name in remove {
        command.env_remove(name);
    }
    let mut child = command.spawn().unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > CHILD_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the child run of {test} did not finish within {CHILD_LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "the child run of {test} failed");
}

/// Runs `test` in a child process unless this process is that child: `true` in the
/// parent, after the child passed, and the caller returns; `false` in the child, which
/// runs the body.
pub(super) fn run_in_child(test: &str, set: &[(&str, &str)]) -> bool {
    if is_child(test) {
        return false;
    }
    run_child(test, set, &[]);
    true
}
