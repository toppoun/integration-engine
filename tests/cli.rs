mod common;

use std::{io, net::TcpListener, process::Output};

use common::ie_command;
use integration_engine::security::ApiKeySecret;
use tempfile::tempdir;

fn assert_failure(output: Output, message: &str, code: i32) {
    assert_eq!(output.status.code(), Some(code));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(message), "unexpected diagnostic: {stderr}");
    assert!(!stderr.contains("dummy-secret"));
    assert!(output.stdout.is_empty());
}

#[test]
fn version_works_without_config() {
    let dir = tempdir().unwrap();
    let output = ie_command(dir.path()).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim_end(),
        concat!("ie ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn invalid_argument_uses_clap_exit_code() {
    let dir = tempdir().unwrap();
    let output = ie_command(dir.path()).arg("--unknown").output().unwrap();
    assert_failure(output, "unexpected argument", 2);
}

#[test]
fn serve_fails_on_missing_configuration() {
    let dir = tempdir().unwrap();
    let output = ie_command(dir.path()).arg("serve").output().unwrap();
    assert_failure(output, "IE_DATABASE_URL is required", 1);
}

#[test]
fn doctor_fails_on_invalid_configuration_without_disclosing_it() {
    let dir = tempdir().unwrap();
    let output = ie_command(dir.path())
        .arg("doctor")
        .env(
            "IE_DATABASE_URL",
            "postgres://ie:dummy-secret@127.0.0.1:invalid/ie",
        )
        .output()
        .unwrap();
    assert_failure(output, "invalid IE_DATABASE_URL", 1);
}

#[test]
fn serve_checks_database_before_binding_http() {
    let dir = tempdir().unwrap();
    // Keep the DB endpoint open without answering the PostgreSQL handshake.
    let unresponsive_db = TcpListener::bind("127.0.0.1:0").unwrap();
    let occupied_http = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "postgres://ie:dummy-secret@{}/ie?sslmode=disable",
        unresponsive_db.local_addr().unwrap(),
    );
    let output = ie_command(dir.path())
        .arg("serve")
        .env("IE_DATABASE_URL", url)
        .env(
            "IE_SERVER_PORT",
            occupied_http.local_addr().unwrap().port().to_string(),
        )
        .output()
        .unwrap();
    assert_failure(output, "timed out acquiring a PostgreSQL connection", 1);
}

#[test]
fn pghostaddr_cannot_redirect_a_connection() {
    let dir = tempdir().unwrap();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let port = decoy.local_addr().unwrap().port();
    let output = ie_command(dir.path())
        .arg("doctor")
        .env(
            "IE_DATABASE_URL",
            format!("postgres://ie:dummy-secret@[::1]:{port}/ie?sslmode=disable"),
        )
        .env("PGHOSTADDR", "127.0.0.1")
        .output()
        .unwrap();
    assert!(
        matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
        "ie contacted the conflicting address"
    );
    assert_failure(output, "PGHOSTADDR conflicts with IE_DATABASE_URL", 1);
}

