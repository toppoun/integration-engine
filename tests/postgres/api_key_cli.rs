//! `ie api-key` as a real binary against a real PostgreSQL: the six commands, exit codes,
//! COMMIT outcomes, output failures, and keys and hashes kept out of every output and log.

use std::process::Output;

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use integration_engine::{
    cli::{
        self,
        api_key::{ApiKeyCommand, ApiKeyCommandError},
    },
    domain::{ApiKeyId, ApiKeyName, ConnectionId, Permission},
    security::PresentedApiKey,
    storage::PostgresStore,
};

use super::*;
use crate::{
    migration::migrator,
    proxy::{CommitFault, StatementFault},
    support::{
        GATE, Gate, add_connection, blocked_by, database_url, execute, migrated, permissions, poll,
    },
};

fn api_key(dir: &Path, db: &Cluster, args: &[&str]) -> Output {
    ie_command(dir)
        .arg("api-key")
        .args(args)
        .env("IE_DATABASE_URL", db.url(PASSWORD))
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Checks a failed command: its exit code, nothing on stdout, and `fragment` in its error.
fn assert_failed(output: &Output, code: i32, fragment: &str) {
    let error = stderr(output);
    assert_eq!(output.status.code(), Some(code), "{error}");
    assert!(output.stdout.is_empty(), "{error}");
    assert!(error.contains(fragment), "{fragment:?} not in {error}");
}

/// A created key's output: `(id, key)` after checking the five lines.
fn created(output: &Output) -> (ApiKeyId, String) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert!(output.stderr.is_empty(), "{}", stderr(output));
    let text = stdout(output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5);
    let id: ApiKeyId = lines[0].strip_prefix("id: ").unwrap().parse().unwrap();
    assert!(lines[1].starts_with("name: "));
    let created_at = lines[2].strip_prefix("created_at: ").unwrap();
    assert_rfc3339_micros(created_at);
    assert!(lines[3].starts_with("expires_at: "));
    let key = lines[4].strip_prefix("api_key: ").unwrap();
    assert_eq!(PresentedApiKey::parse(key.as_bytes()).unwrap().id(), id);
    (id, key.to_owned())
}

fn assert_rfc3339_micros(text: &str) {
    assert_eq!(text.len(), 27, "{text}");
    assert!(text.ends_with('Z') && text.as_bytes()[19] == b'.', "{text}");
    chrono::DateTime::parse_from_rfc3339(text).unwrap();
}

/// The key ID an error names.
fn named_id(output: &Output) -> ApiKeyId {
    let error = stderr(output);
    let start = error.find("API key ").unwrap() + "API key ".len();
    error[start..start + 36].parse().unwrap()
}

async fn store(db: &Cluster) -> PostgresStore {
    PostgresStore::new(storage::connect(&db.config(PASSWORD), 2).await.unwrap()).unwrap()
}

