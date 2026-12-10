use std::{
    io::{self, Write},
    time::SystemTime,
};

use chrono::TimeZone;
use clap::Parser;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use super::*;
use crate::cli::{Cli, Command};

const ID: &str = "0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a";
const CONNECTION: &str = "0190f6a8-4b6e-7c3d-9b1a-2f3e4d5c6b7b";

fn at(seconds: i64, micros: u32) -> DateTime<Utc> {
    Utc.timestamp_opt(seconds, micros * 1_000).unwrap()
}

fn metadata(
    expires_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
) -> ApiKeyMetadata {
    ApiKeyMetadata::restore(
        ID.parse().unwrap(),
        ApiKeyName::new("CI runner 1").unwrap(),
        at(1_800_000_000, 120),
        expires_at,
        revoked_at,
    )
    .unwrap()
}

/// Accepts `limit` bytes, then fails every write like a closed pipe.
struct FailingWriter {
    written: Vec<u8>,
    limit: usize,
}

impl Write for FailingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let room = self.limit - self.written.len();
        if room == 0 {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        let n = room.min(buf.len());
        self.written.extend_from_slice(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Accepts every write, then fails to flush: the output may be complete, yet not delivered.
#[derive(Default)]
struct FlushFailingWriter {
    written: Vec<u8>,
}

impl Write for FlushFailingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
}

fn parse(args: &[&str]) -> Result<ApiKeyCommand, clap::Error> {
    let mut argv = vec!["ie", "api-key"];
    argv.extend_from_slice(args);
    match Cli::try_parse_from(argv)?.command {
        Command::ApiKey(command) => Ok(command),
        _ => panic!("not an api-key command"),
    }
}

#[test]
fn a_created_key_is_printed_last_after_its_metadata() {
    let key = ApiKeySecret::generate().unwrap();
    let metadata =
        ApiKeyMetadata::new(key.id(), ApiKeyName::new("CI runner 1").unwrap(), None).unwrap();
    let mut out = Vec::new();
    write_created(&mut out, &metadata, &key).unwrap();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert_eq!(lines[0], format!("id: {}", key.id()));
    assert_eq!(lines[1], "name: CI runner 1");
    assert_eq!(
        lines[2],
        format!(
            "created_at: {}",
            metadata
                .created_at()
                .to_rfc3339_opts(SecondsFormat::Micros, true)
        )
    );
    assert_eq!(lines[3], "expires_at: -");
    assert_eq!(
        lines[4].as_bytes(),
        [b"api_key: ".as_slice(), key.expose()].concat()
    );
    assert!(text.ends_with('\n'));
}

#[test]
fn timestamps_are_utc_microseconds_with_z() {
    assert_eq!(
        Timestamp(Some(at(1_800_000_000, 120))).to_string(),
        "2027-01-15T08:00:00.000120Z"
    );
    assert_eq!(
        Timestamp(Some(at(0, 0))).to_string(),
        "1970-01-01T00:00:00.000000Z"
    );
    assert_eq!(Timestamp(None).to_string(), "-");
}

#[test]
fn a_failed_key_write_is_reported_with_the_id_only() {
    let key = ApiKeySecret::generate().unwrap();
    let metadata =
        ApiKeyMetadata::new(key.id(), ApiKeyName::new("CI runner 1").unwrap(), None).unwrap();
    let mut full = Vec::new();
    write_created(&mut full, &metadata, &key).unwrap();
    // Fail before any output, inside the metadata, and inside the key.
    let key_start = full.len() - 1 - key.expose().len();
    for limit in [0, 10, key_start + 20] {
        let mut out = FailingWriter {
            written: Vec::new(),
            limit,
        };
        let error = write_created(&mut out, &metadata, &key).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
        assert_eq!(out.written, full[..limit]);
        let error = ApiKeyCommandError::KeyNotWritten {
            id: key.id(),
            error,
        };
        let message = format!("{error} {error:?}");
        assert!(message.contains(&key.id().to_string()), "{message}");
        assert!(message.contains("ie api-key revoke"), "{message}");
        let secret = std::str::from_utf8(&key.expose()[40..]).unwrap();
        assert!(!message.contains(secret), "{message}");
    }
}

#[test]
fn keys_are_listed_as_tab_separated_columns() {
    let mut out = Vec::new();
    let keys = [
        metadata(None, None),
        metadata(Some(at(1_800_000_100, 0)), None),
        metadata(Some(at(1_800_000_100, 0)), Some(at(1_800_000_050, 7))),
    ];
    write_keys(&mut out, &keys, at(1_800_000_100, 0)).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "{ID}\tCI runner 1\t2027-01-15T08:00:00.000120Z\t-\t-\tactive\n\
             {ID}\tCI runner 1\t2027-01-15T08:00:00.000120Z\t2027-01-15T08:01:40.000000Z\t-\texpired\n\
             {ID}\tCI runner 1\t2027-01-15T08:00:00.000120Z\t2027-01-15T08:01:40.000000Z\t\
             2027-01-15T08:00:50.000007Z\trevoked\n"
        )
    );

    let mut out = Vec::new();
    write_keys(&mut out, &[], at(0, 0)).unwrap();
    assert!(out.is_empty());
}

