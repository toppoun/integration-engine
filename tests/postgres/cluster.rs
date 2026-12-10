use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use integration_engine::storage::DatabaseConfig;
use socket2::SockAddr;
use tempfile::TempDir;

use crate::proxy::Proxy;

#[cfg(windows)]
#[path = "job.rs"]
mod job;

pub const PASSWORD: &str = "phase1-test-password";
const POSTGRES_TIMEOUT: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_millis(20);

pub struct Cluster {
    dir: TempDir,
    socket_dir: TempDir,
    backend_port: u16,
    pub proxy: Proxy,
    postmaster: Option<Postmaster>,
    /// The System V shared memory segment that the owned postmaster recorded in its PID file
    /// when it became ready. Checked to be gone once the postmaster is reaped.
    #[cfg(unix)]
    shared_memory: Option<SharedMemory>,
    #[cfg(windows)]
    job: job::PostgresJob,
    /// A failure the reclamation tests inject once into the fixture's own steps.
    fault: Option<Fault>,
    /// The segment of a postmaster whose start failed at `Fault::BeforeRecord`, so that a test
    /// can check it after the fixture stopped that postmaster.
    #[cfg(unix)]
    retained_segment: Option<SharedMemory>,
    /// A duplicate handle of a child launched while a fault was armed, so that a test can see
    /// how the child ended after the fixture dropped it.
    #[cfg(windows)]
    retained_child: Option<std::os::windows::io::OwnedHandle>,
}

/// Where an injected failure occurs. Its error says "injected test fault", so it cannot be
/// taken for an OS failure, which carries an OS error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Creating the job for the next launch fails, so no child may be spawned.
    #[cfg(windows)]
    CreateJob,
    /// The child is spawned suspended, but not assigned to its job.
    #[cfg(windows)]
    BeforeAssign,
    /// The child is assigned to its job, but its main thread is not resumed.
    #[cfg(windows)]
    BeforeResume,
    /// The cleanup succeeds, but reports that it could not be confirmed.
    #[cfg(windows)]
    UnconfirmedCleanup,
    /// The postmaster is ready and its records are checked, but the start fails before its
    /// shared memory segment is recorded. The fixture keeps the segment in `retained_segment`.
    #[cfg(unix)]
    BeforeRecord,
    /// The fast shutdown after a failed start succeeds, but reports a failure.
    #[cfg(unix)]
    FailedStartStop,
}

struct Postmaster(Child);

impl Cluster {
    pub fn start_new() -> Self {
        Self::start_at_port(5432)
    }

    pub fn start_at_port(backend_port: u16) -> Self {
        let mut cluster = Self::initialize(backend_port);
        cluster.start();
        cluster
    }

    fn initialize(backend_port: u16) -> Self {
        let socket_base =
            env::var_os("IE_TEST_SOCKET_DIR").map_or_else(env::temp_dir, PathBuf::from);
        Self::initialize_in(backend_port, &socket_base, &env::temp_dir())
    }

    /// Creates the socket directory in `socket_base` and the data directory in `data_base`.
    /// PostgreSQL records its data directory with `.` and `..` removed, and the ownership check
    /// compares that record with the path the fixture gave it, so each base is first resolved
    /// to the path the OS takes it for. A base that cannot be resolved fails here, before any
    /// directory is created or PostgreSQL runs.
    fn initialize_in(backend_port: u16, socket_base: &Path, data_base: &Path) -> Self {
        #[cfg(unix)]
        ensure_child_reaping().unwrap();

        let [socket_base, data_base] = [socket_base, data_base].map(|base| {
            resolved(base).unwrap_or_else(|error| {
                panic!("could not resolve the test base directory {base:?}: {error}")
            })
        });
        socket_config_path(&socket_base).unwrap();
        let socket_dir = tempfile::Builder::new()
            .prefix("ie-")
            .tempdir_in(socket_base)
            .unwrap();
        let socket_directory = socket_config_path(socket_dir.path()).unwrap();
        let socket = socket_dir.path().join(format!(".s.PGSQL.{backend_port}"));
        SockAddr::unix(&socket)
            .expect("socket path is too long or invalid; set IE_TEST_SOCKET_DIR to a short path");

        let dir = tempfile::Builder::new()
            .prefix("ie-test-pg-")
            .tempdir_in(data_base)
            .unwrap();
        let password_file = dir.path().join("password");
        let data = dir.path().join("data");
        fs::write(&password_file, PASSWORD).unwrap();
        let mut initdb = postgres_command("initdb");
        initdb
            .args([
                "--no-sync",
                "--no-locale",
                "--encoding=UTF8",
                "--auth=scram-sha-256",
                "--username=ie_test",
                "-D",
            ])
            .arg(&data)
            .arg("--pwfile")
            .arg(&password_file);
        let mut cluster = Self {
            dir,
            socket_dir,
            backend_port,
            proxy: Proxy::new(),
            postmaster: None,
            #[cfg(unix)]
            shared_memory: None,
            #[cfg(windows)]
            job: job::PostgresJob::new().expect("could not create the private PostgreSQL job"),
            fault: None,
            #[cfg(unix)]
            retained_segment: None,
            #[cfg(windows)]
            retained_child: None,
        };
        cluster.initialize_data(&mut initdb);
        fs::remove_file(password_file).unwrap();

        writeln!(
            OpenOptions::new()
                .append(true)
                .open(data.join("postgresql.conf"))
                .unwrap(),
            "\nlisten_addresses = ''\nport = {backend_port}\n\
             unix_socket_directories = '{socket_directory}'\nunix_socket_permissions = 0700",
        )
        .unwrap();
        cluster
    }