#[tokio::test]
async fn the_commands_manage_keys_and_permissions() {
    if reexec_without_pg_environment("api_key_cli::the_commands_manage_keys_and_permissions") {
        return;
    }
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let store = store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| api_key(dir.path(), &db, args);

    let output = run(&["create", "--name", "CI runner"]);
    let (id, key) = created(&output);
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!((lines[1], lines[3]), ("name: CI runner", "expires_at: -"));
    // The printed key authenticates, and the new key holds no permission.
    let subject = store
        .authenticate(&PresentedApiKey::parse(key.as_bytes()).unwrap())
        .await
        .unwrap();
    assert_eq!(subject.id(), id);
    assert!(store.authorize_read(&subject, connection).await.is_err());
    let output = run(&["permissions", &id.to_string()]);
    assert_eq!(
        (output.status.code(), stdout(&output)),
        (Some(0), String::new())
    );

    let output = run(&[
        "create",
        "--name",
        " 予備 ",
        "--expires-at",
        "2099-01-01T09:00:00.5+09:00",
    ]);
    let (spare, _) = created(&output);
    assert_eq!(
        stdout(&output).lines().nth(3),
        Some("expires_at: 2099-01-01T00:00:00.500000Z")
    );

    let output = run(&["list"]);
    assert_eq!(output.status.code(), Some(0));
    let listed = stdout(&output);
    let rows: Vec<Vec<&str>> = listed.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][0], id.to_string());
    assert_eq!(rows[0][1], "CI runner");
    assert_rfc3339_micros(rows[0][2]);
    assert_eq!(&rows[0][3..], ["-", "-", "active"]);
    assert_eq!(rows[1][0], spare.to_string());
    assert_eq!(rows[1][1], " 予備 ");
    assert_eq!(
        &rows[1][3..],
        ["2099-01-01T00:00:00.500000Z", "-", "active"]
    );
    assert!(!listed.contains(&key[40..]));

    let (id_text, conn_text) = (id.to_string(), connection.to_string());
    let output = run(&["grant", &id_text, &conn_text, "refresh", "read", "refresh"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        format!("Granted read,refresh on connection {conn_text} to API key {id_text}.\n")
    );
    let output = run(&["grant", &id_text, &conn_text, "read"]);
    assert_eq!(output.status.code(), Some(0));
    let output = run(&["permissions", &id_text]);
    assert_eq!(stdout(&output), format!("{conn_text}\tread,refresh\n"));
    store.authorize_read(&subject, connection).await.unwrap();

    let output = run(&["ungrant", &id_text, &conn_text, "refresh"]);
    assert_eq!(
        stdout(&output),
        format!("Removed refresh on connection {conn_text} from API key {id_text}.\n")
    );
    let output = run(&["ungrant", &id_text, &conn_text, "refresh"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!("API key {id_text} did not hold refresh on connection {conn_text}.\n")
    );
    assert_eq!(
        stdout(&run(&["permissions", &id_text])),
        format!("{conn_text}\tread\n")
    );

    let output = run(&["revoke", &id_text]);
    assert_eq!(output.status.code(), Some(0));
    let revoked = stdout(&output);
    let at = revoked
        .strip_prefix(&format!("Revoked API key {id_text} at "))
        .and_then(|rest| rest.strip_suffix(".\n"))
        .unwrap()
        .to_owned();
    assert_rfc3339_micros(&at);
    let output = run(&["revoke", &id_text]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!("API key {id_text} was already revoked at {at}.\n")
    );
    let listed = stdout(&run(&["list"]));
    assert!(listed.starts_with(&format!("{id_text}\tCI runner\t")));
    assert!(
        listed
            .lines()
            .next()
            .unwrap()
            .ends_with(&format!("\t-\t{at}\trevoked"))
    );
    // A revoked key keeps its permissions for inspection and loses them on request.
    assert_eq!(
        stdout(&run(&["permissions", &id_text])),
        format!("{conn_text}\tread\n")
    );
    assert_failed(
        &run(&["grant", &id_text, &conn_text, "refresh"]),
        1,
        "ie: could not grant the permissions: the API key is revoked or expired",
    );
    assert_eq!(
        run(&["ungrant", &id_text, &conn_text, "read"])
            .status
            .code(),
        Some(0)
    );

    // Unknown keys and connections.
    let unknown = ConnectionId::generate().to_string();
    for args in [
        vec!["revoke", &unknown],
        vec!["grant", &unknown, &conn_text, "read"],
        vec!["ungrant", &unknown, &conn_text, "read"],
        vec!["permissions", &unknown],
    ] {
        assert_failed(&run(&args), 1, "the API key does not exist");
    }
    let spare_text = spare.to_string();
    for args in [
        vec!["grant", &spare_text, &unknown, "read"],
        vec!["ungrant", &spare_text, &unknown, "read"],
    ] {
        assert_failed(&run(&args), 1, "the connection does not exist");
    }

    // The expiry must be later than the creation time, which only the run knows.
    assert_failed(
        &run(&[
            "create",
            "--name",
            "late",
            "--expires-at",
            "2000-01-01T00:00:00Z",
        ]),
        1,
        "invalid API key: expires_at must be later than created_at",
    );
    assert_eq!(stdout(&run(&["list"])).lines().count(), 2);
}

#[test]
fn usage_errors_exit_with_2_before_any_database_access() {
    let dir = tempdir().unwrap();
    let id = "0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a";
    let long = "名".repeat(101);
    for args in [
        vec!["create"],
        vec!["create", "--name", ""],
        vec!["create", "--name", " \u{3000} "],
        vec!["create", "--name", &long],
        vec!["create", "--name", "a\u{7}b"],
        vec!["create", "--name", "a\u{2067}b"],
        vec!["create", "--name", "n", "--expires-at", "tomorrow"],
        vec![
            "create",
            "--name",
            "n",
            "--expires-at",
            "2030-01-01T00:00:00.1234567890Z",
        ],
        vec![
            "create",
            "--name",
            "n",
            "--expires-at",
            "2030-01-01T00:00:00.1234567Z",
        ],
        vec![
            "create",
            "--name",
            "n",
            "--expires-at",
            "2016-12-31T23:59:60Z",
        ],
        vec![
            "create",
            "--name",
            "n",
            "--expires-at",
            "9999-12-31T23:00:00-01:00",
        ],
        vec![
            "create",
            "--name",
            "n",
            "--expires-at",
            "0000-01-01T00:59:59+01:00",
        ],
        vec!["create", "--name", "n", "--api-key", "ie_x"],
        vec!["revoke", "0190F6A8-4B6E-7C3D-8B1A-2F3E4D5C6B7A"],
        vec!["revoke", "0190f6a84b6e7c3d8b1a2f3e4d5c6b7a"],
        vec!["revoke", "0190f6a8-4b6e-4c3d-8b1a-2f3e4d5c6b7a"],
        vec!["grant", id, id],
        vec!["grant", id, id, "write"],
        vec!["ungrant", id, id, "read", "refresh"],
        vec!["permissions"],
        vec!["rotate", id],
    ] {
        // No database is configured: a usage error must not need one.
        let output = ie_command(dir.path())
            .arg("api-key")
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    let output = ie_command(dir.path())
        .args(["api-key", "--help"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    for command in [
        "create",
        "list",
        "revoke",
        "grant",
        "ungrant",
        "permissions",
    ] {
        assert!(stdout(&output).contains(command), "{command}");
    }
}

/// With a working database, names that are a key or a hash as a whole are refused before it is
/// used (R1-N04): nothing is stored under them, and a plain name still creates a key.
#[tokio::test]
async fn secret_shaped_names_are_never_stored() {
    if reexec_without_pg_environment("api_key_cli::secret_shaped_names_are_never_stored") {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let key = crate::support::issue(&store, "existing", None).await;
    let text = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let hash = key.hash();
    let hex: String = hash
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let dir = tempdir().unwrap();
    for (case, name) in [
        text.clone(),
        hex.clone(),
        STANDARD.encode(hash.as_bytes()),
        URL_SAFE_NO_PAD.encode(hash.as_bytes()),
    ]
    .iter()
    .enumerate()
    {
        let output = api_key(dir.path(), &db, &["create", "--name", name]);
        assert_eq!(output.status.code(), Some(2), "case {case}");
        assert!(output.stdout.is_empty(), "case {case}");
        assert!(!stderr(&output).contains(name.as_str()), "case {case}");
    }
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM api_keys")
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(stored, 1);
    let output = api_key(dir.path(), &db, &["create", "--name", "CI runner 1"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let listed = stdout(&api_key(dir.path(), &db, &["list"]));
    assert_eq!(listed.lines().count(), 2);
    assert!(!listed.contains(&hex) && !listed.contains(&text[40..]));
}

/// A stored time outside the years RFC 3339 shows in UTC, each on its own, and an expiry not
/// later than the creation fail every command that reads the key with exit code 1, nothing on
/// stdout, and no key or hash in the message (P3-06). `permissions` checks the times too and
/// prints none of the key's permissions (R2-N04); with sound times again, it lists them.
#[tokio::test]
async fn stored_times_out_of_range_fail_the_commands_safely() {
    if reexec_without_pg_environment(
        "api_key_cli::stored_times_out_of_range_fail_the_commands_safely",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = crate::support::issue(&store, "client", None).await;
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Permission::Read]))
        .await
        .unwrap();
    let text = std::str::from_utf8(key.expose()).unwrap().to_owned();
    let hex: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let (id, conn) = (key.id().to_string(), connection.to_string());
    let dir = tempdir().unwrap();
    execute(
        &admin,
        "ALTER TABLE api_keys DROP CONSTRAINT api_keys_check",
    )
    .await;
    for (times, reason) in [
        (
            "created_at = '10000-01-01 00:00:00+00'",
            "is outside the years 0000 to 9999",
        ),
        (
            "created_at = '0002-12-31 23:59:59+00 BC'",
            "is outside the years 0000 to 9999",
        ),
        (
            "expires_at = '10000-01-01 00:00:00+00'",
            "is outside the years 0000 to 9999",
        ),
        (
            "revoked_at = '10000-01-01 00:00:00+00'",
            "is outside the years 0000 to 9999",
        ),
        (
            "revoked_at = '0002-12-31 23:59:59+00 BC'",
            "is outside the years 0000 to 9999",
        ),
        (
            "expires_at = created_at",
            "expires_at must be later than created_at",
        ),
    ] {
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET {times} WHERE api_key_id = '{id}'"
            )),
        )
        .await;
        for args in [
            vec!["list"],
            vec!["revoke", &id],
            vec!["grant", &id, &conn, "refresh"],
            vec!["ungrant", &id, &conn, "read"],
            vec!["permissions", &id],
        ] {
            let output = api_key(dir.path(), &db, &args);
            let error = stderr(&output);
            assert_eq!(output.status.code(), Some(1), "{times}: {args:?}: {error}");
            assert!(output.stdout.is_empty(), "{times}: {args:?}");
            assert!(error.contains(reason), "{times}: {args:?}: {error}");
            assert!(!error.contains(&text[40..]) && !error.contains(&hex));
        }
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "UPDATE api_keys SET created_at = now() - interval '1 day', expires_at = NULL, \
                 revoked_at = NULL WHERE api_key_id = '{id}'"
            )),
        )
        .await;
        let output = api_key(dir.path(), &db, &["permissions", &id]);
        assert_eq!(stdout(&output), format!("{conn}\tread\n"), "{times}");
    }
}