#[test]
fn permissions_are_listed_per_connection() {
    let mut out = Vec::new();
    let entries = [ConnectionPermissions {
        connection_id: CONNECTION.parse().unwrap(),
        permissions: [Permission::Refresh, Permission::Read].into(),
    }];
    write_permissions(&mut out, &entries).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("{CONNECTION}\tread,refresh\n")
    );

    let mut out = Vec::new();
    write_permissions(&mut out, &[]).unwrap();
    assert!(out.is_empty());
}

#[test]
fn revocations_name_the_first_revocation_time() {
    let id = ID.parse().unwrap();
    let mut out = Vec::new();
    write_revocation(&mut out, id, Revocation::Revoked(at(1_800_000_000, 1))).unwrap();
    write_revocation(
        &mut out,
        id,
        Revocation::AlreadyRevoked(at(1_800_000_000, 1)),
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "Revoked API key {ID} at 2027-01-15T08:00:00.000001Z.\n\
             API key {ID} was already revoked at 2027-01-15T08:00:00.000001Z.\n"
        )
    );
}

#[test]
fn output_failures_of_every_writer_are_returned() {
    let id = ID.parse().unwrap();
    let broken = || FailingWriter {
        written: Vec::new(),
        limit: 0,
    };
    let entries = [ConnectionPermissions {
        connection_id: CONNECTION.parse().unwrap(),
        permissions: [Permission::Read].into(),
    }];
    assert!(write_keys(&mut broken(), &[metadata(None, None)], at(0, 0)).is_err());
    assert!(write_permissions(&mut broken(), &entries).is_err());
    assert!(write_revocation(&mut broken(), id, Revocation::Revoked(at(0, 0))).is_err());
    assert!(write_line(&mut broken(), format_args!("done")).is_err());

    // Every write succeeds and only the flush fails: still a failure, after the whole output.
    let mut out = FlushFailingWriter::default();
    assert!(write_keys(&mut out, &[metadata(None, None)], at(0, 0)).is_err());
    assert!(out.written.ends_with(b"\tactive\n"));
    let mut out = FlushFailingWriter::default();
    assert!(write_permissions(&mut out, &entries).is_err());
    assert!(out.written.ends_with(b"\tread\n"));
    let mut out = FlushFailingWriter::default();
    assert!(write_revocation(&mut out, id, Revocation::Revoked(at(0, 0))).is_err());
    assert!(out.written.starts_with(b"Revoked API key "));
    let mut out = FlushFailingWriter::default();
    assert!(write_line(&mut out, format_args!("done")).is_err());
    assert_eq!(out.written, b"done\n");
}

