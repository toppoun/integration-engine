mod common;

use std::{io, net::TcpListener, process::Output};

use common::ie_command;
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