/// The commands check the connection and the migration history like `doctor`, apply nothing,
/// and print nothing on stdout when they refuse.
#[tokio::test]
async fn the_commands_refuse_a_database_they_cannot_use() {
    if reexec_without_pg_environment("api_key_cli::the_commands_refuse_a_database_they_cannot_use")
    {
        return;
    }
    let mut db = Cluster::start_new();
    let dir = tempdir().unwrap();
    let run = |db: &Cluster, args: &[&str]| api_key(dir.path(), db, args);

    // No history, then the Phase 2 history without 0004 and 0005.
    assert_failed(&run(&db, &["list"]), 1, "migration history check failed");
    storage::migration::migrate(
        &db.config(PASSWORD),
        &migrator(
            storage::migration::embedded()
                .iter()
                .take(3)
                .cloned()
                .collect(),
        ),
    )
    .await
    .unwrap();
    for args in [&["list"][..], &["create", "--name", "n"]] {
        assert_failed(&run(&db, args), 1, "migration history check failed");
    }
    let admin = crate::support::admin_pool(&db).await;
    assert_eq!(
        crate::support::scalar_i64(&admin, "SELECT count(*) FROM _sqlx_migrations").await,
        3
    );
    admin.close().await;

    migrate_with_cli(&db);
    db.stop();
    for args in [&["list"][..], &["create", "--name", "n"]] {
        let output = run(&db, args);
        assert_failed(&output, 1, "could not open the PostgreSQL connection pool");
        assert!(!stderr(&output).contains(PASSWORD));
        assert!(!stderr(&output).contains("postgres://"));
    }
}