/// Only the flush fails, after the whole key was written: the failure is reported with the
/// key's ID and the recovery, because the key may have reached the output in full, and the
/// message repeats no part of it.
#[test]
fn a_failed_flush_after_the_whole_key_is_reported_with_the_id_only() {
    let key = ApiKeySecret::generate().unwrap();
    let metadata =
        ApiKeyMetadata::new(key.id(), ApiKeyName::new("CI runner 1").unwrap(), None).unwrap();
    let mut full = Vec::new();
    write_created(&mut full, &metadata, &key).unwrap();
    let mut out = FlushFailingWriter::default();
    let error = write_created(&mut out, &metadata, &key).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(out.written, full);
    let error = ApiKeyCommandError::KeyNotWritten {
        id: key.id(),
        error,
    };
    let message = format!("{error} {error:?}");
    assert!(message.contains("some or all of it may have been written"));
    assert!(message.contains(&format!("`ie api-key revoke {}`", key.id())));
    let secret = std::str::from_utf8(&key.expose()[40..]).unwrap();
    assert!(!message.contains(secret), "{message}");
}

#[test]
fn arguments_are_parsed_into_validated_values() {
    match parse(&[
        "create",
        "--name",
        " CI  runner ",
        "--expires-at",
        "2030-01-01T09:00:00.123456+09:00",
    ])
    .unwrap()
    {
        ApiKeyCommand::Create { name, expires_at } => {
            assert_eq!(name.as_str(), " CI  runner ");
            assert_eq!(
                expires_at,
                Some(
                    Utc.with_ymd_and_hms(2030, 1, 1, 0, 0, 0).unwrap()
                        + chrono::Duration::microseconds(123_456)
                )
            );
        }
        _ => panic!("not create"),
    }
    match parse(&["create", "--name", "n"]).unwrap() {
        ApiKeyCommand::Create { expires_at, .. } => assert_eq!(expires_at, None),
        _ => panic!("not create"),
    }
    match parse(&["grant", ID, CONNECTION, "refresh", "read", "refresh"]).unwrap() {
        ApiKeyCommand::Grant {
            id,
            connection_id,
            permissions,
        } => {
            assert_eq!(id.to_string(), ID);
            assert_eq!(connection_id.to_string(), CONNECTION);
            assert_eq!(
                permissions,
                [Permission::Refresh, Permission::Read, Permission::Refresh]
            );
        }
        _ => panic!("not grant"),
    }
    assert!(matches!(
        parse(&["ungrant", ID, CONNECTION, "read"]).unwrap(),
        ApiKeyCommand::Ungrant {
            permission: Permission::Read,
            ..
        }
    ));
    for args in [&["list"][..], &["revoke", ID], &["permissions", ID]] {
        parse(args).unwrap();
    }
}

#[test]
fn invalid_arguments_are_usage_errors() {
    let long = "あ".repeat(101);
    let uppercase = ID.to_uppercase();
    let v4 = "0190f6a8-4b6e-4c3d-8b1a-2f3e4d5c6b7a";
    let cases: &[&[&str]] = &[
        &["create"],
        &["create", "--name", ""],
        &["create", "--name", "   "],
        &["create", "--name", &long],
        &["create", "--name", "a\tb"],
        &["create", "--name", "a\u{202E}b"],
        &["create", "--name", "n", "--expires-at", "2030-01-01"],
        &[
            "create",
            "--name",
            "n",
            "--expires-at",
            "2030-01-01T00:00:00.0000000001Z",
        ],
        &[
            "create",
            "--name",
            "n",
            "--expires-at",
            "2030-01-01T00:00:00.0000001Z",
        ],
        &[
            "create",
            "--name",
            "n",
            "--expires-at",
            "2016-12-31T23:59:60Z",
        ],
        &[
            "create",
            "--name",
            "n",
            "--expires-at",
            "9999-12-31T23:00:00-01:00",
        ],
        &[
            "create",
            "--name",
            "n",
            "--expires-at",
            "0000-01-01T00:59:59+01:00",
        ],
        &["create", "--name", "n", "--api-key", "x"],
        &["revoke"],
        &["revoke", &uppercase],
        &["revoke", v4],
        &["revoke", "not-a-uuid"],
        &["grant", ID, CONNECTION],
        &["grant", ID, CONNECTION, "admin"],
        &["grant", ID, CONNECTION, "READ"],
        &["grant", ID, v4, "read"],
        &["ungrant", ID, CONNECTION],
        &["ungrant", ID, CONNECTION, "read", "refresh"],
        &["permissions"],
        &["permissions", ID, CONNECTION],
        &["rotate", ID],
    ];
    for args in cases {
        let error = parse(args).map(|_| ()).unwrap_err();
        assert_eq!(error.exit_code(), 2, "{args:?}: {error}");
    }
}

