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
    #[cfg(windows)]
    job: job::PostgresJob,
    /// A failure the reclamation tests inject once into the fixture's own steps.
    #[cfg(windows)]
    fault: Option<Fault>,
    /// A duplicate handle of a child launched while a fault was armed, so that a test can see
    /// how the child ended after the fixture dropped it.
    #[cfg(windows)]
    retained_child: Option<std::os::windows::io::OwnedHandle>,
}

/// Where an injected failure occurs. Its error says "injected test fault", so it cannot be
/// taken for a Win32 failure, which carries an OS error code.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Creating the job for the next launch fails, so no child may be spawned.
    CreateJob,
    /// The child is spawned suspended, but not assigned to its job.
    BeforeAssign,
    /// The child is assigned to its job, but its main thread is not resumed.
    BeforeResume,
    /// The cleanup succeeds, but reports that it could not be confirmed.
    UnconfirmedCleanup,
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
        #[cfg(unix)]
        ensure_child_reaping().unwrap();

        let socket_base =
            env::var_os("IE_TEST_SOCKET_DIR").map_or_else(env::temp_dir, PathBuf::from);
        let socket_base = std::path::absolute(socket_base).unwrap();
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
            .tempdir()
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
            #[cfg(windows)]
            job: job::PostgresJob::new().expect("could not create the private PostgreSQL job"),
            #[cfg(windows)]
            fault: None,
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
            Err(error) => self.finish_process(Err(error)),
        }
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
    #[cfg(windows)]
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

    fn finish_process<T>(&mut self, result: io::Result<T>) -> io::Result<T> {
        #[cfg(windows)]
        let job_result = self.job.terminate_remaining();
        let mut postmaster = self.postmaster.take().unwrap();
        let reaped = postmaster.reap_or_kill();
        #[cfg(windows)]
        let reaped = job_result
            .and(reaped)
            .and_then(|()| self.injected(Fault::UnconfirmedCleanup));
        if let Err(error) = reaped {
            self.dir.disable_cleanup(true);
            self.socket_dir.disable_cleanup(true);
            return Err(io::Error::other(format!(
                "could not confirm PostgreSQL process cleanup: {error}; kept {} and {}",
                self.dir.path().display(),
                self.socket_dir.path().display()
            )));
        }
        self.dir.disable_cleanup(false);
        self.socket_dir.disable_cleanup(false);
        result
    }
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
        let deadline = Instant::now() + POSTGRES_TIMEOUT;
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "owned PostgreSQL did not exit",
                ));
            }
            thread::sleep(POLL_INTERVAL);
        }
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
        let postmaster = crashed.postmaster.as_mut().unwrap();
        postmaster.0.kill().unwrap();
        assert!(!postmaster.wait_for_exit().unwrap().success());

        let pid_file = crashed.dir.path().join("data/postmaster.pid");
        let record = fs::read_to_string(&pid_file).expect("crash should leave the PID file");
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
    }
    witness.stop();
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
    cluster.stop();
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