/// When the COMMIT of `create` is not confirmed, the key is not printed. The error names the
/// key's ID and how to recover; the ID then finds the key, if stored, to revoke it.
#[tokio::test]
async fn create_never_prints_a_key_whose_commit_is_not_confirmed() {
    if reexec_without_pg_environment(
        "api_key_cli::create_never_prints_a_key_whose_commit_is_not_confirmed",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, _admin) = migrated(&db).await;
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| api_key(dir.path(), &db, args);

    db.proxy.inject_commit_fault(CommitFault::Close);
    let output = run(&["create", "--name", "unknown outcome"]);
    assert_failed(&output, 1, "is unknown, so the key is not shown");
    assert!(stderr(&output).contains("ie api-key list"));
    assert!(!db.proxy.commit_fault_pending());
    let id = named_id(&output);
    // It was in fact stored. The recovery: find it by ID and revoke it.
    let keys = store.list_api_keys().await.unwrap();
    assert!(keys.iter().any(|key| key.id() == id));
    assert_eq!(run(&["revoke", &id.to_string()]).status.code(), Some(0));

    db.proxy.inject_commit_fault(CommitFault::Error);
    let output = run(&["create", "--name", "applied with error"]);
    assert_failed(&output, 1, "was stored, but COMMIT returned an error");
    assert!(stderr(&output).contains("ie api-key revoke"));
    let id = named_id(&output);
    assert!(
        store
            .list_api_keys()
            .await
            .unwrap()
            .iter()
            .any(|k| k.id() == id)
    );

    db.proxy
        .inject_statement_fault("COMMIT", StatementFault::Rollback);
    let before = store.list_api_keys().await.unwrap().len();
    assert_failed(
        &run(&["create", "--name", "rejected"]),
        1,
        "could not create the API key: PostgreSQL rejected COMMIT; no change was applied",
    );
    assert_eq!(store.list_api_keys().await.unwrap().len(), before);

    // Other writes report what is known about their COMMIT.
    let key = crate::support::issue(&store, "target", None).await;
    db.proxy.inject_commit_fault(CommitFault::Close);
    assert_failed(
        &run(&["revoke", &key.id().to_string()]),
        1,
        "the outcome of the request to revoke the API key is unknown",
    );
}