    #[cfg(unix)]
    fn initialize_data(&mut self, initdb: &mut Command) {
        let output = initdb.output().expect(
            "could not run initdb; put PostgreSQL binaries on PATH or set IE_TEST_POSTGRES_BIN",
        );
        assert!(
            output.status.success(),
            "initdb failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[cfg(windows)]
    fn initialize_data(&mut self, initdb: &mut Command) {
        let log = self.dir.path().join("initdb.log");
        initdb
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(&log).unwrap());
        self.launch(initdb).expect(
            "could not run initdb in the private PostgreSQL job; check IE_TEST_POSTGRES_BIN",
        );
        let status = self.postmaster.as_mut().unwrap().wait_for_exit();
        let status = self.finish_process(status).expect("could not reap initdb");
        assert!(
            status.success(),
            "initdb failed: {}",
            fs::read_to_string(log).unwrap_or_default()
        );
    }

    pub fn url(&self, password: &str) -> String {
        format!(
            "postgres://ie_test:{password}@{}/postgres?sslmode=disable",
            self.proxy.address()
        )
    }

    pub fn config(&self, password: &str) -> DatabaseConfig {
        self.url(password)
            .parse()
            .expect("invalid test cluster URL")
    }

    pub fn start(&mut self) {
        self.try_start().unwrap_or_else(|error| {
            let log = fs::read_to_string(self.dir.path().join("postgres.log")).unwrap_or_default();
            panic!("PostgreSQL did not start: {error}\n{log}");
        });
    }

    fn try_start(&mut self) -> io::Result<()> {
        if self.postmaster.is_some() {
            return Err(io::Error::other("test PostgreSQL already started"));
        }
        let log = File::create(self.dir.path().join("postgres.log"))?;
        let mut command = postgres_command("postgres");
        command
            .arg("-D")
            .arg(self.dir.path().join("data"))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        self.launch(&mut command)?;
        match self.wait_until_ready() {
            Ok(()) => Ok(()),
            Err(error) => self.abandon_start(error),
        }
    }

    /// Ends the owned postmaster after its start could not be confirmed. Its shared memory
    /// segment is not recorded yet, so it cannot be checked by its ID: a fast shutdown, as on
    /// a normal stop, makes PostgreSQL remove the segment itself. Only a postmaster that does
    /// not stop that way is ended by force, through `reap`; it may then leave its segment, so
    /// the test directories are kept, with the PID file that names the segment. A postmaster
    /// that already exited by itself, as `error` says, is only reaped. The start error stays
    /// first in the error returned.
    fn abandon_start(&mut self, error: io::Error) -> io::Result<()> {
        let Some(postmaster) = self.postmaster.as_mut() else {
            return Err(error);
        };
        let stopped = match postmaster.0.try_wait() {
            Ok(Some(_)) => return self.finish_process(Err(error)),
            Ok(None) => postmaster.shutdown(),
            Err(error) => Err(error),
        };
        #[cfg(windows)]
        let stopped = stopped.and_then(|()| self.job.wait_empty());
        #[cfg(unix)]
        let stopped = stopped.and_then(|()| self.injected(Fault::FailedStartStop));
        let Err(stop_error) = stopped else {
            return self.finish_process(Err(error));
        };
        let error = with_note(
            error,
            format!(
                "the owned postmaster did not stop normally, so it is ended by force: {stop_error}"
            ),
        );
        Err(match self.reap() {
            Err(unconfirmed) => with_note(error, unconfirmed),
            #[cfg(unix)]
            Ok(()) => with_note(
                error,
                format!(
                    "its shared memory segment was not recorded and may remain; {}",
                    self.keep_directories()
                ),
            ),
            #[cfg(windows)]
            Ok(()) => error,
        })
    }

    fn launch(&mut self, command: &mut Command) -> io::Result<()> {
        #[cfg(unix)]
        let child = command.spawn()?;
        #[cfg(windows)]
        let child = {
            self.replace_job()?;
            job::PostgresJob::spawn_suspended(command)?
        };
        self.postmaster = Some(Postmaster(child));
        #[cfg(windows)]
        if let Err(error) = self.start_in_job() {
            let error = io::Error::other(format!(
                "could not start child in the private PostgreSQL job: {error}"
            ));
            return self.finish_process(Err(error));
        }
        Ok(())
    }

    /// Assigns the suspended child to its job, then resumes it. On failure the caller reclaims
    /// the child through its retained handle and the job.
    #[cfg(windows)]
    fn start_in_job(&mut self) -> io::Result<()> {
        use std::os::windows::io::AsHandle;

        if self.fault.is_some() {
            let child = self.postmaster.as_ref().unwrap().0.as_handle();
            self.retained_child = Some(child.try_clone_to_owned()?);
        }
        self.injected(Fault::BeforeAssign)?;
        self.job.assign(&self.postmaster.as_ref().unwrap().0)?;
        self.injected(Fault::BeforeResume)?;
        job::PostgresJob::resume(&self.postmaster.as_ref().unwrap().0)
    }

    /// Fails once at `at` when a test armed that fault.
    fn injected(&mut self, at: Fault) -> io::Result<()> {
        if self.fault != Some(at) {
            return Ok(());
        }
        self.fault = None;
        Err(io::Error::other(format!("injected test fault: {at:?}")))
    }

    /// Gives the next child a job that was never terminated. `finish_process` ends a job with
    /// `TerminateJobObject` when a process outlives the child, such as the console host of
    /// `initdb`. AssignProcessToJobObject fails while a job is terminating, and this lasts
    /// beyond the exit of its last process: assignments to such a job failed with
    /// `ERROR_ACCESS_DENIED` up to about 100 ms later. The previous job must already be empty.
    #[cfg(windows)]
    fn replace_job(&mut self) -> io::Result<()> {
        if self.job.active_processes()? != 0 {
            return Err(io::Error::other(
                "the previous PostgreSQL job still has active processes",
            ));
        }
        self.injected(Fault::CreateJob)?;
        self.job = job::PostgresJob::new()?;
        Ok(())
    }

    fn wait_until_ready(&mut self) -> io::Result<()> {
        let socket = self
            .socket_dir
            .path()
            .join(format!(".s.PGSQL.{}", self.backend_port));
        let address = SockAddr::unix(&socket)?;
        let data = self.dir.path().join("data");
        let pid_file = data.join("postmaster.pid");
        let socket_lock = socket.with_extension(format!("{}.lock", self.backend_port));
        let postmaster = self.postmaster.as_mut().unwrap();
        let deadline = Instant::now() + POSTGRES_TIMEOUT;
        loop {
            postmaster.require_running()?;
            match fs::read_to_string(&pid_file) {
                Ok(record) if record.lines().nth(7).map(str::trim) == Some("ready") => {
                    let lock = fs::read_to_string(&socket_lock)?;
                    let (pid, owner, started, port) = ownership(&record)?;
                    if pid != postmaster.0.id()
                        || owner != config_path(&data)
                        || started == 0
                        || port != self.backend_port
                        || ownership(&lock)? != (pid, owner, started, port)
                    {
                        return Err(io::Error::other(
                            "test PostgreSQL socket ownership mismatch",
                        ));
                    }
                    postmaster.require_running()?;
                    // The record was written by the owned postmaster (checked above).
                    #[cfg(unix)]
                    {
                        let segment = SharedMemory::recorded(&record)?;
                        if let Err(error) = self.injected(Fault::BeforeRecord) {
                            self.retained_segment = Some(segment);
                            return Err(error);
                        }
                        self.shared_memory = Some(segment);
                    }
                    self.proxy.enable(address);
                    return Ok(());
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "test PostgreSQL did not become ready",
                ));
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    pub fn stop(&mut self) {
        self.try_stop().expect("could not stop test PostgreSQL");
    }

    fn try_stop(&mut self) -> io::Result<()> {
        self.proxy.disable();
        let result = self
            .postmaster
            .as_mut()
            .ok_or_else(|| io::Error::other("no owned test PostgreSQL process"))?
            .shutdown();
        #[cfg(windows)]
        let result = result.and_then(|()| self.job.wait_empty());
        self.finish_process(result)
    }

    /// Reaps the owned process and checks that its recorded segment is gone. An error of
    /// `result` stays first in the error returned.
    fn finish_process<T>(&mut self, result: io::Result<T>) -> io::Result<T> {
        let finished = self.reap();
        #[cfg(unix)]
        let finished = finished.and_then(|()| self.shared_memory_removed());
        match (result, finished) {
            (result, Ok(())) => result,
            (Ok(_), Err(cleanup)) => Err(cleanup),
            (Err(error), Err(cleanup)) => Err(with_note(error, cleanup)),
        }
    }

    /// Reaps the owned process, ending it by force if it still runs, and on Windows ends its
    /// job. Only then are the test directories removed with the fixture; when this cannot be
    /// confirmed they are kept, and the error names them.
    fn reap(&mut self) -> io::Result<()> {
        #[cfg(windows)]
        let job_result = self.job.terminate_remaining();
        let mut postmaster = self
            .postmaster
            .take()
            .ok_or_else(|| io::Error::other("no owned test PostgreSQL process"))?;
        let reaped = postmaster.reap_or_kill();
        #[cfg(windows)]
        let reaped = job_result
            .and(reaped)
            .and_then(|()| self.injected(Fault::UnconfirmedCleanup));
        if let Err(error) = reaped {
            return Err(io::Error::other(format!(
                "could not confirm PostgreSQL process cleanup: {error}; {}",
                self.keep_directories()
            )));
        }
        self.dir.disable_cleanup(false);
        self.socket_dir.disable_cleanup(false);
        Ok(())
    }

    /// Keeps the test directories after the fixture, as evidence, and says where they are.
    fn keep_directories(&mut self) -> String {
        self.dir.disable_cleanup(true);
        self.socket_dir.disable_cleanup(true);
        format!(
            "kept {} and {}",
            self.dir.path().display(),
            self.socket_dir.path().display()
        )
    }

    /// Checks that the segment the reaped postmaster recorded is released. PostgreSQL removes
    /// it when its postmaster exits normally, also after a failed start; a postmaster that was
    /// killed leaves it, and a segment that another process still has attached stays until
    /// its last detach. Nothing is removed here. Only an answer that no segment holds the
    /// recorded ID counts as released: a segment still there, a segment removed but still
    /// attached, and a state that cannot be observed are all failures.
    #[cfg(unix)]
    fn shared_memory_removed(&mut self) -> io::Result<()> {
        let Some(segment) = self.shared_memory.take() else {
            return Ok(());
        };
        match segment.state()? {
            Segment::Removed => Ok(()),
            Segment::Present => Err(io::Error::other(format!(
                "owned PostgreSQL left its shared memory segment (key {}, ID {})",
                segment.key, segment.id
            ))),
            Segment::RemovedButAttached => Err(io::Error::other(format!(
                "the shared memory segment of owned PostgreSQL (key {}, ID {}) is removed but \
                 still attached, so it is not released",
                segment.key, segment.id
            ))),
        }
    }
}

/// A System V shared memory segment of an owned postmaster, as PostgreSQL records it in line 7
/// of `postmaster.pid`: the key and the ID, each printed as an unsigned long. PostgreSQL creates
/// this small segment on Unix to detect other postmasters, and deletes it on exit; a postmaster
/// killed with SIGKILL cannot, and the segment stays until it is removed or the OS restarts.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedMemory {
    key: libc::key_t,
    id: libc::c_int,
}

/// What the OS shows for a recorded segment.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A segment holds the recorded ID under the recorded key.
    Present,
    /// A segment holds the recorded ID under the key IPC_PRIVATE. macOS and Linux give a
    /// segment this key when it is removed while a process still has it attached, and release
    /// its memory only at its last detach.
    RemovedButAttached,
    /// No segment holds the recorded ID. A segment keeps its ID until its memory is released,
    /// so the recorded segment is released.
    Removed,
}

#[cfg(unix)]
impl SharedMemory {
    fn recorded(record: &str) -> io::Result<Self> {
        let line = record.lines().nth(6).ok_or_else(|| {
            io::Error::other("test PostgreSQL PID file has no shared memory line")
        })?;
        let mut fields = line.split_whitespace().map(str::parse::<u64>);
        let (Some(Ok(key)), Some(Ok(id)), None) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(io::Error::other(
                "invalid shared memory line in the test PostgreSQL PID file",
            ));
        };
        // PostgreSQL prints the `int` key and ID through `unsigned long`, so a negative value
        // appears as its two's complement in 64 bits.
        let int = |value: u64| i32::try_from(value as i64).map_err(io::Error::other);
        Ok(Self {
            key: int(key)?,
            id: int(id)?,
        })
    }

