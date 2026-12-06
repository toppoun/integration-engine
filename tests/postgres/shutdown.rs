use std::{
    fs::{self, File},
    io::{self, Write},
    process::{Command, ExitStatus},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use super::*;

#[cfg(unix)]
const SIGNALS: &[&str] = &["TERM", "INT"];
#[cfg(windows)]
const SIGNALS: &[&str] = &["Ctrl+C"];

#[tokio::test]
async fn serve_shuts_down_cleanly_on_os_signals() {
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let dir = tempdir().unwrap();
    for signal in SIGNALS {
        let http = available_address();
        let log = dir.path().join("shutdown.log");
        let mut command = serve_command(dir.path(), &db, http);
        command.env("IE_LOG_FORMAT", "json");
        isolate_console(&mut command);
        let mut child = ServerProcess(command.stderr(File::create(&log).unwrap()).spawn().unwrap());
        wait_until_ready(http).await;

        let started = Instant::now();
        send_signal(signal, &mut child.0);
        let status = wait_for_exit(&mut child).await;
        let elapsed = started.elapsed();
        eprintln!("{signal}, normal stderr: {elapsed:?}, exit {status}");
        assert_eq!(status.code(), Some(0));
        assert!(elapsed < api::SHUTDOWN_TIMEOUT);
        let logs = fs::read_to_string(log).unwrap();
        assert!(!logs.contains(PASSWORD));
        assert!(!logs.contains("postgres://"));
        assert!(logs.lines().any(|line| {
            let event: Value = serde_json::from_str(line).unwrap();
            event["fields"]["message"] == "shutdown complete"
        }));
        assert!(request(http, "/health").await.is_err());
    }
}

#[tokio::test]
async fn preloaded_stderr_allows_http_and_bounds_shutdown() {
    let mut db = Cluster::start_new();
    migrate_with_cli(&db);
    let dir = tempdir().unwrap();
    let http = available_address();
    let (reader, mut writer) = io::pipe().unwrap();
    let mut command = serve_command(dir.path(), &db, http);
    isolate_console(&mut command);
    command.stderr(writer.try_clone().unwrap());

    // Keep the read end open and unread. Single-byte writes fill even the last byte of
    // available capacity. The writer remains blocked until we close the read end.
    let bytes = Arc::new(AtomicUsize::new(0));
    let filler = thread::spawn({
        let bytes = bytes.clone();
        move || {
            while writer.write_all(b"x").is_ok() {
                bytes.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    let filled = timeout(Duration::from_secs(4), async {
        loop {
            let written = bytes.load(Ordering::Relaxed);
            sleep(Duration::from_millis(150)).await;
            if written > 0 && written == bytes.load(Ordering::Relaxed) {
                break written;
            }
        }
    })
    .await
    .expect("stderr pipe did not fill");

    let started = Instant::now();
    let mut child = ServerProcess(command.spawn().unwrap());
    drop(command);
    timeout(Duration::from_secs(12), async {
        while TcpStream::connect(http).await.is_err() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("ie did not bind its HTTP listener");
    eprintln!(
        "preloaded stderr, TCP accepted after {:?}",
        started.elapsed()
    );
    let (health, ready) = tokio::join!(
        measured_request(http, "/health", "startup"),
        measured_request(http, "/ready", "startup"),
    );
    assert_status(health.unwrap(), 200, "ok");
    assert_status(ready.unwrap(), 200, "ready");

    db.proxy.pause_responses();
    let ready = async {
        let started = Instant::now();
        let response = request(http, "/ready").await;
        (started.elapsed(), response)
    };
    let health = async {
        timeout(Duration::from_secs(1), async {
            while !db.proxy.response_blocked() {
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("no database response reached the proxy");
        let started = Instant::now();
        let response = timeout(Duration::from_secs(1), request(http, "/health")).await;
        (started.elapsed(), response)
    };
    let ((ready_elapsed, ready), (health_elapsed, health)) = tokio::join!(ready, health);
    eprintln!("/health with full stderr and DB response stalled: {health_elapsed:?}");
    assert_status(health.expect("/health did not respond").unwrap(), 200, "ok");
    eprintln!("/ready with full stderr and DB response stalled: {ready_elapsed:?}");
    assert_status(ready.expect("/ready did not respond"), 503, "not_ready");
    assert!(
        (api::READY_TIMEOUT..api::READY_TIMEOUT + Duration::from_millis(500))
            .contains(&ready_elapsed)
    );

    db.proxy.resume_responses();
    assert_status(request(http, "/ready").await.unwrap(), 200, "ready");

    db.stop();
    assert_status(
        measured_request(http, "/ready", "database stopped")
            .await
            .unwrap(),
        503,
        "not_ready",
    );
    let restarting = Instant::now();
    db.start();
    wait_until_ready(http).await;
    eprintln!(
        "preloaded stderr, database restart to HTTP 200: {:?}",
        restarting.elapsed()
    );
    assert_status(
        measured_request(http, "/ready", "database recovered")
            .await
            .unwrap(),
        200,
        "ready",
    );

    let started = Instant::now();
    let signal = SIGNALS[0];
    send_signal(signal, &mut child.0);
    let status = wait_for_exit(&mut child).await;
    let elapsed = started.elapsed();
    assert_eq!(bytes.load(Ordering::Relaxed), filled);
    drop(reader);
    filler.join().unwrap();
    eprintln!("{signal}, full stderr ({filled} filler bytes): {elapsed:?}, exit {status}");
    assert_eq!(status.code(), Some(1));
    assert!(
        (api::SHUTDOWN_TIMEOUT..api::SHUTDOWN_TIMEOUT + Duration::from_secs(2)).contains(&elapsed)
    );
}

async fn measured_request(
    address: SocketAddr,
    path: &str,
    phase: &str,
) -> io::Result<(u16, String)> {
    let started = Instant::now();
    let result = request(address, path).await;
    eprintln!(
        "preloaded stderr, {phase}, {path}: {:?} in {:?}",
        result.as_ref().map(|response| response.0),
        started.elapsed(),
    );
    result
}

async fn wait_for_exit(child: &mut ServerProcess) -> ExitStatus {
    timeout(api::SHUTDOWN_TIMEOUT + Duration::from_secs(2), async {
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                return status;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("ie did not shut down at its deadline")
}

#[cfg(unix)]
fn isolate_console(_: &mut Command) {}

#[cfg(unix)]
fn send_signal(signal: &str, child: &mut Child) {
    cluster::ensure_child_reaping().unwrap();
    assert!(child.try_wait().unwrap().is_none());
    let pid = libc::pid_t::try_from(child.id()).unwrap();
    let signal = match signal {
        "TERM" => libc::SIGTERM,
        "INT" => libc::SIGINT,
        _ => unreachable!(),
    };
    // SAFETY: The test is the only waiter, and the direct child has not been reaped.
    assert_eq!(
        unsafe { libc::kill(pid, signal) },
        0,
        "{}",
        io::Error::last_os_error()
    );
}

#[cfg(windows)]
fn isolate_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE;

    command.creation_flags(CREATE_NEW_CONSOLE);
}

#[cfg(windows)]
const WINDOWS_SIGNAL_ARGS: [&str; 4] = [
    "--ignored",
    "--exact",
    "shutdown::send_windows_ctrl_c",
    "--nocapture",
];

#[cfg(windows)]
fn send_signal(_: &str, child: &mut Child) {
    use std::{
        os::windows::{io::AsRawHandle, process::CommandExt},
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::DuplicateHandle,
        System::Threading::{
            DETACHED_PROCESS, GetCurrentProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE,
        },
    };

    assert!(child.try_wait().unwrap().is_none());
    let mut helper = ServerProcess(
        Command::new(env::current_exe().unwrap())
            .args(WINDOWS_SIGNAL_ARGS)
            .env_clear()
            .creation_flags(DETACHED_PROCESS)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut handle = ptr::null_mut();
    // SAFETY: Both children and the output pointer are live. The new handle belongs
    // to the helper's handle table and has only query and wait access.
    let duplicated = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            child.as_raw_handle(),
            helper.0.as_raw_handle(),
            &mut handle,
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            0,
        )
    };
    assert_ne!(duplicated, 0, "{}", io::Error::last_os_error());
    helper
        .0
        .stdin
        .take()
        .unwrap()
        .write_all(&(handle as usize).to_ne_bytes())
        .unwrap();
    assert!(
        helper.0.wait().unwrap().success(),
        "could not signal the owned Windows console",
    );
}

#[cfg(windows)]
#[test]
#[ignore = "internal subprocess for the Windows shutdown tests"]
fn send_windows_ctrl_c() {
    use std::{io::Read, os::windows::io::RawHandle};
    use windows_sys::Win32::{
        Foundation::WAIT_TIMEOUT,
        System::{
            Console::{
                AttachConsole, CTRL_C_EVENT, FreeConsole, GenerateConsoleCtrlEvent,
                GetConsoleProcessList, SetConsoleCtrlHandler,
            },
            Threading::{GetProcessId, WaitForSingleObject},
        },
    };

    if !env::args().skip(1).eq(WINDOWS_SIGNAL_ARGS) {
        return;
    }
    let mut bytes = [0; size_of::<usize>()];
    io::stdin()
        .read_exact(&mut bytes)
        .expect("missing duplicated process handle");
    let handle = usize::from_ne_bytes(bytes);
    assert!(handle != 0 && handle <= isize::MAX as usize);
    // The duplicate remains in the helper's handle table until the OS exits it.
    let target = handle as RawHandle;
    // SAFETY: Win32 validates the handle value. The console list buffer has two entries.
    unsafe {
        let pid = GetProcessId(target);
        assert_ne!(pid, 0, "{}", io::Error::last_os_error());
        assert_eq!(
            WaitForSingleObject(target, 0),
            WAIT_TIMEOUT,
            "owned child already exited"
        );
        assert_ne!(AttachConsole(pid), 0, "{}", io::Error::last_os_error());
        assert_ne!(
            SetConsoleCtrlHandler(None, 1),
            0,
            "{}",
            io::Error::last_os_error()
        );
        let mut members = [0; 2];
        assert_eq!(GetConsoleProcessList(members.as_mut_ptr(), 2), 2);
        assert!(members.contains(&pid) && members.contains(&std::process::id()));
        // If the PID was reused before AttachConsole, the original handle is now
        // signalled. After attachment, PID reuse cannot move the helper to another console.
        assert_eq!(
            WaitForSingleObject(target, 0),
            WAIT_TIMEOUT,
            "owned child exited before console verification"
        );
        assert_ne!(
            GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0),
            0,
            "{}",
            io::Error::last_os_error()
        );
        assert_ne!(FreeConsole(), 0, "{}", io::Error::last_os_error());
    }
}

#[cfg(windows)]
#[test]
fn stale_signal_environment_does_not_run_the_windows_helper() {
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "shutdown::send_windows_ctrl_c"])
        .env("IE_TEST_SIGNAL_PID", "stale-non-pid")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 ignored"));
}