/// Accepts every write, then fails to flush.
#[derive(Default)]
struct FlushFailingWriter(Vec<u8>);

impl io::Write for FlushFailingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
}

/// The commands against a real database with an output whose flush alone fails. Each reports
/// the failure (exit 1 in `main`) after its change: `create` names the stored key and its
/// recovery, never the key, though the whole key reached the output.
#[tokio::test]
async fn a_failed_flush_is_reported_after_the_change() {
    if reexec_without_pg_environment("api_key_cli::a_failed_flush_is_reported_after_the_change") {
        return;
    }
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let store = store(&db).await;
    let connection = add_connection(&store, "Personal").await;

    let mut out = FlushFailingWriter::default();
    let create = ApiKeyCommand::Create {
        name: ApiKeyName::new("flushed").unwrap(),
        expires_at: None,
    };
    let error = cli::api_key::run(&store, create, &mut out)
        .await
        .unwrap_err();
    let ApiKeyCommandError::KeyNotWritten { id, .. } = error else {
        panic!("{error:?}");
    };
    let printed = String::from_utf8(out.0).unwrap();
    let key = printed
        .lines()
        .last()
        .unwrap()
        .strip_prefix("api_key: ")
        .unwrap();
    assert_eq!(PresentedApiKey::parse(key.as_bytes()).unwrap().id(), id);
    let message = format!("{error} {error:?}");
    assert!(message.contains(&format!("`ie api-key revoke {id}`")));
    assert!(message.contains("some or all of it may have been written"));
    assert!(!message.contains(&key[40..]), "the error shows the key");
    let keys = store.list_api_keys().await.unwrap();
    assert!(keys.iter().any(|stored| stored.id() == id), "not stored");

    let grant = ApiKeyCommand::Grant {
        id,
        connection_id: connection,
        permissions: vec![Permission::Read],
    };
    let error = cli::api_key::run(&store, grant, &mut FlushFailingWriter::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ApiKeyCommandError::ResultNotWritten(_)),
        "{error:?}"
    );
    assert_eq!(store.list_api_key_permissions(id).await.unwrap().len(), 1);

    let revoke = ApiKeyCommand::Revoke { id };
    let error = cli::api_key::run(&store, revoke, &mut FlushFailingWriter::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ApiKeyCommandError::ResultNotWritten(_)),
        "{error:?}"
    );
    let keys = store.list_api_keys().await.unwrap();
    assert!(
        keys.iter()
            .any(|stored| stored.id() == id && stored.revoked_at().is_some())
    );

    for command in [ApiKeyCommand::List, ApiKeyCommand::Permissions { id }] {
        let error = cli::api_key::run(&store, command, &mut FlushFailingWriter::default())
            .await
            .unwrap_err();
        assert!(matches!(error, ApiKeyCommandError::Output(_)), "{error:?}");
    }
}

/// The latest expiry RFC 3339 shows in UTC, given with an offset: `create` and `list` print it
/// as RFC 3339 in UTC, and the printed times parse back as RFC 3339.
#[test]
fn the_latest_expiry_is_printed_as_rfc3339() {
    if reexec_without_pg_environment("api_key_cli::the_latest_expiry_is_printed_as_rfc3339") {
        return;
    }
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| api_key(dir.path(), &db, args);
    let output = run(&[
        "create",
        "--name",
        "long-lived",
        "--expires-at",
        "9999-12-31T22:59:59.999999-01:00",
    ]);
    let (id, _) = created(&output);
    let text = stdout(&output);
    assert!(
        text.contains("\nexpires_at: 9999-12-31T23:59:59.999999Z\n"),
        "{}",
        text.lines().take(4).collect::<Vec<_>>().join("\n")
    );
    let list = run(&["list"]);
    assert_eq!(list.status.code(), Some(0), "{}", stderr(&list));
    let line = stdout(&list)
        .lines()
        .find(|line| line.starts_with(&id.to_string()))
        .unwrap()
        .to_owned();
    let columns: Vec<&str> = line.split('\t').collect();
    assert_eq!(columns[3], "9999-12-31T23:59:59.999999Z");
    assert_rfc3339_micros(columns[2]);
    assert_rfc3339_micros(columns[3]);
    assert_eq!(columns[4..], ["-", "active"]);
}

/// Deferred until COMMIT, this waits at the gate: PostgreSQL holds the transaction open inside
/// COMMIT, before it is committed, until the gate opens.
fn gated_commit(table: &str) -> String {
    format!(
        "CREATE OR REPLACE FUNCTION wait_for_commit_gate() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN PERFORM pg_advisory_xact_lock_shared({GATE}); RETURN NULL; END $$; \
         CREATE CONSTRAINT TRIGGER gated_commit AFTER INSERT ON {table} \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION wait_for_commit_gate()"
    )
}