    /// Reads what the OS shows for the recorded ID. Nothing is created, attached, changed or
    /// removed.
    pub fn state(self) -> io::Result<Segment> {
        let held = self.held_key().map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "could not observe the shared memory segment of owned PostgreSQL \
                     (key {}, ID {}): {error}",
                    self.key, self.id
                ),
            )
        })?;
        self.classify(held)
    }

    /// The meaning of the key of the segment that holds the recorded ID, or of no segment
    /// holding it. A segment that holds the ID under any other key is neither the recorded one
    /// nor proof that it is gone, and fails the check.
    fn classify(self, held: Option<libc::key_t>) -> io::Result<Segment> {
        match held {
            None => Ok(Segment::Removed),
            Some(key) if key == self.key => Ok(Segment::Present),
            Some(libc::IPC_PRIVATE) => Ok(Segment::RemovedButAttached),
            Some(key) => Err(io::Error::other(format!(
                "the shared memory ID {} of owned PostgreSQL is held under key {key}, not its \
                 recorded key {}: whether its segment is released cannot be told",
                self.id, self.key
            ))),
        }
    }

    /// Asks the kernel about the recorded ID with `shmctl(IPC_STAT)`, which only copies the
    /// segment's description out, and returns the segment's key.
    fn stat(self) -> io::Result<libc::key_t> {
        let mut description = std::mem::MaybeUninit::<libc::shmid_ds>::uninit();
        // SAFETY: IPC_STAT writes one `shmid_ds` to the pointer, which points to storage for
        // one. libc's `shmid_ds` matches the C headers: on macOS 26 (arm64) `sizeof`, the
        // offset of `shm_perm._key` and the other offsets were compared with the SDK's
        // `<sys/shm.h>` (76 bytes); on Linux libc checks its layouts against glibc's headers.
        if unsafe { libc::shmctl(self.id, libc::IPC_STAT, description.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: A successful IPC_STAT filled the description.
        let description = unsafe { description.assume_init() };
        Ok(segment_key(description.shm_perm))
    }

    /// On Linux, IPC_STAT answers for every segment that holds an ID, also one removed while
    /// attached, which shows the key IPC_PRIVATE until its last detach.
    #[cfg(target_os = "linux")]
    fn held_key(self) -> io::Result<Option<libc::key_t>> {
        held_by_stat(self.stat())
    }

    /// On macOS, IPC_STAT answers EINVAL for a segment removed while attached, as for an ID
    /// that no segment holds, so it cannot tell that a segment is released. `ipcs -m` lists
    /// every segment the kernel has not released, that one included.
    #[cfg(target_os = "macos")]
    fn held_key(self) -> io::Result<Option<libc::key_t>> {
        listed_key(&ipcs_listing()?, self.id)
    }
}

/// The meaning of an IPC_STAT on Linux. Only an answer that no segment holds the ID counts as
/// none: EINVAL, "not a valid identifier", and EIDRM, "a removed identifier", which Linux gives
/// a segment whose release has begun, after its last detach. Every other error, EACCES
/// included, says nothing about whether the segment exists.
#[cfg(target_os = "linux")]
fn held_by_stat(stat: io::Result<libc::key_t>) -> io::Result<Option<libc::key_t>> {
    match stat {
        Ok(key) => Ok(Some(key)),
        Err(error) if matches!(error.raw_os_error(), Some(libc::EINVAL | libc::EIDRM)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The key in a segment's description. libc names the field after the C library's own.
#[cfg(target_os = "macos")]
fn segment_key(permission: libc::ipc_perm) -> libc::key_t {
    permission._key
}

#[cfg(target_os = "linux")]
fn segment_key(permission: libc::ipc_perm) -> libc::key_t {
    permission.__key
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
compile_error!("the PostgreSQL test fixture checks shared memory on macOS and Linux only");

#[cfg(target_os = "macos")]
const IPCS_TIMEOUT: Duration = Duration::from_secs(10);

/// What `ipcs -m` prints: the shared memory segments that the kernel has not released. The
/// environment is cleared and the locale is `C`, so the output does not depend on the user's
/// settings; listing needs no privilege.
#[cfg(target_os = "macos")]
fn ipcs_listing() -> io::Result<String> {
    let mut command = Command::new("/usr/bin/ipcs");
    command.arg("-m").env_clear().env("LC_ALL", "C");
    listing(&mut command, IPCS_TIMEOUT)
}

/// Runs `command` and returns its standard output. A program that cannot run, that fails,
/// that prints a diagnostic on its standard error even though it exits successfully (R4-N01),
/// that prints anything but UTF-8 or that runs past `limit` is an error.
#[cfg(target_os = "macos")]
fn listing(command: &mut Command, limit: Duration) -> io::Result<String> {
    let output = output_within(command, limit)?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "{command:?} failed ({}): {}",
            output.status,
            diagnostic.trim()
        )));
    }
    if !output.stderr.is_empty() {
        return Err(io::Error::other(format!(
            "{command:?} exited successfully but printed a diagnostic: {diagnostic:?}"
        )));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| io::Error::other(format!("{command:?} printed non-UTF-8 output")))
}

/// Runs `command` to its end within `limit` and returns what it printed. Its standard output
/// and its standard error are read together, as either has data, so that the child never
/// waits on a full pipe that is not being read (R4-N02). The limit covers the reading and the
/// child's exit. A child whose pipes are not both at their end and that has not exited by
/// then, or whose output cannot be read, is killed if it still runs, as an unreaped child of
/// this process, and reaped. No thread reads the pipes, and they are closed on return, so
/// nothing is left waiting on them, also when a process that the child started holds them.
#[cfg(target_os = "macos")]
fn output_within(command: &mut Command, limit: Duration) -> io::Result<std::process::Output> {
    ensure_child_reaping()?;
    let deadline = Instant::now() + limit;
    let what = format!("{command:?}");
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let output = read_to_end_within(&mut child, deadline, &what).and_then(|(stdout, stderr)| {
        let left = deadline.saturating_duration_since(Instant::now());
        let status = wait_within(&mut child, left, &what)?;
        Ok(std::process::Output {
            status,
            stdout,
            stderr,
        })
    });
    let error = match output {
        Ok(output) => return Ok(output),
        Err(error) => error,
    };
    Err(match kill_and_reap(&mut child) {
        Ok(()) => error,
        Err(cleanup) => with_note(error, format!("could not end {what}: {cleanup}")),
    })
}

/// Reads the child's standard output and standard error to their ends by `deadline`. `poll`
/// waits until a pipe has data or is at its end, so one read of that pipe does not block, and
/// a child that fills one pipe is not left waiting while the other is read. A pipe at its end
/// is no longer polled: poll would report it ready at once every time.
#[cfg(target_os = "macos")]
fn read_to_end_within(
    child: &mut Child,
    deadline: Instant,
    what: &str,
) -> io::Result<(Vec<u8>, Vec<u8>)> {
    use std::{io::Read, os::fd::AsRawFd};

    let (Some(mut stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(io::Error::other("the child has no output pipes"));
    };
    let descriptors = [stdout.as_raw_fd(), stderr.as_raw_fd()];
    let readers: [&mut dyn Read; 2] = [&mut stdout, &mut stderr];
    let mut read: [Vec<u8>; 2] = Default::default();
    let mut open = [true; 2];
    let mut chunk = vec![0; 64 * 1024];
    while open.contains(&true) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("{what} did not close its output"),
            ));
        }
        // Rounded up, so that poll does not give up before the deadline.
        let timeout =
            libc::c_int::try_from(left.as_micros().div_ceil(1000)).unwrap_or(libc::c_int::MAX);
        let pipes: Vec<usize> = (0..2).filter(|&pipe| open[pipe]).collect();
        let mut polled: Vec<libc::pollfd> = pipes
            .iter()
            .map(|&pipe| libc::pollfd {
                fd: descriptors[pipe],
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        // SAFETY: poll reads and writes the `polled.len()` entries of `polled` during the
        // call. Their descriptors stay open, held by `stdout` and `stderr`, until this function
        // returns.
        if unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, timeout) } < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        for (entry, pipe) in polled.iter().zip(pipes) {
            if entry.revents == 0 {
                continue;
            }
            match readers[pipe].read(&mut chunk) {
                Ok(0) => open[pipe] = false,
                Ok(count) => read[pipe].extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
    let [stdout, stderr] = read;
    Ok((stdout, stderr))
}

/// Kills `child` if it still runs, and reaps it. The child is unreaped and this process alone
/// waits for it, so its PID still names it and the kill reaches it alone; a child that already
/// exited is only reaped.
#[cfg(target_os = "macos")]
fn kill_and_reap(child: &mut Child) -> io::Result<()> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    if let Err(error) = child.kill()
        && child.try_wait()?.is_none()
    {
        return Err(error);
    }
    child.wait().map(drop)
}

/// The key of the segment that `ipcs -m` lists under `id`, or `None` when it lists none. The
/// whole listing is checked first, whatever it says about `id` (R4-N01): its three header
/// lines, one sound line per segment, every ID once, and the blank line that `ipcs` prints
/// only once it has listed every segment, so that a listing cut short is told from a complete
/// one. Output of any other form fails, and is never taken for an absent segment.
#[cfg(target_os = "macos")]
fn listed_key(listing: &str, id: libc::c_int) -> io::Result<Option<libc::key_t>> {
    let unexpected = |line: &str| io::Error::other(format!("unexpected ipcs output: {line:?}"));
    let Some(listed) = listing.strip_suffix("\n\n") else {
        return Err(io::Error::other(format!(
            "ipcs output does not end with the blank line after its listing, so it may be cut \
             short: {listing:?}"
        )));
    };
    let mut lines = listed.split('\n');
    let header = [
        lines
            .next()
            .filter(|line| line.starts_with("IPC status from ")),
        lines.next().filter(|line| {
            line.split_whitespace()
                .eq(["T", "ID", "KEY", "MODE", "OWNER", "GROUP"])
        }),
        lines.next().filter(|line| *line == "Shared Memory:"),
    ];
    if header.iter().any(Option::is_none) {
        return Err(unexpected(listing));
    }
    let mut keys = std::collections::HashMap::new();
    for line in lines {
        let (listed, key) = segment_line(line).ok_or_else(|| unexpected(line))?;
        if keys.insert(listed, key).is_some() {
            return Err(io::Error::other(format!(
                "ipcs lists the shared memory ID {listed} more than once"
            )));
        }
    }
    Ok(keys.get(&id).copied())
}

/// The ID and the key of a segment as `ipcs -m` prints it on macOS: `m %6d 0x%08x %s %8s %8s`,
/// with the ID, the key's 32 bits, the mode, the owner and the group. The mode is `--`, then
/// for the owner, the group and others `r` or `-`, `w` or `-`, and `-`. `None` for any other
/// line, a blank one included.
#[cfg(target_os = "macos")]
fn segment_line(line: &str) -> Option<(libc::c_int, libc::key_t)> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let ["m", id_field, key_field, mode, _owner, _group] = fields[..] else {
        return None;
    };
    let id = id_field
        .parse::<libc::c_int>()
        .ok()
        .filter(|id| id.to_string() == id_field)?;
    let key = key_field
        .strip_prefix("0x")
        .filter(|key| key.len() == 8 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .and_then(|key| u32::from_str_radix(key, 16).ok())? as libc::key_t;
    let permissions = mode.strip_prefix("--")?.as_bytes();
    let sound_mode = permissions.len() == 9
        && permissions
            .chunks(3)
            .all(|class| matches!(class, [b'r' | b'-', b'w' | b'-', b'-']));
    sound_mode.then_some((id, key))
}

