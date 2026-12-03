use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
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
}

impl Connection {
    fn close(&self) {
        let _ = self.client.shutdown(Shutdown::Both);
        let _ = self.backend.shutdown(Shutdown::Both);
    }
}

#[derive(Default)]
struct Responses {
    paused: Mutex<bool>,
    resume: Condvar,
    blocked: AtomicBool,
}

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
        *self.responses.paused.lock().unwrap() = true;
    }

    pub fn resume_responses(&self) {
        *self.responses.paused.lock().unwrap() = false;
        self.responses.resume.notify_all();
    }

    pub fn response_blocked(&self) -> bool {
        self.responses.blocked.load(Ordering::Relaxed)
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
        let connection = Arc::new(Connection { client, backend });
        self.connections.retain(|c| c.strong_count() > 0);
        self.connections.push(Arc::downgrade(&connection));
        let responses = responses.clone();
        thread::spawn(move || {
            thread::scope(|scope| {
                scope.spawn(|| {
                    let _ = io::copy(&mut &connection.client, &mut &connection.backend);
                    connection.close();
                });
                let _ = responses.copy(&mut &connection.backend, &mut &connection.client);
                connection.close();
            });
        });
    }
}

impl Responses {
    fn copy(&self, from: &mut impl Read, into: &mut impl Write) -> io::Result<()> {
        let mut buffer = [0; 8192];
        loop {
            let size = from.read(&mut buffer)?;
            if size == 0 {
                return Ok(());
            }
            let paused = self.paused.lock().unwrap();
            if *paused {
                self.blocked.store(true, Ordering::Relaxed);
                drop(self.resume.wait_while(paused, |paused| *paused).unwrap());
            }
            into.write_all(&buffer[..size])?;
        }
    }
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