#[test]
fn driver_environment_is_rejected_before_accessing_postgres() {
    let dir = tempdir().unwrap();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let url = format!(
        "postgres://ie:dummy-secret@{}/ie",
        decoy.local_addr().unwrap()
    );
    for key in [
        "PGHOST",
        "PGPORT",
        "PGUSER",
        "PGPASSWORD",
        "PGDATABASE",
        "PGPASSFILE",
        "PGSSLMODE",
        "PGSSLROOTCERT",
        "PGSSLCERT",
        "PGSSLKEY",
        "PGAPPNAME",
        "PGOPTIONS",
    ] {
        let output = ie_command(dir.path())
            .arg("doctor")
            .env("IE_DATABASE_URL", &url)
            .env(key, "dummy-secret")
            .output()
            .unwrap();
        assert_failure(output, &format!("{key} conflicts with IE_DATABASE_URL"), 1);
    }
    assert!(matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
}

#[test]
fn oversized_pool_is_rejected_before_database_connection() {
    let dir = tempdir().unwrap();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let url = format!(
        "postgres://ie:dummy-secret@{}/ie",
        decoy.local_addr().unwrap()
    );
    let output = ie_command(dir.path())
        .arg("serve")
        .env("IE_DATABASE_URL", url)
        .env("IE_DATABASE_MAX_CONNECTIONS", "101")
        .output()
        .unwrap();
    assert!(matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    assert_failure(output, "invalid IE_DATABASE_MAX_CONNECTIONS", 1);
}

/// A key or its hash typed in place of an argument: the usage error never shows it, on any
/// output and at any log level, exits with 2 and never contacts the database. The process
/// arguments themselves stay visible to the OS and the shell, which IE cannot protect.
#[test]
fn usage_errors_never_show_a_key_or_hash_typed_as_an_argument() {
    let dir = tempdir().unwrap();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let url = format!(
        "postgres://ie:dummy-secret@{}/ie?sslmode=disable",
        decoy.local_addr().unwrap()
    );
    let key = ApiKeySecret::generate().unwrap();
    let text = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let hash: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let id = &text[3..39];
    for secret in [text.as_str(), hash.as_str()] {
        let flag = format!("--{secret}");
        let name = format!("n\u{7}{secret}");
        let cases: [&[&str]; 15] = [
            &["api-key", "revoke", secret],
            &["api-key", "permissions", secret],
            &["api-key", "grant", secret, id, "read"],
            &["api-key", "grant", id, secret, "read"],
            &["api-key", "grant", id, id, secret],
            &["api-key", "ungrant", id, id, "read", secret],
            &["api-key", "create", "--name", &name],
            &["api-key", "create", "--name", "n", "--expires-at", secret],
            &["api-key", "create", "--name", "n", "--api-key", secret],
            &["api-key", "create", "--name", "n", secret],
            &["api-key", "create", "--name", "n", &flag],
            &["api-key", "list", secret],
            &["api-key", secret],
            &[secret],
            &["doctor", secret],
        ];
        // Failures name the case by its position, so that no key reaches the test output.
        for (case, args) in cases.iter().enumerate() {
            let output = ie_command(dir.path())
                .args(*args)
                .env("IE_DATABASE_URL", &url)
                .env("IE_LOG_LEVEL", "trace")
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(2), "case {case}");
            assert!(output.stdout.is_empty(), "case {case}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.starts_with("error: "), "case {case}");
            assert!(stderr.ends_with("For more information, try '--help'.\n"));
            for shown in [&text, &text[40..], &hash] {
                assert!(!stderr.contains(shown), "case {case}: a secret is shown");
            }
        }
    }
    assert!(
        matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
        "ie contacted the database"
    );

    // Help and version are printed as before.
    for args in [
        &["--help"][..],
        &["api-key", "--help"],
        &["api-key", "create", "--help"],
        &["--version"],
    ] {
        let output = ie_command(dir.path()).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}");
        assert!(!output.stdout.is_empty(), "{args:?}");
        assert!(output.stderr.is_empty(), "{args:?}");
    }
}

/// `argv[0]` is chosen by whoever starts `ie` and may be anything, a key or a hash included.
/// Usage, help and version name the program `ie` and never repeat it (R1-N03). Unix lets a
/// caller set `argv[0]` apart from the program path; Windows builds it from the path.
#[cfg(unix)]
#[test]
fn the_program_name_never_comes_from_argv0() {
    use std::os::unix::process::CommandExt as _;

    let dir = tempdir().unwrap();
    let key = ApiKeySecret::generate().unwrap();
    let text = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let hash: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let cases: [(&[&str], i32, &str); 8] = [
        (
            &["api-key", "revoke", "not-an-id"],
            2,
            "invalid value for '<ID>'",
        ),
        (
            &["api-key", "create"],
            2,
            "Usage: ie api-key create --name <NAME>",
        ),
        (&["--unknown"], 2, "Usage: ie <COMMAND>"),
        (&[], 2, "Usage: ie <COMMAND>"),
        (&["--help"], 0, "Usage: ie <COMMAND>"),
        (&["api-key", "--help"], 0, "Usage: ie api-key <COMMAND>"),
        (
            &["api-key", "create", "--help"],
            0,
            "Usage: ie api-key create",
        ),
        (&["--version"], 0, concat!("ie ", env!("CARGO_PKG_VERSION"))),
    ];
    for argv0 in [text.as_str(), hash.as_str()] {
        // Failures name the case by its position, so that no key reaches the test output.
        for (case, (args, code, shown)) in cases.iter().enumerate() {
            let output = ie_command(dir.path())
                .arg0(argv0)
                .args(*args)
                .env("IE_LOG_LEVEL", "trace")
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(*code), "case {case}");
            let printed = [output.stdout, output.stderr].concat();
            let printed = String::from_utf8(printed).unwrap();
            assert!(printed.contains(shown), "case {case}: {shown:?} missing");
            for secret in [&text, &text[40..], &hash] {
                assert!(!printed.contains(secret), "case {case}: a secret is shown");
            }
        }
    }
}

/// A key or a hash given as a whole name is a usage error (R1-N04): exit code 2 before any
/// database access, the reason without the value, and nothing on stdout or in the TRACE log.
#[test]
fn secret_shaped_names_are_refused_before_any_database_access() {
    use base64::{
        Engine as _,
        engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
    };

    let dir = tempdir().unwrap();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    decoy.set_nonblocking(true).unwrap();
    let url = format!(
        "postgres://ie:dummy-secret@{}/ie?sslmode=disable",
        decoy.local_addr().unwrap()
    );
    let key = ApiKeySecret::generate().unwrap();
    let text = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let hash = key.hash();
    let hex: String = hash
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let names = [
        text.clone(),
        hex.clone(),
        hex.to_uppercase(),
        STANDARD.encode(hash.as_bytes()),
        STANDARD_NO_PAD.encode(hash.as_bytes()),
        URL_SAFE.encode(hash.as_bytes()),
        URL_SAFE_NO_PAD.encode(hash.as_bytes()),
    ];
    // Failures name the case by its position, so that no key reaches the test output.
    for (case, name) in names.iter().enumerate() {
        let output = ie_command(dir.path())
            .args(["api-key", "create", "--name", name])
            .env("IE_DATABASE_URL", &url)
            .env("IE_LOG_LEVEL", "trace")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "case {case}");
        assert!(output.stdout.is_empty(), "case {case}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.starts_with(
                "error: invalid value for '--name <NAME>': \
                 API key name must not be an API key or a hash\n"
            ),
            "case {case}"
        );
        for shown in [text.as_str(), &text[40..], hex.as_str(), name.as_str()] {
            assert!(!stderr.contains(shown), "case {case}: a secret is shown");
        }
    }
    assert!(
        matches!(decoy.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
        "ie contacted the database"
    );
}