impl Drop for Cluster {
    fn drop(&mut self) {
        if self.postmaster.is_some() {
            self.dir.disable_cleanup(true);
            self.socket_dir.disable_cleanup(true);
            if let Err(error) = self.try_stop() {
                cleanup_error("could not clean up test PostgreSQL", error);
            }
        }
    }
}

impl Postmaster {
    fn require_running(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        ensure_child_reaping()?;

        match self.0.try_wait()? {
            Some(status) => Err(io::Error::other(format!(
                "owned PostgreSQL already exited ({status})"
            ))),
            None => Ok(()),
        }
    }

    fn shutdown(&mut self) -> io::Result<()> {
        self.require_running()?;
        request_fast_shutdown(self)?;
        let status = self.wait_for_exit()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "test PostgreSQL shutdown failed ({status})"
            )));
        }
        Ok(())
    }

    fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
        wait_within(&mut self.0, POSTGRES_TIMEOUT, "owned PostgreSQL")
    }

    fn reap_or_kill(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        ensure_child_reaping()?;

        if self.0.try_wait()?.is_none() {
            // On Unix this child is still unreaped, and this guard is its only waiter.
            // On Windows Child::kill uses the retained process handle.
            if let Err(error) = self.0.kill()
                && self.0.try_wait()?.is_none()
            {
                return Err(error);
            }
            self.wait_for_exit()?;
        }
        Ok(())
    }
}

#[cfg(unix)]
pub(super) fn ensure_child_reaping() -> io::Result<()> {
    use std::{mem::MaybeUninit, ptr};

    // An explicitly ignored SIGCHLD or SA_NOCLDWAIT can release a child's PID on
    // exit. A custom handler could also reap the child outside of the guard.
    let mut action = MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: A null input queries the disposition, and action has storage for the result.
    if unsafe { libc::sigaction(libc::SIGCHLD, ptr::null(), action.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: A successful sigaction initialized the output.
    let action = unsafe { action.assume_init() };
    if action.sa_sigaction != libc::SIG_DFL || action.sa_flags & libc::SA_NOCLDWAIT != 0 {
        return Err(io::Error::other(
            "test process must control reaping of its own children",
        ));
    }
    Ok(())
}

/// Waits up to `limit` for the child, which this process alone waits for, to exit, and reaps it.
fn wait_within(child: &mut Child, limit: Duration, what: &str) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("{what} did not exit"),
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// `error` with `note` after its message, of the same kind.
fn with_note(error: io::Error, note: impl std::fmt::Display) -> io::Error {
    io::Error::new(error.kind(), format!("{error}; {note}"))
}

/// The path the OS takes `path` for, without `.` or `..`. On Unix this is the canonical path,
/// which also resolves symbolic links, as `..` follows them there. On Windows it is the full
/// path: Win32 resolves `..` by the name alone, and the canonical path would carry the `\\?\`
/// prefix, which PostgreSQL does not take.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    #[cfg(unix)]
    return fs::canonicalize(path);
    #[cfg(windows)]
    return std::path::absolute(path);
}

fn cleanup_error(message: &str, error: io::Error) {
    if thread::panicking() {
        eprintln!("{message}: {error}");
    } else {
        panic!("{message}: {error}");
    }
}

#[cfg(unix)]
fn request_fast_shutdown(postmaster: &mut Postmaster) -> io::Result<()> {
    let pid = libc::pid_t::try_from(postmaster.0.id()).map_err(io::Error::other)?;
    // SAFETY: The guard is the sole waiter for the direct child. The preceding try_wait
    // did not reap it, so even an exit before kill cannot release its PID for reuse.
    if unsafe { libc::kill(pid, libc::SIGINT) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn request_fast_shutdown(postmaster: &mut Postmaster) -> io::Result<()> {
    use std::{io::Read, os::windows::io::AsRawHandle, ptr};
    use windows_sys::Win32::{
        Foundation::ERROR_NO_DATA,
        System::Pipes::{GetNamedPipeServerProcessId, PIPE_NOWAIT, SetNamedPipeHandleState},
    };

    // PostgreSQL 18 uses this pipe protocol for pg_ctl's SIGINT (fast shutdown).
    const PG_SIGINT: u8 = 2;
    let pid = postmaster.0.id();
    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\pgsignal_{pid}"))?;
    let mut server_pid = 0;
    // SAFETY: The pipe handle and the output pointer are valid during this call.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut server_pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if server_pid != pid {
        return Err(io::Error::other(
            "test PostgreSQL signal pipe ownership mismatch",
        ));
    }
    postmaster.require_running()?;
    // The server PID was checked on this open pipe instance. A later exit or reuse
    // cannot redirect a write on this handle to another process.
    // SAFETY: The open pipe and mode pointer are valid. The optional pointers are null.
    if unsafe {
        SetNamedPipeHandleState(pipe.as_raw_handle(), &PIPE_NOWAIT, ptr::null(), ptr::null())
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    pipe.write_all(&[PG_SIGINT])?;
    let deadline = Instant::now() + POSTGRES_TIMEOUT;
    let mut reply = [0];
    loop {
        match pipe.read(&mut reply) {
            Ok(1) if reply == [PG_SIGINT] => return Ok(()),
            Ok(1) => {
                return Err(io::Error::other(
                    "test PostgreSQL rejected the shutdown signal",
                ));
            }
            Ok(_) => {}
            Err(error) if error.raw_os_error() == Some(ERROR_NO_DATA as i32) => {}
            Err(error) => return Err(error),
        }
        postmaster.require_running()?;
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "test PostgreSQL did not acknowledge shutdown",
            ));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn config_path(path: &Path) -> String {
    let path = path.to_str().expect("test cluster path must be UTF-8");
    #[cfg(windows)]
    let path = path.replace('\\', "/");
    path.to_string()
}

fn socket_config_path(path: &Path) -> io::Result<String> {
    let path = config_path(path);
    if path.contains([',', '"', '\'', '\\', '\n', '\r']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "IE_TEST_SOCKET_DIR contains a character unsupported in postgresql.conf",
        ));
    }
    Ok(path)
}

fn ownership(lock: &str) -> io::Result<(u32, &str, u64, u16)> {
    let mut lines = lock.lines();
    let (Some(pid), Some(owner), Some(started), Some(port)) =
        (lines.next(), lines.next(), lines.next(), lines.next())
    else {
        return Err(io::Error::other("incomplete test PostgreSQL lock file"));
    };
    Ok((
        pid.parse().map_err(io::Error::other)?,
        owner,
        started.parse().map_err(io::Error::other)?,
        port.parse().map_err(io::Error::other)?,
    ))
}

fn postgres_command(program: &str) -> Command {
    let program = format!("{program}{}", env::consts::EXE_SUFFIX);
    let path = env::var_os("IE_TEST_POSTGRES_BIN").map_or_else(
        || PathBuf::from(&program),
        |dir| PathBuf::from(dir).join(&program),
    );
    let mut command = Command::new(path);
    command.env_clear();
    for key in [
        "PATH",
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "TMPDIR",
        "LD_LIBRARY_PATH",
    ] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    // PostgreSQL 18 on macOS exits at startup with "postmaster became multithreaded" (HINT: set
    // LC_ALL) when the environment has no locale variable. The cleared environment must pin one;
    // `C` keeps the test cluster independent of the user's locale.
    #[cfg(target_os = "macos")]
    command.env("LC_ALL", "C");
    command
}

#[test]
fn stale_pid_file_cannot_stop_another_owned_test_cluster() {
    let mut witness = Cluster::start_new();
    let witness_pid = witness.postmaster.as_ref().unwrap().0.id();
    #[cfg(unix)]
    let witness_segment = witness.shared_memory.unwrap();
    for explicit_stop in [true, false] {
        let mut crashed = Cluster::start_new();
        let (data_root, socket_root) = (
            crashed.dir.path().to_owned(),
            crashed.socket_dir.path().to_owned(),
        );
        #[cfg(windows)]
        let job = {
            assert!(crashed.job.active_processes().unwrap() > 1);
            crashed.job.observer().unwrap()
        };
        let pid_file = crashed.dir.path().join("data/postmaster.pid");
        let record = fs::read_to_string(&pid_file).unwrap();
        #[cfg(unix)]
        let segment = crashed.shared_memory.unwrap();
        #[cfg(unix)]
        assert_eq!(segment.state().unwrap(), Segment::Present);
        // The postmaster ends without the fixture: the test stops its own PostgreSQL cleanly,
        // so that PostgreSQL removes its PID file and its shared memory itself. Killing it would
        // leave its System V shared memory behind on Unix; on Windows the kill is tested in
        // `a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job`.
        crashed.postmaster.as_mut().unwrap().shutdown().unwrap();
        assert!(!pid_file.exists());
        #[cfg(unix)]
        assert_eq!(segment.state().unwrap(), Segment::Removed);
        // Then the PID file a crash leaves is rebuilt in the test's own data directory. Only
        // another PostgreSQL started and owned by this test can be the decoy.
        let (_, rest) = record.split_once('\n').unwrap();
        fs::write(&pid_file, format!("{witness_pid}\n{rest}")).unwrap();
        if explicit_stop {
            let error = crashed.try_stop().unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("owned PostgreSQL already exited")
            );
            drop(crashed);
        } else {
            let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(crashed)))
                .expect_err("Drop must report unexpected PostgreSQL exit");
            let message = error.downcast_ref::<String>().unwrap();
            assert!(message.contains("owned PostgreSQL already exited"));
        }
        #[cfg(windows)]
        assert_eq!(job.active_processes().unwrap(), 0);
        assert!(!data_root.exists());
        assert!(!socket_root.exists());
        witness
            .postmaster
            .as_mut()
            .unwrap()
            .require_running()
            .unwrap();
        #[cfg(unix)]
        assert_eq!(witness_segment.state().unwrap(), Segment::Present);
    }
    witness.stop();
    #[cfg(unix)]
    assert_eq!(witness_segment.state().unwrap(), Segment::Removed);
}

