use std::{
    collections::HashMap,
    io::{self, BufReader, BufWriter, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use socket2::{Domain, SockAddr, Socket, Type};

pub struct Proxy {
    address: SocketAddr,
    state: Arc<Mutex<Forwarding>>,
    responses: Arc<Responses>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Forwarding {
    backend: Option<SockAddr>,
    connections: Vec<Weak<Connection>>,
    finished: bool,
}

struct Connection {
    client: TcpStream,
    backend: Socket,
    /// Set by [`StatementFault::StallResponses`]: the responses of this connection are held.
    stalled: AtomicBool,
}

impl Connection {
    fn close(&self) {
        let _ = self.client.shutdown(Shutdown::Both);
        let _ = self.backend.shutdown(Shutdown::Both);
    }
}

#[derive(Default)]
struct Responses {
    pause: Mutex<Pause>,
    resume: Condvar,
    /// How many times a response from PostgreSQL was held.
    holds: AtomicUsize,
    commit_fault: Mutex<Option<CommitFault>>,
    statement_faults: Mutex<Vec<(&'static str, StatementFault)>>,
    /// The SQL of every statement a client ran through the proxy, in order.
    statements: Mutex<Vec<String>>,
    /// Armed by [`Proxy::stall_next_return_ping`].
    return_ping_fault: AtomicBool,
    /// How many pings clients sent through the proxy.
    pings: AtomicUsize,
}

#[derive(Default)]
struct Pause {
    /// Every connection's responses are held.
    all: bool,
    /// Counts `resume_responses` calls, which also release the stalled connections.
    released: u64,
}

/// What the proxy does, once, with the next successful `COMMIT` response (`CommandComplete`
/// with the tag `COMMIT`) of any connection. PostgreSQL has already committed the transaction
/// when it sends that message.
#[derive(Clone, Copy, Debug)]
pub enum CommitFault {
    /// Replaces the response with an `ErrorResponse` of severity `ERROR`. The `ReadyForQuery`
    /// that follows still reaches the client, so the session stays usable.
    Error,
    /// Sends the `ErrorResponse`, then closes the connection.
    ErrorThenClose,
    /// Drops the response and closes the connection: the client never learns that PostgreSQL
    /// committed.
    Close,
    /// Holds the response, and every later one, until `resume_responses` or `disable`.
    Stall,
}

/// What the proxy does, once, when a client of any connection runs a statement whose SQL starts
/// with the armed prefix: a simple query, or the `Bind` of a prepared statement.
#[derive(Clone, Copy, Debug)]
pub enum StatementFault {
    /// Closes the connection instead of forwarding the statement. PostgreSQL never receives it
    /// and ends the session when it reads the end of the stream.
    Close,
    /// Forwards the statement, then holds every response of this connection, the statement's
    /// own included, until `resume_responses` or `disable`. Other connections are unaffected.
    StallResponses,
    /// Forwards `ROLLBACK` instead of the simple query `COMMIT`. PostgreSQL aborts the
    /// transaction and answers with the tag `ROLLBACK`, as it answers `COMMIT` for a transaction
    /// that failed.
    Rollback,
    /// Forwards the statement, then closes the connection. PostgreSQL receives the statement
    /// and runs it; the client never gets the answer.
    CloseAfter,
}

/// `CommandComplete` for `COMMIT`: type, length (counting itself), tag.
const COMMIT_COMPLETE: &[u8] = b"C\0\0\0\x0bCOMMIT\0";

/// A simple `Query` for `ROLLBACK`: type, length (counting itself), query.
const ROLLBACK_QUERY: &[u8] = b"Q\0\0\0\x0dROLLBACK\0";

impl Proxy {
    pub fn new() -> Self {
        let listener = listen_exclusively();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let state = Arc::new(Mutex::new(Forwarding::default()));
        let responses = Arc::new(Responses::default());
        let worker = thread::spawn({
            let state = state.clone();
            let responses = responses.clone();
            move || {
                loop {
                    {
                        let mut state = state.lock().unwrap();
                        if state.finished {
                            return;
                        }
                        match listener.accept() {
                            Ok((client, _)) => state.forward(client, &responses),
                            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                            Err(error) => panic!("test proxy accept failed: {error}"),
                        }
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
        });
        Self {
            address,
            state,
            responses,
            worker: Some(worker),
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn enable(&self, backend: SockAddr) {
        assert!(backend.is_unix());
        let previous = self.state.lock().unwrap().backend.replace(backend);
        assert!(previous.is_none(), "test proxy already enabled");
    }

    pub fn disable(&self) {
        let mut state = self.state.lock().unwrap();
        state.backend = None;
        for connection in state.connections.drain(..).filter_map(|c| c.upgrade()) {
            connection.close();
        }
        self.resume_responses();
    }

    pub fn pause_responses(&self) {
        self.responses.pause.lock().unwrap().all = true;
    }

    /// Releases the paused responses and every stalled connection.
    pub fn resume_responses(&self) {
        let mut pause = self.responses.pause.lock().unwrap();
        pause.all = false;
        pause.released += 1;
        self.responses.resume.notify_all();
    }

    /// Whether a response from PostgreSQL has been held.
    pub fn response_blocked(&self) -> bool {
        self.holds() > 0
    }

    /// How many times a response from PostgreSQL has been held. PostgreSQL had answered, so the
    /// statement it answered had reached it.
    pub fn holds(&self) -> usize {
        self.responses.holds.load(Ordering::SeqCst)
    }

    pub fn inject_commit_fault(&self, fault: CommitFault) {
        let previous = self.responses.commit_fault.lock().unwrap().replace(fault);
        assert!(previous.is_none(), "a commit fault is already armed");
    }

    /// Whether the armed fault has not met a `COMMIT` response yet.
    pub fn commit_fault_pending(&self) -> bool {
        self.responses.commit_fault.lock().unwrap().is_some()
    }

    pub fn inject_statement_fault(&self, prefix: &'static str, fault: StatementFault) {
        if matches!(fault, StatementFault::Rollback) {
            assert_eq!(
                prefix, "COMMIT",
                "only COMMIT can be replaced with ROLLBACK"
            );
        }
        self.responses
            .statement_faults
            .lock()
            .unwrap()
            .push((prefix, fault));
    }

    /// Whether an armed statement fault has not met its statement yet.
    pub fn statement_fault_pending(&self) -> bool {
        !self.responses.statement_faults.lock().unwrap().is_empty()
    }

    /// Holds every response of the connection that sends the next return ping, until
    /// `resume_responses` or `disable`. SQLx pings a pooled connection, with a `Sync` that
    /// follows no other extended-protocol message, when the connection goes back to the pool and
    /// again when the pool hands it out from its idle connections. The return ping is the first
    /// ping after a statement; the ping of a handout follows the return ping.
    pub fn stall_next_return_ping(&self) {
        let armed = self
            .responses
            .return_ping_fault
            .swap(true, Ordering::SeqCst);
        assert!(!armed, "a return ping fault is already armed");
    }

    /// Whether the armed return ping fault has not met a return ping yet.
    pub fn return_ping_fault_pending(&self) -> bool {
        self.responses.return_ping_fault.load(Ordering::SeqCst)
    }

    /// How many pings clients sent through the proxy.
    pub fn pings(&self) -> usize {
        self.responses.pings.load(Ordering::SeqCst)
    }

    /// How many statements starting with `prefix` clients ran through the proxy.
    pub fn executed(&self, prefix: &str) -> usize {
        self.responses
            .statements
            .lock()
            .unwrap()
            .iter()
            .filter(|sql| sql.starts_with(prefix))
            .count()
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.disable();
        self.state.lock().unwrap().finished = true;
        self.worker.take().unwrap().join().unwrap();
    }
}

impl Forwarding {
    fn forward(&mut self, client: TcpStream, responses: &Arc<Responses>) {
        let Some(address) = &self.backend else {
            return;
        };
        let backend = Socket::new(Domain::UNIX, Type::STREAM, None).unwrap();
        if backend
            .connect_timeout(address, Duration::from_secs(1))
            .is_err()
        {
            return;
        }
        client.set_nonblocking(false).unwrap();
        let connection = Arc::new(Connection {
            client,
            backend,
            stalled: AtomicBool::new(false),
        });
        self.connections.retain(|c| c.strong_count() > 0);
        self.connections.push(Arc::downgrade(&connection));
        let responses = responses.clone();
        thread::spawn(move || {
            thread::scope(|scope| {
                scope.spawn(|| {
                    let _ = responses.requests(
                        &mut &connection.client,
                        &mut &connection.backend,
                        &connection.stalled,
                    );
                    connection.close();
                });
                let _ = responses.copy(
                    &mut &connection.backend,
                    &mut &connection.client,
                    &connection.stalled,
                );
                connection.close();
            });
        });
    }
}

impl Responses {
    /// Forwards client messages one at a time and applies the armed statement faults. The first
    /// message is the untyped startup packet: a length that counts itself, then the body. Every
    /// test connection uses `sslmode=disable`, so every later message is typed. Returning ends
    /// the connection.
    fn requests(
        &self,
        from: &mut impl Read,
        into: &mut impl Write,
        stalled: &AtomicBool,
    ) -> io::Result<()> {
        let mut from = BufReader::new(from);
        let mut into = BufWriter::new(into);
        let mut length = [0; 4];
        match from.read_exact(&mut length) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            result => result?,
        }
        let mut startup = length.to_vec();
        startup.resize(checked_length(length)?, 0);
        from.read_exact(&mut startup[length.len()..])?;
        into.write_all(&startup)?;
        into.flush()?;

        // Statement names to SQL, from `Parse`, so that a `Bind` can be matched.
        let mut prepared = HashMap::new();
        // The type of the previous message, and whether it was a ping.
        let mut previous = None;
        let mut previous_ping = false;
        loop {
            let Some(message) = read_message(&mut from)? else {
                return Ok(());
            };
            // In the extended protocol a `Sync` ends a batch of `Parse`, `Bind`, `Describe`,
            // `Execute`, `Close` or `Flush` messages. A `Sync` after anything else is a ping.
            let ping = message[0] == b'S'
                && !matches!(previous, Some(b'P' | b'B' | b'D' | b'E' | b'C' | b'H'));
            if ping {
                self.pings.fetch_add(1, Ordering::SeqCst);
                if !previous_ping && self.return_ping_fault.swap(false, Ordering::SeqCst) {
                    stalled.store(true, Ordering::SeqCst);
                }
            }
            previous = Some(message[0]);
            previous_ping = ping;
            let body = &message[5..];
            let statement = match message[0] {
                b'Q' => Some(text(c_string(body).0)),
                b'P' => {
                    let (name, rest) = c_string(body);
                    prepared.insert(name.to_vec(), text(c_string(rest).0));
                    None
                }
                b'B' => {
                    let (_portal, rest) = c_string(body);
                    prepared.get(c_string(rest).0).cloned()
                }
                _ => None,
            };
            if let Some(sql) = statement {
                let fault = self.statement_fault(&sql);
                self.statements.lock().unwrap().push(sql);
                match fault {
                    None => {}
                    Some(StatementFault::Close) => return into.flush(),
                    Some(StatementFault::CloseAfter) => {
                        into.write_all(&message)?;
                        return into.flush();
                    }
                    Some(StatementFault::StallResponses) => stalled.store(true, Ordering::SeqCst),
                    Some(StatementFault::Rollback) => {
                        assert_eq!(message[0], b'Q', "COMMIT was not a simple query");
                        into.write_all(ROLLBACK_QUERY)?;
                        into.flush()?;
                        continue;
                    }
                }
            }
            into.write_all(&message)?;
            if from.buffer().is_empty() {
                into.flush()?;
            }
        }
    }

    /// Takes the first armed fault whose prefix starts `sql`.
    fn statement_fault(&self, sql: &str) -> Option<StatementFault> {
        let mut faults = self.statement_faults.lock().unwrap();
        let index = faults
            .iter()
            .position(|(prefix, _)| sql.starts_with(prefix))?;
        Some(faults.remove(index).1)
    }

    /// Forwards backend messages one at a time. Every test connection uses `sslmode=disable`,
    /// so the backend sends only typed messages: a type byte, then a length that counts itself.
    fn copy(
        &self,
        from: &mut impl Read,
        into: &mut impl Write,
        stalled: &AtomicBool,
    ) -> io::Result<()> {
        let mut from = BufReader::new(from);
        let mut into = BufWriter::new(into);
        loop {
            let Some(message) = read_message(&mut from)? else {
                return Ok(());
            };
            self.hold(&mut into, stalled)?;
            if message == COMMIT_COMPLETE {
                match self.commit_fault.lock().unwrap().take() {
                    None => {}
                    Some(CommitFault::Error) => {
                        into.write_all(&injected_error())?;
                        into.flush()?;
                        continue;
                    }
                    Some(CommitFault::ErrorThenClose) => {
                        into.write_all(&injected_error())?;
                        return into.flush();
                    }
                    Some(CommitFault::Close) => return into.flush(),
                    Some(CommitFault::Stall) => {
                        self.pause.lock().unwrap().all = true;
                        self.hold(&mut into, stalled)?;
                    }
                }
            }
            into.write_all(&message)?;
            if from.buffer().is_empty() {
                into.flush()?;
            }
        }
    }

    /// Waits while all responses are paused or this connection is stalled, after sending what
    /// was already forwarded.
    fn hold(&self, into: &mut impl Write, stalled: &AtomicBool) -> io::Result<()> {
        let pause = self.pause.lock().unwrap();
        if !pause.all && !stalled.load(Ordering::SeqCst) {
            return Ok(());
        }
        into.flush()?;
        self.holds.fetch_add(1, Ordering::SeqCst);
        let released = pause.released;
        let pause = self
            .resume
            .wait_while(pause, |pause| {
                pause.all || (stalled.load(Ordering::SeqCst) && pause.released == released)
            })
            .unwrap();
        if pause.released != released {
            stalled.store(false, Ordering::SeqCst);
        }
        Ok(())
    }
}

/// Reads one typed message, or `None` at the end of the stream.
fn read_message(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0; 5];
    match from.read_exact(&mut header) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let mut message = header.to_vec();
    message.resize(
        1 + checked_length([header[1], header[2], header[3], header[4]])?,
        0,
    );
    from.read_exact(&mut message[header.len()..])?;
    Ok(Some(message))
}

/// A message length, which counts its own four bytes.
fn checked_length(length: [u8; 4]) -> io::Result<usize> {
    match u32::from_be_bytes(length) {
        length @ 4.. => Ok(length as usize),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid protocol message length",
        )),
    }
}

/// Splits a NUL-terminated string off the front of `bytes`.
fn c_string(bytes: &[u8]) -> (&[u8], &[u8]) {
    let end = bytes.iter().position(|&b| b == 0).unwrap();
    (&bytes[..end], &bytes[end + 1..])
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// An `ErrorResponse` with severity `ERROR` and SQLSTATE `XX000`.
fn injected_error() -> Vec<u8> {
    let mut fields = Vec::new();
    for (field, value) in [
        (b'S', "ERROR"),
        (b'V', "ERROR"),
        (b'C', "XX000"),
        (b'M', "error injected by the test proxy"),
    ] {
        fields.push(field);
        fields.extend_from_slice(value.as_bytes());
        fields.push(0);
    }
    fields.push(0);
    let mut message = vec![b'E'];
    message.extend_from_slice(&(fields.len() as u32 + 4).to_be_bytes());
    message.extend_from_slice(&fields);
    message
}

fn listen_exclusively() -> TcpListener {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            SO_EXCLUSIVEADDRUSE, SOL_SOCKET, WSAGetLastError, setsockopt,
        };

        let exclusive = 1_i32;
        // SAFETY: The live socket and the four-byte option value remain valid during the call.
        let result = unsafe {
            setsockopt(
                socket.as_raw_socket() as usize,
                SOL_SOCKET,
                SO_EXCLUSIVEADDRUSE,
                (&raw const exclusive).cast(),
                size_of::<i32>() as i32,
            )
        };
        if result != 0 {
            // SAFETY: WSAGetLastError reads the calling thread's error code.
            panic!("could not reserve test proxy port: {}", unsafe {
                WSAGetLastError()
            });
        }
    }
    socket
        .bind(&SockAddr::from(SocketAddr::from(([127, 0, 0, 1], 0))))
        .unwrap();
    socket.listen(128).unwrap();
    socket.into()
}