/// The backend still inside COMMIT, waiting at the gate, read from the lock table: unlike
/// `pg_stat_activity`, it does not depend on activity tracking. This is the test's own evidence
/// that the outcome is still open; an operator has nothing like it.
async fn committing(admin: &sqlx::PgPool) -> i32 {
    poll("a backend waiting at the commit gate", || async {
        sqlx::query_scalar(
            "SELECT pid FROM pg_locks \
             WHERE locktype = 'advisory' AND objid::bigint = $1 AND NOT granted",
        )
        .bind(GATE)
        .fetch_optional(admin)
        .await
        .unwrap()
    })
    .await
}

/// Sessions of `role` whose transaction started at or before `at`, as `pg_stat_activity` shows
/// them to the session asking. R1 documented this, run as IE's role, as proof that a COMMIT of
/// unknown outcome had ended; it is an aid to an investigation only (P3-03).
async fn old_transactions(pool: &sqlx::PgPool, role: &str, at: &str) -> Vec<i32> {
    sqlx::query_scalar(
        "SELECT pid FROM pg_stat_activity \
         WHERE usename = $1 AND datname = current_database() AND xact_start <= $2::timestamptz",
    )
    .bind(role)
    .bind(at)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The time an unknown outcome reports, by IE's clock.
fn reported_time(output: &Output) -> String {
    let error = stderr(output);
    let marker = "The outcome became unknown at ";
    let start = error.find(marker).unwrap() + marker.len();
    let at = error[start..start + 27].to_owned();
    assert_rfc3339_micros(&at);
    assert!(error[start + 27..].starts_with(" by IE's clock"), "{error}");
    at
}

/// COMMIT reaches PostgreSQL, which is still committing when the CLI loses its connection, so
/// the outcome is unknown. While the COMMIT waits at the gate, nothing an operator can look at
/// settles it: `list` does not show the key, `revoke` does not find it, and the activity view
/// finds no old transaction when the committing session does not track its activity, when the
/// view is read by another role, or when IE's clock is behind PostgreSQL's. Each is checked
/// while the lock table shows the COMMIT still waiting. Then the key is stored after all, and
/// the documented step for a listed key, revoking it, works.
#[tokio::test]
async fn an_unknown_create_stays_unknown_whatever_can_be_seen() {
    if reexec_without_pg_environment(
        "api_key_cli::an_unknown_create_stays_unknown_whatever_can_be_seen",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (_store, admin) = migrated(&db).await;
    execute(&admin, sqlx::AssertSqlSafe(gated_commit("api_keys"))).await;
    // A role that is neither IE's nor allowed to read other roles' activity.
    execute(
        &admin,
        "CREATE ROLE ie_observer LOGIN PASSWORD 'phase3-observer-password'",
    )
    .await;
    let observer = sqlx::PgPool::connect(&database_url(
        &db,
        "ie_observer",
        "phase3-observer-password",
        "postgres",
    ))
    .await
    .unwrap();
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| api_key(dir.path(), &db, args);
    let listed = |output: &Output, id: &str| {
        assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
        stdout(output)
            .lines()
            .find(|line| line.starts_with(id))
            .map(|line| line.rsplit('\t').next().unwrap().to_owned())
    };

    for tracking in [true, false] {
        // New sessions of IE's role, the CLI's among them, start with this setting.
        let setting = if tracking { "on" } else { "off" };
        execute(
            &admin,
            sqlx::AssertSqlSafe(format!(
                "ALTER ROLE ie_test SET track_activities = {setting}"
            )),
        )
        .await;
        let gate = Gate::close(&db, GATE).await;
        db.proxy
            .inject_statement_fault("COMMIT", StatementFault::CloseAfter);
        let output = run(&["create", "--name", "pending"]);
        assert!(!db.proxy.statement_fault_pending());
        assert_failed(&output, 1, "was stored is unknown, so the key is not shown");
        let id = named_id(&output).to_string();
        let error = stderr(&output);
        assert!(
            error.contains(&format!(
                "if `ie api-key list` does not show {id}, that does not mean it was not stored"
            )),
            "{error}"
        );
        let at = reported_time(&output);

        let backend = committing(&admin).await;
        assert_eq!(listed(&run(&["list"]), &id), None, "tracking {setting}");
        assert_failed(&run(&["revoke", &id]), 1, "could not revoke the API key");
        let seen = old_transactions(&admin, "ie_test", &at).await;
        if tracking {
            // Tracked, read by IE's role, on one clock: the view shows the committing session.
            assert_eq!(seen, [backend]);
            // Read by another role, the session's transaction start is hidden.
            assert!(old_transactions(&observer, "ie_test", &at).await.is_empty());
            // IE's clock an hour behind PostgreSQL's: the reported time precedes the start.
            let behind =
                chrono::DateTime::parse_from_rfc3339(&at).unwrap() - chrono::Duration::hours(1);
            let behind = behind
                .to_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Micros, true);
            assert!(
                old_transactions(&admin, "ie_test", &behind)
                    .await
                    .is_empty()
            );
        } else {
            // The committing session does not report when its transaction started.
            assert!(seen.is_empty(), "{seen:?}");
        }
        // All of that while the COMMIT was still waiting: the outcome stayed open.
        assert_eq!(committing(&admin).await, backend, "tracking {setting}");

        gate.open().await;
        poll("the key, stored after all", || async {
            listed(&run(&["list"]), &id).filter(|state| state == "active")
        })
        .await;
        assert_eq!(run(&["revoke", &id]).status.code(), Some(0));
        assert_eq!(listed(&run(&["list"]), &id).as_deref(), Some("revoked"));
    }
    observer.close().await;
}

/// A grant whose outcome is unknown is still waiting inside COMMIT. The current state does not
/// show it, and running the same grant again waits on the key's row lock until the first one
/// has ended (management writes lock the key row first): the rerun cannot finish before it, and
/// the first cannot land after it. Then the permission is in place.
#[tokio::test]
async fn a_rerun_waits_for_an_unknown_change_to_the_same_key() {
    if reexec_without_pg_environment(
        "api_key_cli::a_rerun_waits_for_an_unknown_change_to_the_same_key",
    ) {
        return;
    }
    let db = Cluster::start_new();
    let (store, admin) = migrated(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = crate::support::issue(&store, "client", None).await;
    let (id, conn) = (key.id().to_string(), connection.to_string());
    execute(
        &admin,
        sqlx::AssertSqlSafe(gated_commit("api_key_permissions")),
    )
    .await;
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| api_key(dir.path(), &db, args);

    let gate = Gate::close(&db, GATE).await;
    db.proxy
        .inject_statement_fault("COMMIT", StatementFault::CloseAfter);
    let output = run(&["grant", &id, &conn, "read"]);
    assert!(!db.proxy.statement_fault_pending());
    assert_failed(
        &output,
        1,
        "the outcome of the request to grant the permissions is unknown",
    );
    reported_time(&output);
    let first = committing(&admin).await;
    let shown = run(&["permissions", &id]);
    assert_eq!(
        (shown.status.code(), stdout(&shown)),
        (Some(0), String::new())
    );

    let mut rerun = ie_command(dir.path())
        .arg("api-key")
        .args(["grant", &id, &conn, "read"])
        .env("IE_DATABASE_URL", db.url(PASSWORD))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (_, statement) = blocked_by(&admin, first).await;
    assert!(statement.contains("FOR UPDATE"), "{statement}");
    assert!(rerun.try_wait().unwrap().is_none());

    gate.open().await;
    let output = rerun.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let shown = run(&["permissions", &id]);
    assert_eq!(stdout(&shown), format!("{conn}\tread\n"));
}

/// stdout is a pipe whose reader is gone. Each command reports the failure with exit code 1;
/// a change the command made stays made, and `create` names the key to revoke.
#[tokio::test]
async fn output_failures_are_reported_after_the_change() {
    if reexec_without_pg_environment("api_key_cli::output_failures_are_reported_after_the_change") {
        return;
    }
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let store = store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let key = crate::support::issue(&store, "existing", None).await;
    let (id, conn) = (key.id().to_string(), connection.to_string());
    let dir = tempdir().unwrap();
    let broken = |args: &[&str]| {
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        let output = ie_command(dir.path())
            .arg("api-key")
            .args(args)
            .env("IE_DATABASE_URL", db.url(PASSWORD))
            .stdout(writer)
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        (output.status.code(), stderr(&output))
    };

    let (code, error) = broken(&["create", "--name", "lost"]);
    assert_eq!(code, Some(1), "{error}");
    assert!(
        error.contains("was created, but writing it to standard output failed"),
        "{error}"
    );
    assert!(
        error.contains("some or all of it may have been written"),
        "{error}"
    );
    let start = error.find("API key ").unwrap() + "API key ".len();
    let lost: ApiKeyId = error[start..start + 36].parse().unwrap();
    assert!(
        store
            .list_api_keys()
            .await
            .unwrap()
            .iter()
            .any(|k| k.id() == lost)
    );
    assert!(
        error.contains(&format!("ie api-key revoke {lost}")),
        "{error}"
    );

    // `permissions` writes nothing for a key without permissions, so give it one.
    store
        .grant_api_key_permissions(key.id(), connection, &permissions(&[Permission::Refresh]))
        .await
        .unwrap();
    for args in [&["list"][..], &["permissions", &id]] {
        let (code, error) = broken(args);
        assert_eq!(code, Some(1), "{args:?}");
        assert!(
            error.contains("could not write to standard output"),
            "{error}"
        );
    }
    let applied = "the change was applied, but writing the result to standard output failed";
    let (code, error) = broken(&["grant", &id, &conn, "read"]);
    assert_eq!((code, error.contains(applied)), (Some(1), true), "{error}");
    for permission in ["read", "refresh"] {
        let (code, error) = broken(&["ungrant", &id, &conn, permission]);
        assert_eq!((code, error.contains(applied)), (Some(1), true), "{error}");
    }
    assert_eq!(store.list_api_key_permissions(key.id()).await, Ok(vec![]));
    let (code, error) = broken(&["revoke", &id]);
    assert_eq!((code, error.contains(applied)), (Some(1), true), "{error}");
    let keys = store.list_api_keys().await.unwrap();
    assert!(
        keys.iter()
            .find(|k| k.id() == key.id())
            .unwrap()
            .revoked_at()
            .is_some()
    );
    store
        .grant_api_key_permissions(lost, connection, &permissions(&[Permission::Read]))
        .await
        .unwrap();
}

/// Every command, successful or not, with logs at TRACE: the key appears only in the output of
/// its `create`, and its hash in no form anywhere.
#[tokio::test]
async fn keys_and_hashes_stay_out_of_every_output_and_log() {
    if reexec_without_pg_environment(
        "api_key_cli::keys_and_hashes_stay_out_of_every_output_and_log",
    ) {
        return;
    }
    let db = Cluster::start_new();
    migrate_with_cli(&db);
    let store = store(&db).await;
    let connection = add_connection(&store, "Personal").await;
    let admin = crate::support::admin_pool(&db).await;
    let dir = tempdir().unwrap();
    let run = |args: &[&str]| {
        ie_command(dir.path())
            .arg("api-key")
            .args(args)
            .env("IE_DATABASE_URL", db.url(PASSWORD))
            .env("IE_LOG_LEVEL", "trace")
            .output()
            .unwrap()
    };
    let create = run(&["create", "--name", "traced"]);
    let (id, key) = created(&create);
    let hash: Vec<u8> = sqlx::query_scalar("SELECT key_hash FROM api_keys WHERE api_key_id = $1")
        .bind(id.as_uuid())
        .fetch_one(&admin)
        .await
        .unwrap();
    let mut forbidden = vec![
        key[40..].to_owned(),
        hash.iter().map(|byte| format!("{byte:02x}")).collect(),
        hash.iter().map(|byte| format!("{byte:02X}")).collect(),
    ];
    for engine in [&STANDARD, &URL_SAFE_NO_PAD] {
        let mut buffer = [0; 64];
        let written = engine.encode_slice(&hash, &mut buffer).unwrap();
        forbidden.push(String::from_utf8(buffer[..written].to_vec()).unwrap());
    }

    let (id, conn) = (id.to_string(), connection.to_string());
    db.proxy.inject_commit_fault(CommitFault::Error);
    let outputs = [
        run(&["create", "--name", "with error"]),
        run(&["list"]),
        run(&["grant", &id, &conn, "read", "refresh"]),
        run(&["permissions", &id]),
        run(&["ungrant", &id, &conn, "refresh"]),
        run(&["revoke", &id]),
        run(&["revoke", &id]),
        run(&["grant", &id, &conn, "read"]),
        run(&["permissions", &ConnectionId::generate().to_string()]),
    ];
    for (index, output) in outputs.iter().enumerate() {
        let text = format!("{}{}", stdout(output), stderr(output));
        for value in &forbidden {
            assert!(
                !text.contains(value.as_str()),
                "output {index} leaks a secret"
            );
        }
        assert!(
            !text.contains(PASSWORD),
            "output {index} leaks the password"
        );
    }
    // The creating command's own diagnostics carry neither.
    let error = stderr(&create);
    for value in &forbidden {
        assert!(!error.contains(value.as_str()));
    }
}