/// The forced ending that the common test above no longer uses, on Windows, where it leaves no
/// System V shared memory: the postmaster is killed as a crash would end it, and leaves its PID
/// file and whatever child processes have not exited yet. A stale PID file naming another
/// owned cluster stops neither that cluster nor its processes, and both the explicit stop and
/// the drop reclaim the killed cluster's remaining processes through its job.
#[cfg(windows)]
#[test]
fn a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job() {
    let mut witness = Cluster::start_new();
    let witness_pid = witness.postmaster.as_ref().unwrap().0.id();
    let witness_job = witness.job.observer().unwrap();
    for explicit_stop in [true, false] {
        let mut crashed = Cluster::start_new();
        let (data_root, socket_root) = (
            crashed.dir.path().to_owned(),
            crashed.socket_dir.path().to_owned(),
        );
        assert!(crashed.job.active_processes().unwrap() > 1);
        let job = crashed.job.observer().unwrap();
        let postmaster = crashed.postmaster.as_mut().unwrap();
        postmaster.0.kill().unwrap();
        assert!(!postmaster.wait_for_exit().unwrap().success());

        let pid_file = crashed.dir.path().join("data/postmaster.pid");
        let record = fs::read_to_string(&pid_file).expect("a kill should leave the PID file");
        let (_, rest) = record.split_once('\n').unwrap();
        // Only another PostgreSQL started and owned by this test can be the decoy.
        fs::write(&pid_file, format!("{witness_pid}\n{rest}")).unwrap();
        if explicit_stop {
            let error = crashed.try_stop().unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("owned PostgreSQL already exited")
            );
            drop(crashed);
        } else {
            let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(crashed)))
                .expect_err("Drop must report unexpected PostgreSQL exit");
            let message = error.downcast_ref::<String>().unwrap();
            assert!(message.contains("owned PostgreSQL already exited"));
        }
        assert_eq!(job.active_processes().unwrap(), 0, "{explicit_stop}");
        assert!(!data_root.exists());
        assert!(!socket_root.exists());
        witness
            .postmaster
            .as_mut()
            .unwrap()
            .require_running()
            .unwrap();
        assert!(witness_job.active_processes().unwrap() > 1);
    }
    witness.stop();
    assert_eq!(witness_job.active_processes().unwrap(), 0);
}

#[test]
fn failed_postgres_start_leaves_no_owned_process() {
    let mut cluster = Cluster::initialize(5432);
    writeln!(
        OpenOptions::new()
            .append(true)
            .open(cluster.dir.path().join("data/postgresql.conf"))
            .unwrap(),
        "\nie_nonexistent_fixture_setting = 'invalid'"
    )
    .unwrap();
    let error = cluster.try_start().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("owned PostgreSQL already exited")
    );
    assert!(cluster.postmaster.is_none());
    #[cfg(windows)]
    assert_eq!(cluster.job.active_processes().unwrap(), 0);
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    drop(cluster);
    assert!(!data_root.exists());
    assert!(!socket_root.exists());
}

#[test]
fn normal_stop_reaps_cluster_before_removing_files() {
    let mut cluster = Cluster::start_new();
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    #[cfg(windows)]
    assert!(cluster.job.active_processes().unwrap() > 1);
    #[cfg(unix)]
    let segment = cluster.shared_memory.unwrap();
    #[cfg(unix)]
    assert_eq!(segment.state().unwrap(), Segment::Present);
    cluster.stop();
    #[cfg(unix)]
    assert_eq!(segment.state().unwrap(), Segment::Removed);
    assert!(cluster.postmaster.is_none());
    #[cfg(windows)]
    assert_eq!(cluster.job.active_processes().unwrap(), 0);
    assert!(!socket_root.join(".s.PGSQL.5432").exists());
    assert!(!socket_root.join(".s.PGSQL.5432.lock").exists());
    drop(cluster);
    assert!(!data_root.exists());
    assert!(!socket_root.exists());
}