#[test]
fn command_errors_carry_no_secret_material() {
    let id: ApiKeyId = ID.parse().unwrap();
    for error in [
        ApiKeyCommandError::CreatedWithError(id),
        ApiKeyCommandError::CreateOutcomeUnknown {
            id,
            at: at(1_800_000_000, 120),
        },
    ] {
        let message = error.to_string();
        assert!(message.contains(ID), "{message}");
        assert!(message.contains("is not shown"), "{message}");
    }
}

/// An unknown outcome names the time the transaction started before, so that its end can be
/// confirmed before the result is checked, and never claims that nothing was applied.
#[test]
fn unknown_outcomes_keep_the_outcome_unknown() {
    let id: ApiKeyId = ID.parse().unwrap();
    let created = ApiKeyCommandError::CreateOutcomeUnknown {
        id,
        at: at(1_800_000_000, 120),
    }
    .to_string();
    for part in [
        "whether API key 0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a was stored is unknown",
        "PostgreSQL may still be committing it, and IE cannot tell when that ends",
        "does not show 0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a, that does not mean it was not stored",
        "whenever `ie api-key list` shows it",
        "`ie api-key revoke 0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a`",
        "at 2027-01-15T08:00:00.000120Z by IE's clock",
    ] {
        assert!(created.contains(part), "{created}");
    }
    let message = ApiKeyCommandError::OutcomeUnknown {
        action: "revoke the API key",
        at: at(1_800_000_000, 120),
    }
    .to_string();
    for part in [
        "the outcome of the request to revoke the API key is unknown",
        "the current state does not show whether it was applied",
        "`ie api-key list` or `ie api-key permissions`",
        "if it is not what you need",
        "at 2027-01-15T08:00:00.000120Z by IE's clock",
    ] {
        assert!(message.contains(part), "{message}");
    }
    // Neither claims an outcome, nor that a wait or an empty activity view ends the question.
    for message in [created, message] {
        for claim in [
            "no change was applied",
            "Once no session",
            "started at or before",
        ] {
            assert!(!message.contains(claim), "{message}");
        }
    }
}

#[test]
fn rejected_writes_report_their_action() {
    let error = ApiKeyCommandError::Store {
        action: "create the API key",
        error: StoreError::CommitRejected,
    };
    assert_eq!(error.to_string(), "could not create the API key");
}

/// A random source that fails while the ID or the secret is drawn: `create` reports it, writes
/// nothing, and never reaches the database, so no key is stored. `main` exits with 1 for it,
/// as for every command error.
#[tokio::test]
async fn a_failing_random_source_creates_nothing() {
    let pool = PgPoolOptions::new().connect_lazy_with(PgConnectOptions::new_without_pgpass());
    let store = PostgresStore::new(pool.clone()).unwrap();
    for failing in [1, 2] {
        let mut out = Vec::new();
        let generate = || {
            let mut draws = 0;
            ApiKeySecret::generate_with(SystemTime::now(), |bytes| {
                draws += 1;
                bytes.fill(1);
                if draws == failing {
                    return Err(getrandom::Error::UNEXPECTED);
                }
                Ok(())
            })
        };
        let name = ApiKeyName::new("ci").unwrap();
        let error = create(&store, name, None, generate, &mut out)
            .await
            .unwrap_err();
        assert!(
            matches!(error, ApiKeyCommandError::Generate(GenerateError::Random)),
            "{error:?}"
        );
        assert_eq!(error.to_string(), "could not generate an API key");
        assert!(out.is_empty(), "draw {failing}");
    }
    assert_eq!(pool.size(), 0, "the database was reached");
}