#[test]
fn socket_directory_with_quote_is_rejected() {
    for path in ["ie'path", "ie\"path"] {
        let error = socket_config_path(Path::new(path)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
}

/// Only an answer that no segment holds the recorded ID counts as released (R2-N01, R3-N01).
/// The recorded key means that the segment is there, the key IPC_PRIVATE that it is removed
/// but still attached, and any other key fails the check with the key and the ID. On Linux,
/// IPC_STAT's EINVAL and EIDRM mean that no segment holds the ID, and EACCES and every other
/// error fail the check; on macOS the answer comes from `ipcs`, read in the tests below. A
/// permission error cannot be caused on the host without another user's segment, so the
/// meaning of each answer is checked here; the stop tests observe the real states.
#[cfg(unix)]
#[test]
fn only_a_missing_shared_memory_id_counts_as_removed() {
    let segment = SharedMemory {
        key: 5_432_001,
        id: 65_536,
    };
    assert_eq!(segment.classify(None).unwrap(), Segment::Removed);
    assert_eq!(segment.classify(Some(5_432_001)).unwrap(), Segment::Present);
    assert_eq!(
        segment.classify(Some(libc::IPC_PRIVATE)).unwrap(),
        Segment::RemovedButAttached
    );
    for key in [5_432_002, -1] {
        let error = segment.classify(Some(key)).unwrap_err().to_string();
        assert!(
            error.contains("65536") && error.contains("5432001"),
            "{key}: {error}"
        );
    }
    #[cfg(target_os = "linux")]
    {
        let os = io::Error::from_raw_os_error;
        assert_eq!(held_by_stat(Ok(5_432_001)).unwrap(), Some(5_432_001));
        for errno in [libc::EINVAL, libc::EIDRM] {
            assert_eq!(held_by_stat(Err(os(errno))).unwrap(), None, "{errno}");
        }
        for errno in [
            libc::EACCES,
            libc::EPERM,
            libc::EFAULT,
            libc::EOVERFLOW,
            libc::ENOMEM,
        ] {
            let error = held_by_stat(Err(os(errno))).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(errno));
        }
        assert!(held_by_stat(Err(io::Error::other("no OS error code"))).is_err());
    }
}

/// `ipcs -m` output is read strictly (R3-N01). An ID listed under a key gives that key, the
/// key IPC_PRIVATE included, and only a complete listing without the ID means that no segment
/// holds it. Output of any other form fails, so that it is never taken for a released segment.
#[cfg(target_os = "macos")]
#[test]
fn ipcs_output_is_read_strictly() {
    let head = "IPC status from <running system> as of Mon Dec  7 19:51:56 JST 2026\n\
                T     ID     KEY        MODE       OWNER    GROUP\n\
                Shared Memory:\n";
    let line = |id: &str, key: &str| format!("m {id} {key} --rw------- ie_test    staff\n");
    let listing = format!(
        "{head}{}{}\n",
        line("65536", "0x0052e3e1"),
        line("131073", "0x00000000")
    );
    assert_eq!(listed_key(&listing, 65_536).unwrap(), Some(5_432_289));
    assert_eq!(
        listed_key(&listing, 131_073).unwrap(),
        Some(libc::IPC_PRIVATE)
    );
    assert_eq!(listed_key(&listing, 196_610).unwrap(), None);
    assert_eq!(listed_key(&format!("{head}\n"), 65_536).unwrap(), None);
    // Each listing below ends with the blank line of a complete listing (R4-N01), so that it
    // fails for its own fault.
    let negative = format!("{head}{}\n", line("65536", "0xffffffff"));
    assert_eq!(listed_key(&negative, 65_536).unwrap(), Some(-1));
    for unexpected in [
        String::new(),
        "Shared Memory facility not in system.\n".to_owned(),
        format!("{}\n", head.replace("Shared Memory:", "Message Queues:")),
        format!("{}\n", head.replace("GROUP", "GROUP NATTCH")),
        format!("{}\n", head.replace("IPC status from", "IPC-Status von")),
        format!("{head}{}\n", line("65536", "5432289")),
        format!("{head}{}\n", line("65536x", "0x0052e3e1")),
        format!("{head}m 65536 0x0052e3e1 --rw------- ie_test\n\n"),
        format!("{head}q 65536 0x0052e3e1 --rw------- ie_test staff\n\n"),
        format!(
            "{head}{}{}\n",
            line("65536", "0x0052e3e1"),
            line("65536", "0x0052e3e1")
        ),
    ] {
        assert!(listed_key(&unexpected, 65_536).is_err(), "{unexpected:?}");
    }
    // The output of this host's ipcs has the expected form.
    listed_key(&ipcs_listing().unwrap(), 65_536).unwrap();
}

/// A listing program that cannot run, that fails, that prints anything but UTF-8 or that runs
/// past its limit is an error; a program past the limit is killed and reaped within it.
#[cfg(target_os = "macos")]
#[test]
fn a_listing_that_cannot_be_read_is_an_error() {
    let limit = Duration::from_secs(10);
    let shell = |script: &str| {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    };
    assert_eq!(
        listing(&mut shell("echo listed"), limit).unwrap(),
        "listed\n"
    );
    let missing = listing(&mut Command::new("/nonexistent/ipcs"), limit).unwrap_err();
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
    let failed = listing(&mut shell("echo denied >&2; exit 3"), limit)
        .unwrap_err()
        .to_string();
    assert!(
        failed.contains("exit status: 3") && failed.contains("denied"),
        "{failed}"
    );
    assert!(listing(&mut shell(r"printf '\377'"), limit).is_err());
    let started = Instant::now();
    let hung = listing(&mut shell("exec sleep 30"), Duration::from_millis(200)).unwrap_err();
    assert_eq!(hung.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() < limit);
}

/// The head of an `ipcs -m` listing on macOS, as this host's ipcs prints it.
#[cfg(target_os = "macos")]
const IPCS_HEAD: &str = "IPC status from <running system> as of Thu Dec 10 12:46:15 JST 2026\n\
                         T     ID     KEY        MODE       OWNER    GROUP\n\
                         Shared Memory:\n";

/// A line of an `ipcs -m` listing, as ipcs prints it: `m %6d 0x%08x %s %8s %8s`.
#[cfg(target_os = "macos")]
fn ipcs_line(id: libc::c_int, key: u32, mode: &str) -> String {
    format!(
        "m {id:>6} 0x{key:08x} {mode} {:>8} {:>8}\n",
        "ie_test", "staff"
    )
}

/// A complete `ipcs -m` listing of `lines`: the head, the lines and the closing blank line.
#[cfg(target_os = "macos")]
fn ipcs_listed(lines: &[&str]) -> String {
    format!("{IPCS_HEAD}{}\n", lines.concat())
}

/// The whole `ipcs -m` listing is checked before it may say anything about the queried ID
/// (R4-N01). Every line must be sound and every ID listed once, whichever ID is queried and
/// whether or not it is listed, and only a listing that ends with its closing blank line is
/// complete: without it, an empty listing cannot be told from one cut short.
#[cfg(target_os = "macos")]
#[test]
fn ipcs_listings_are_checked_whole() {
    let queried = ipcs_line(65_536, 0x0052_e3e1, "--rw-------");
    let other = ipcs_line(131_073, 0, "--rw-------");
    let (queried, other) = (queried.as_str(), other.as_str());

    // Sound listings: with the queried ID, without it, empty, and with each kind of mode.
    assert_eq!(
        listed_key(&ipcs_listed(&[queried, other]), 65_536).unwrap(),
        Some(5_432_289)
    );
    assert_eq!(listed_key(&ipcs_listed(&[other]), 65_536).unwrap(), None);
    assert_eq!(listed_key(&ipcs_listed(&[]), 65_536).unwrap(), None);
    for mode in [
        "--rw-------",
        "--r--r--r--",
        "--rw-rw-rw-",
        "-----------",
        "--r---w----",
    ] {
        let listed = ipcs_listed(&[ipcs_line(65_536, 7, mode).as_str()]);
        assert_eq!(listed_key(&listed, 65_536).unwrap(), Some(7), "{mode}");
    }

    // Cut short: before the closing blank line, or within a line.
    for cut in [
        IPCS_HEAD.to_owned(),
        format!("{IPCS_HEAD}{queried}"),
        format!("{IPCS_HEAD}{other}"),
        format!("{IPCS_HEAD}{queried}{other}"),
        format!("{IPCS_HEAD}{queried}{}", &other[..20]),
        format!("{IPCS_HEAD}{}", &queried[..queried.len() - 1]),
    ] {
        let error = listed_key(&cut, 65_536).unwrap_err().to_string();
        assert!(error.contains("may be cut short"), "{cut:?}: {error}");
    }

    // A malformed line, before or after the queried ID's sound line, or without it.
    let mut malformed: Vec<String> = [
        "--rw------",
        "--rw--------",
        "--rwx------",
        "--rwa------",
        "--ra-------",
        "-Drw-------",
        "D-rw-------",
        "--rw-r--r-x",
        "rw-------",
        "0600",
    ]
    .iter()
    .map(|mode| ipcs_line(196_610, 7, mode))
    .collect();
    malformed.extend(
        [
            "\n",
            "m 196610 0x00000007 --rw------- ie_test\n",
            "m 196610 0x00000007 --rw------- ie_test staff staff\n",
            "q 196610 0x00000007 --rw------- ie_test staff\n",
            "m +196610 0x00000007 --rw------- ie_test staff\n",
            "m 0196610 0x00000007 --rw------- ie_test staff\n",
            "m 196610x 0x00000007 --rw------- ie_test staff\n",
            "m 196610 0x0000007 --rw------- ie_test staff\n",
            "m 196610 0x000000007 --rw------- ie_test staff\n",
            "m 196610 0x0000000A --rw------- ie_test staff\n",
            "m 196610 0X00000007 --rw------- ie_test staff\n",
            "m 196610 7 --rw------- ie_test staff\n",
        ]
        .map(str::to_owned),
    );
    for bad in malformed.iter().map(String::as_str) {
        for lines in [[bad, queried], [queried, bad], [other, bad]] {
            let listed = ipcs_listed(&lines);
            let error = listed_key(&listed, 65_536).unwrap_err().to_string();
            assert_eq!(
                error,
                format!("unexpected ipcs output: {:?}", bad.trim_end_matches('\n')),
                "{listed:?}"
            );
        }
    }

    // Anything after the closing blank line.
    for after in [
        format!("{}\n", ipcs_listed(&[queried])),
        format!("{}{other}\n", ipcs_listed(&[queried])),
    ] {
        let error = listed_key(&after, 65_536).unwrap_err().to_string();
        assert!(
            error.starts_with("unexpected ipcs output"),
            "{after:?}: {error}"
        );
    }

    // Every ID once: the queried one, or another, with the queried ID listed or not.
    let requeried = ipcs_line(65_536, 0, "--rw-------");
    let again = ipcs_line(131_073, 9, "--rw-------");
    let (requeried, again) = (requeried.as_str(), again.as_str());
    for lines in [
        vec![queried, queried],
        vec![queried, requeried],
        vec![other, other],
        vec![other, again],
        vec![queried, other, again],
        vec![other, queried, again],
    ] {
        let listed = ipcs_listed(&lines);
        let error = listed_key(&listed, 65_536).unwrap_err().to_string();
        assert!(error.contains("more than once"), "{listed:?}: {error}");
    }
}

/// A listing program that exits successfully but prints a diagnostic on its standard error has
/// not been seen to list everything, so the listing fails whatever it printed on its standard
/// output (R4-N01): the head alone, a complete listing, or nothing.
#[cfg(target_os = "macos")]
#[test]
fn a_listing_with_a_diagnostic_is_an_error() {
    let limit = Duration::from_secs(10);
    let printing = |listed: &str, diagnostic: &str| {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", r#"printf '%s' "$1"; printf '%s' "$2" >&2"#, "sh"]);
        command.args([listed, diagnostic]);
        command
    };
    let complete = ipcs_listed(&[]);
    let said = "ipcs: sysctlbyname: Operation not permitted\n";
    for listed in [IPCS_HEAD, complete.as_str(), ""] {
        let error = listing(&mut printing(listed, said), limit)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("exited successfully but printed a diagnostic")
                && error.contains("sysctlbyname: Operation not permitted"),
            "{error}"
        );
    }
    for diagnostic in ["\n", "\u{fffd}"] {
        assert!(listing(&mut printing(&complete, diagnostic), limit).is_err());
    }
    let mut not_utf8 = Command::new("/bin/sh");
    not_utf8.args([
        "-c",
        r#"printf '%s' "$1"; printf '\377' >&2"#,
        "sh",
        complete.as_str(),
    ]);
    assert!(listing(&mut not_utf8, limit).is_err());

    // The same listing without a diagnostic is read.
    let listed = listing(&mut printing(&complete, ""), limit).unwrap();
    assert_eq!(listed, complete);
    assert_eq!(listed_key(&listed, 65_536).unwrap(), None);
}

/// A listing program that fills its output pipes is read to its end (R4-N02): its standard
/// output and its standard error are read together, so that it never waits on a full pipe
/// while the other one is read. Each pipe holds far less than the 1 MiB written to it, and
/// every byte is collected, from one pipe, from the other, from both one after the other and
/// from both at once, well within the limit of `ipcs`.
#[cfg(target_os = "macos")]
#[test]
fn a_listing_reads_both_of_its_pipes_at_once() {
    const SIZE: usize = 1 << 20;
    let write = |letter: char| format!(r"head -c {SIZE} /dev/zero | tr '\0' {letter}");
    let (out, err) = (write('o'), write('e'));
    for (script, sizes) in [
        (out.clone(), (SIZE, 0)),
        (format!("{err} >&2"), (0, SIZE)),
        (format!("{out}; {err} >&2"), (SIZE, SIZE)),
        (format!("{err} >&2; {out}"), (SIZE, SIZE)),
        (format!("{out} & {err} >&2; wait"), (SIZE, SIZE)),
    ] {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", &script]);
        let started = Instant::now();
        let output = output_within(&mut command, IPCS_TIMEOUT)
            .unwrap_or_else(|error| panic!("{script}: {error}"));
        assert!(output.status.success(), "{script}: {}", output.status);
        for (read, letter, size) in [
            (&output.stdout, b'o', sizes.0),
            (&output.stderr, b'e', sizes.1),
        ] {
            assert!(
                read.len() == size && read.iter().all(|&byte| byte == letter),
                "{script}: {} bytes of {}",
                read.len(),
                char::from(letter)
            );
        }
        assert!(started.elapsed() < IPCS_TIMEOUT, "{script}");
    }
}

/// A listing program still at work at its limit is ended there (R4-N02): one that writes to
/// both of its pipes without end is killed and reaped, and one that exited while a process it
/// started still holds its pipes is reaped, and its pipes are given up rather than read until
/// that process lets them go. That process is not this one's child, so it is not ended here;
/// it writes for at most 3 s, and stops at its first write after its pipes are closed.
#[cfg(target_os = "macos")]
#[test]
fn a_listing_past_its_limit_is_ended_and_reaped() {
    let limit = Duration::from_millis(500);
    let scratch = tempfile::Builder::new()
        .prefix("ie-listing-")
        .tempdir()
        .unwrap();
    let pid_file = scratch.path().join("pid");
    let mut endless = Command::new("/bin/sh");
    endless
        .args([
            "-c",
            r#"echo $$ > "$1"; while :; do echo o; echo e >&2; done"#,
            "sh",
        ])
        .arg(&pid_file);
    let started = Instant::now();
    let error = output_within(&mut endless, limit).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
    assert!(started.elapsed() < limit * 4, "{:?}", started.elapsed());
    let pid: libc::pid_t = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // SAFETY: Signal 0 sends nothing; it only asks whether a process has this PID. A child that
    // is not yet reaped still has it.
    let found = unsafe { libc::kill(pid, 0) };
    let error = io::Error::last_os_error();
    assert_eq!(
        (found, error.raw_os_error()),
        (-1, Some(libc::ESRCH)),
        "{error}"
    );

    let mut held = Command::new("/bin/sh");
    held.args([
        "-c",
        "(i=0; while [ $i -lt 30 ]; do echo held || exit; i=$((i+1)); sleep 0.1; done) & exit 0",
    ]);
    let started = Instant::now();
    let error = output_within(&mut held, limit).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
    assert!(
        error.to_string().contains("did not close its output"),
        "{error}"
    );
    assert!(started.elapsed() < limit * 4, "{:?}", started.elapsed());
}

/// The test that also runs as the observer process, and the argument that gives it that role
/// with the ID to attach. libtest takes the argument for one more name filter, which matches no
/// test, so the observer process runs that test alone.
#[cfg(unix)]
const OBSERVER_TEST: &str = "cluster::an_attached_segment_is_not_taken_for_released";
#[cfg(unix)]
const OBSERVER_ROLE: &str = "ie-shared-memory-observer=";
#[cfg(unix)]
const ATTACHED: &str = "ie-shared-memory-observer: attached";

/// A child process of the test that holds a segment attached, read-only, until it is told to
/// let go: this test binary, running `OBSERVER_TEST` in the observer role. Closing its stdin
/// tells it to detach and exit. Drop does so on every path that did not, and kills the child, an
/// unreaped child of this process, if it does not exit in time; the kernel detaches the
/// segments of a process when it exits.
#[cfg(unix)]
struct Observer {
    child: Child,
}

#[cfg(unix)]
impl Observer {
    /// Starts the observer and waits until it has attached `segment`.
    fn attach(segment: SharedMemory) -> io::Result<Self> {
        use std::io::{BufRead, BufReader};

        ensure_child_reaping()?;
        let mut observer = Self {
            child: Command::new(env::current_exe()?)
                .args(["--exact", "--nocapture", OBSERVER_TEST])
                .arg(format!("{OBSERVER_ROLE}{}", segment.id))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        };
        let stdout = observer
            .child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("the observer process has no stdout"))?;
        let (attached, said) = std::sync::mpsc::channel();
        // Reads to the end, so that the observer never blocks on a full pipe.
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line == ATTACHED {
                    let _ = attached.send(());
                }
            }
        });
        said.recv_timeout(POSTGRES_TIMEOUT)
            .map_err(|_| io::Error::other("the observer process did not attach the segment"))?;
        Ok(observer)
    }

    /// Tells the observer to detach, and waits until it has exited successfully.
    fn detach(mut self) -> io::Result<()> {
        let status = self.end(POSTGRES_TIMEOUT)?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "the observer process failed ({status})"
            )));
        }
        Ok(())
    }

    /// Closes the observer's stdin and reaps it, killing it if it has not exited within
    /// `limit`. Returns how it ended.
    fn end(&mut self, limit: Duration) -> io::Result<ExitStatus> {
        drop(self.child.stdin.take());
        if let Ok(status) = wait_within(&mut self.child, limit, "the observer process") {
            return Ok(status);
        }
        if self.child.try_wait()?.is_none() {
            self.child.kill()?;
        }
        self.child.wait()
    }
}

#[cfg(unix)]
impl Drop for Observer {
    fn drop(&mut self) {
        if let Err(error) = self.end(POSTGRES_TIMEOUT) {
            cleanup_error("could not end the observer process", error);
        }
    }
}

/// The observer role: attaches the segment `id` read-only, says so on a line of its own, holds
/// the segment until stdin closes, then detaches it.
#[cfg(unix)]
fn hold_attached(id: libc::c_int) -> io::Result<()> {
    use std::io::Read;

    // SAFETY: shmat maps the segment read-only at an address that the kernel chooses. The
    // address is only passed back to shmdt; nothing reads or writes through it.
    let address = unsafe { libc::shmat(id, std::ptr::null(), libc::SHM_RDONLY) };
    if address.addr() == usize::MAX {
        return Err(io::Error::last_os_error());
    }
    let said = {
        let mut out = io::stdout().lock();
        writeln!(out, "\n{ATTACHED}").and_then(|()| out.flush())
    };
    let held = said.and_then(|()| io::stdin().read_to_end(&mut Vec::new()));
    // SAFETY: `address` is the attachment made above, and it is detached once.
    let detached = if unsafe { libc::shmdt(address) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    };
    held.and(detached)
}

/// A segment that another process still has attached is not released when PostgreSQL removes
/// it on a normal stop (R3-N01). An observer process of the test attaches the recorded segment
/// read-only. After the stop the fixture reports the segment as removed but still attached;
/// only once the observer detaches, explicitly or through its drop, is it released. On macOS,
/// IPC_STAT answers EINVAL already in between, as for a released segment.
#[cfg(unix)]
#[test]
fn an_attached_segment_is_not_taken_for_released() {
    if let Some(id) = env::args().find_map(|arg| arg.strip_prefix(OBSERVER_ROLE).map(str::to_owned))
    {
        hold_attached(id.parse().unwrap()).unwrap();
        return;
    }
    for explicit_detach in [true, false] {
        let mut cluster = Cluster::start_new();
        let segment = cluster.shared_memory.unwrap();
        let (data_root, socket_root) = (
            cluster.dir.path().to_owned(),
            cluster.socket_dir.path().to_owned(),
        );
        let observer = Observer::attach(segment).unwrap();
        assert_eq!(segment.state().unwrap(), Segment::Present);

        let error = cluster.try_stop().unwrap_err();
        assert!(cluster.postmaster.is_none());
        assert_eq!(
            error.to_string(),
            format!(
                "the shared memory segment of owned PostgreSQL (key {}, ID {}) is removed but \
                 still attached, so it is not released",
                segment.key, segment.id
            )
        );
        assert_eq!(segment.state().unwrap(), Segment::RemovedButAttached);
        #[cfg(target_os = "macos")]
        assert_eq!(
            segment.stat().unwrap_err().raw_os_error(),
            Some(libc::EINVAL)
        );
        #[cfg(target_os = "linux")]
        assert_eq!(segment.stat().unwrap(), libc::IPC_PRIVATE);

        if explicit_detach {
            observer.detach().unwrap();
        } else {
            drop(observer);
        }
        assert_eq!(
            segment.state().unwrap(),
            Segment::Removed,
            "{explicit_detach}"
        );
        drop(cluster);
        assert!(!data_root.exists());
        assert!(!socket_root.exists());
    }
}

/// An observer that does not exit when told to is killed, and the kernel detaches its segment
/// with it: the postmaster then stops with its segment released.
#[cfg(unix)]
#[test]
fn a_stuck_observer_is_killed_and_its_segment_detached() {
    use std::os::unix::process::ExitStatusExt;

    let mut cluster = Cluster::start_new();
    let segment = cluster.shared_memory.unwrap();
    let mut observer = Observer::attach(segment).unwrap();
    let pid = libc::pid_t::try_from(observer.child.id()).unwrap();
    // SAFETY: The observer is an unreaped child of this process, so its PID still names it.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGSTOP) }, 0);
    let status = observer.end(Duration::from_millis(200)).unwrap();
    assert_eq!(status.signal(), Some(libc::SIGKILL));
    drop(observer);
    cluster.stop();
    assert_eq!(segment.state().unwrap(), Segment::Removed);
}

/// The start fails after PostgreSQL is ready, before its segment is recorded (R3-N02). The
/// fixture stops its own postmaster with a fast shutdown, which removes the segment, reaps it
/// and returns the start error alone. Another running cluster is not touched, and the test
/// directories stay usable and are removed with the fixture.
#[cfg(unix)]
#[test]
fn a_start_failing_before_its_segment_is_recorded_stops_postgres_normally() {
    let mut witness = Cluster::start_new();
    let witness_segment = witness.shared_memory.unwrap();
    let mut cluster = Cluster::initialize(5432);
    cluster.fault = Some(Fault::BeforeRecord);
    let error = cluster.try_start().unwrap_err();
    assert_eq!(error.to_string(), "injected test fault: BeforeRecord");
    assert!(cluster.fault.is_none());
    assert!(cluster.postmaster.is_none());
    assert!(cluster.shared_memory.is_none());
    let segment = cluster.retained_segment.take().unwrap();
    assert_eq!(segment.state().unwrap(), Segment::Removed);
    // A fast shutdown that completes removes the PID file and logs its end; a postmaster that
    // was killed does neither.
    assert!(!cluster.dir.path().join("data/postmaster.pid").exists());
    let log = fs::read_to_string(cluster.dir.path().join("postgres.log")).unwrap();
    assert!(log.contains("database system is shut down"), "{log}");
    witness
        .postmaster
        .as_mut()
        .unwrap()
        .require_running()
        .unwrap();
    assert_eq!(witness_segment.state().unwrap(), Segment::Present);

    cluster.try_start().unwrap();
    let restarted = cluster.shared_memory.unwrap();
    assert_eq!(restarted.state().unwrap(), Segment::Present);
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    cluster.stop();
    assert_eq!(restarted.state().unwrap(), Segment::Removed);
    drop(cluster);
    assert!(!data_root.exists());
    assert!(!socket_root.exists());
    witness.stop();
    assert_eq!(witness_segment.state().unwrap(), Segment::Removed);
}

/// The fast shutdown after a failed start reports a failure: the fixture ends the postmaster
/// through its forced path, keeps the start error first, adds why the shutdown failed and
/// keeps the test directories, whose PID file would name a segment that a killed postmaster
/// leaves. The fault follows a real fast shutdown, so nothing is left to kill and the segment
/// is released; the test then removes the directories it created.
#[cfg(unix)]
#[test]
fn a_failed_start_that_does_not_stop_normally_keeps_its_evidence() {
    let mut witness = Cluster::start_new();
    let witness_segment = witness.shared_memory.unwrap();
    let mut cluster = Cluster::start_new();
    // The state of a start that failed before its segment was recorded.
    cluster.proxy.disable();
    let segment = cluster.shared_memory.take().unwrap();
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    cluster.fault = Some(Fault::FailedStartStop);
    let message = cluster
        .abandon_start(io::Error::other("start check failed"))
        .unwrap_err()
        .to_string();
    assert!(
        message.starts_with(
            "start check failed; the owned postmaster did not stop normally, so it is ended by \
             force: injected test fault: FailedStartStop; its shared memory segment was not \
             recorded and may remain; kept "
        ),
        "{message}"
    );
    assert!(
        message.contains(&data_root.display().to_string())
            && message.contains(&socket_root.display().to_string()),
        "{message}"
    );
    assert!(cluster.postmaster.is_none());
    assert_eq!(segment.state().unwrap(), Segment::Removed);
    drop(cluster);
    assert!(data_root.exists());
    assert!(socket_root.exists());
    fs::remove_dir_all(&data_root).unwrap();
    fs::remove_dir_all(&socket_root).unwrap();
    witness
        .postmaster
        .as_mut()
        .unwrap()
        .require_running()
        .unwrap();
    assert_eq!(witness_segment.state().unwrap(), Segment::Present);
    witness.stop();
    assert_eq!(witness_segment.state().unwrap(), Segment::Removed);
}

/// The base directories of the test paths may contain `..` (R3-N02). PostgreSQL records its
/// data directory with `..` removed, so the fixture resolves each base before it creates
/// anything in it: the paths it uses are resolved, PostgreSQL's PID file and socket lock file
/// name the data directory exactly as the fixture does, the ownership check passes, and the
/// stop releases the segment and the files.
#[test]
fn base_paths_with_dot_dot_are_resolved_before_postgres_starts() {
    let socket_base = env::var_os("IE_TEST_SOCKET_DIR").map_or_else(env::temp_dir, PathBuf::from);
    let scratch = [socket_base, env::temp_dir()].map(|base| {
        tempfile::Builder::new()
            .prefix("ie-paths-")
            .tempdir_in(base)
            .unwrap()
    });
    for base in &scratch {
        fs::create_dir(base.path().join("sub")).unwrap();
    }
    let [socket_base, data_base] = scratch.each_ref().map(|base| base.path().join("sub/.."));
    let mut cluster = Cluster::initialize_in(5432, &socket_base, &data_base);
    cluster.try_start().unwrap();
    for (dir, base) in [
        (cluster.socket_dir.path(), &scratch[0]),
        (cluster.dir.path(), &scratch[1]),
    ] {
        assert_eq!(dir.parent().unwrap(), resolved(base.path()).unwrap());
        assert_eq!(resolved(dir).unwrap(), dir);
    }
    let data = cluster.dir.path().join("data");
    for record in [
        data.join("postmaster.pid"),
        cluster.socket_dir.path().join(".s.PGSQL.5432.lock"),
    ] {
        let record = fs::read_to_string(record).unwrap();
        assert_eq!(record.lines().nth(1), Some(config_path(&data).as_str()));
    }
    #[cfg(unix)]
    let segment = cluster.shared_memory.unwrap();
    #[cfg(unix)]
    assert_eq!(segment.state().unwrap(), Segment::Present);
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    cluster.stop();
    #[cfg(unix)]
    assert_eq!(segment.state().unwrap(), Segment::Removed);
    drop(cluster);
    assert!(!data_root.exists());
    assert!(!socket_root.exists());
}

/// A base directory that cannot be resolved fails before the fixture creates anything in it
/// or runs PostgreSQL.
#[test]
fn an_unresolvable_base_path_fails_before_anything_is_created() {
    let scratch = tempfile::Builder::new()
        .prefix("ie-paths-")
        .tempdir()
        .unwrap();
    // On Unix `..` after a missing directory cannot be resolved; Win32 resolves it by name.
    let missing = cfg!(unix).then(|| scratch.path().join("missing/.."));
    for base in std::iter::once(PathBuf::new()).chain(missing) {
        for (socket_base, data_base) in [(base.as_path(), scratch.path()), (scratch.path(), &base)]
        {
            let panic = std::panic::catch_unwind(|| {
                Cluster::initialize_in(5432, socket_base, data_base);
            })
            .expect_err("an unresolvable base must fail");
            let message = panic.downcast_ref::<String>().unwrap();
            assert!(
                message.starts_with("could not resolve the test base directory"),
                "{message}"
            );
            assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
        }
    }
}

/// How a child that the fixture dropped ended, read through the handle retained for the test.
#[cfg(windows)]
fn exit_code(child: &std::os::windows::io::OwnedHandle) -> u32 {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::WAIT_OBJECT_0,
        System::Threading::{GetExitCodeProcess, WaitForSingleObject},
    };

    // SAFETY: The retained process handle is live; a zero timeout only queries its state.
    let state = unsafe { WaitForSingleObject(child.as_raw_handle(), 0) };
    assert_eq!(state, WAIT_OBJECT_0, "the child is still running");
    let mut code = 0;
    // SAFETY: The process handle is live and the output pointer is valid.
    assert_ne!(
        unsafe { GetExitCodeProcess(child.as_raw_handle(), &mut code) },
        0,
        "{}",
        io::Error::last_os_error()
    );
    code
}

/// A launch fails after the suspended child exists: before it is assigned to its job, or after
/// the assignment but before its main thread resumes. The fixture ends the child through its
/// retained handle and the job, the job is left empty, and the directories stay usable: the
/// next launch gets a fresh job, which owns the postmaster and every process it starts.
#[cfg(windows)]
#[test]
fn a_failed_launch_reclaims_its_child_and_the_next_launch_owns_its_processes() {
    for fault in [Fault::BeforeAssign, Fault::BeforeResume] {
        let mut cluster = Cluster::initialize(5432);
        cluster.fault = Some(fault);
        let error = cluster.try_start().unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("injected test fault: {fault:?}")),
            "{error}"
        );
        assert!(cluster.fault.is_none());
        assert!(cluster.postmaster.is_none());
        let failed_job = cluster.job.observer().unwrap();
        assert_eq!(failed_job.active_processes().unwrap(), 0, "{fault:?}");
        // Child::kill and TerminateJobObject both end a process with exit code 1; the suspended
        // child never ran PostgreSQL.
        let child = cluster.retained_child.take().unwrap();
        assert_eq!(exit_code(&child), 1, "{fault:?}");
        assert!(
            !cluster.dir.path().join("data/postmaster.pid").exists(),
            "{fault:?}"
        );

        cluster.try_start().unwrap();
        assert!(cluster.job.active_processes().unwrap() > 1, "{fault:?}");
        assert_eq!(failed_job.active_processes().unwrap(), 0, "{fault:?}");
        let (data_root, socket_root) = (
            cluster.dir.path().to_owned(),
            cluster.socket_dir.path().to_owned(),
        );
        cluster.stop();
        assert_eq!(cluster.job.active_processes().unwrap(), 0);
        drop(cluster);
        assert!(!data_root.exists(), "{fault:?}");
        assert!(!socket_root.exists(), "{fault:?}");
    }
}

/// Creating the job for a launch fails: no child is spawned, PostgreSQL never runs, and a later
/// launch starts normally.
#[cfg(windows)]
#[test]
fn a_failed_job_creation_spawns_no_child() {
    let mut cluster = Cluster::initialize(5432);
    cluster.fault = Some(Fault::CreateJob);
    let error = cluster.try_start().unwrap_err();
    assert!(
        error.to_string().contains("injected test fault: CreateJob"),
        "{error}"
    );
    assert!(cluster.postmaster.is_none());
    assert!(cluster.retained_child.is_none());
    assert_eq!(cluster.job.active_processes().unwrap(), 0);
    assert!(!cluster.dir.path().join("data/postmaster.pid").exists());
    assert_eq!(
        fs::metadata(cluster.dir.path().join("postgres.log"))
            .unwrap()
            .len(),
        0
    );

    cluster.try_start().unwrap();
    assert!(cluster.job.active_processes().unwrap() > 1);
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    cluster.stop();
    drop(cluster);
    assert!(!data_root.exists());
    assert!(!socket_root.exists());
}

/// The cleanup cannot be confirmed: the fixture keeps the test directories and names them. The
/// fault follows the real cleanup, so the postmaster has in fact exited and its job is empty;
/// the test then removes the directories it created.
#[cfg(windows)]
#[test]
fn unconfirmed_cleanup_keeps_the_test_directories() {
    use std::os::windows::io::AsHandle;

    let mut cluster = Cluster::start_new();
    let postmaster = cluster
        .postmaster
        .as_ref()
        .unwrap()
        .0
        .as_handle()
        .try_clone_to_owned()
        .unwrap();
    let job = cluster.job.observer().unwrap();
    let (data_root, socket_root) = (
        cluster.dir.path().to_owned(),
        cluster.socket_dir.path().to_owned(),
    );
    cluster.fault = Some(Fault::UnconfirmedCleanup);
    let message = cluster.try_stop().unwrap_err().to_string();
    assert!(
        message.contains(
            "could not confirm PostgreSQL process cleanup: injected test fault: UnconfirmedCleanup"
        ),
        "{message}"
    );
    assert!(
        message.contains(&data_root.display().to_string()),
        "{message}"
    );
    drop(cluster);

    assert!(data_root.exists());
    assert!(socket_root.exists());
    assert_eq!(exit_code(&postmaster), 0);
    assert_eq!(job.active_processes().unwrap(), 0);
    fs::remove_dir_all(&data_root).unwrap();
    fs::remove_dir_all(&socket_root).unwrap();
}
