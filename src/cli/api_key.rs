//! `ie api-key`: local management of API keys and their permissions.
//!
//! The commands connect to PostgreSQL directly and need no API key: the OS and database access
//! rights protect them. Results go to standard output as text, diagnostics to standard error.
//! Every write to standard output is checked, and a failure is reported with exit code 1.
//!
//! The key itself is printed once, by `create`, and only after its COMMIT is confirmed. If the
//! outcome of the COMMIT is not confirmed, or printing fails, the error names the key's public
//! ID so that the key can be checked and revoked.

use std::{collections::BTreeSet, io};

use chrono::{DateTime, SecondsFormat, Utc};
use clap::Subcommand;
use thiserror::Error;

use crate::{
    domain::{
        ApiKeyId, ApiKeyMetadata, ApiKeyName, ConnectionId, ConnectionPermissions, DomainError,
        Permission, time,
    },
    security::{ApiKeySecret, GenerateError},
    storage::{PostgresStore, Revocation, StoreError},
};

#[derive(Subcommand)]
pub enum ApiKeyCommand {
    /// Issue a new API key without permissions and print it once.
    Create {
        /// What the key is for. 1 to 100 characters; need not be unique.
        #[arg(long, value_parser = parse_name)]
        name: ApiKeyName,
        /// When the key stops working, as an RFC 3339 date and time. Default: never.
        #[arg(long, value_parser = parse_expires_at)]
        expires_at: Option<DateTime<Utc>>,
    },
    /// List every API key with its state. Never prints keys or hashes.
    List,
    /// Revoke an API key. Revoking a revoked key changes nothing.
    Revoke {
        /// The API key ID.
        id: ApiKeyId,
    },
    /// Grant permissions on a connection to an active API key.
    Grant {
        /// The API key ID.
        id: ApiKeyId,
        /// The connection ID.
        connection_id: ConnectionId,
        /// `read` or `refresh`, one or more.
        #[arg(required = true)]
        permissions: Vec<Permission>,
    },
    /// Remove one permission on a connection from an API key.
    Ungrant {
        /// The API key ID.
        id: ApiKeyId,
        /// The connection ID.
        connection_id: ConnectionId,
        /// `read` or `refresh`.
        permission: Permission,
    },
    /// List the permissions of an API key, one connection per line.
    Permissions {
        /// The API key ID.
        id: ApiKeyId,
    },
}

/// The name is checked as clap lends it, and copied only once accepted (R2-N03). clap itself
/// keeps a copy of a rejected value in its error, which IE does not print.
fn parse_name(name: &str) -> Result<ApiKeyName, DomainError> {
    ApiKeyName::new(name)
}

/// The expiry must be printable as RFC 3339 in UTC, as `create` and `list` print it.
fn parse_expires_at(text: &str) -> Result<DateTime<Utc>, DomainError> {
    time::parse_rfc3339_utc("expires_at", text)
        .and_then(|expires_at| time::check_rfc3339_utc("expires_at", expires_at))
}

/// Failures of `ie api-key`. Messages carry IDs and fixed text only, never a key or a hash.
#[derive(Debug, Error)]
pub enum ApiKeyCommandError {
    #[error("could not generate an API key")]
    Generate(#[source] GenerateError),
    #[error("invalid API key")]
    Invalid(#[source] DomainError),
    #[error("could not {action}")]
    Store {
        action: &'static str,
        #[source]
        error: StoreError,
    },
    #[error(
        "API key {0} was stored, but COMMIT returned an error, so the key is not shown; \
         revoke it with `ie api-key revoke {0}` and create a new key"
    )]
    CreatedWithError(ApiKeyId),
    /// PostgreSQL may still be committing the key when this is reported, and IE cannot tell
    /// when that ends: a key missing from `list` proves nothing, so the ID is kept and the key
    /// is revoked whenever it shows up. `at` is when the outcome became unknown, by IE's
    /// clock, for an investigation only.
    #[error(
        "whether API key {id} was stored is unknown, so the key is not shown. PostgreSQL may \
         still be committing it, and IE cannot tell when that ends: if `ie api-key list` does \
         not show {id}, that does not mean it was not stored. Keep the ID; whenever \
         `ie api-key list` shows it, revoke it with `ie api-key revoke {id}`. Create a new key \
         if you need one. The outcome became unknown at {} by IE's clock",
        Timestamp(Some(*at))
    )]
    CreateOutcomeUnknown { id: ApiKeyId, at: DateTime<Utc> },
    /// The same for the other writes. The current state does not tell what this request did.
    #[error(
        "the outcome of the request to {action} is unknown. PostgreSQL may still be applying \
         it, and the current state does not show whether it was applied. Check the state with \
         `ie api-key list` or `ie api-key permissions`; if it is not what you need, consider \
         other changes made to the key, then run the command again: it changes nothing that is \
         already in place, and it waits for a change to the same key still being made. The \
         outcome became unknown at {} by IE's clock",
        Timestamp(Some(*at))
    )]
    OutcomeUnknown {
        action: &'static str,
        at: DateTime<Utc>,
    },
    /// Writing or flushing failed: none, some or all of the key may have reached the output.
    #[error(
        "API key {id} was created, but writing it to standard output failed, and some or all \
         of it may have been written; revoke it with `ie api-key revoke {id}` and create a new \
         key"
    )]
    KeyNotWritten {
        id: ApiKeyId,
        #[source]
        error: io::Error,
    },
    #[error("the change was applied, but writing the result to standard output failed")]
    ResultNotWritten(#[source] io::Error),
    #[error("could not write to standard output")]
    Output(#[source] io::Error),
}

fn store_error(action: &'static str) -> impl FnOnce(StoreError) -> ApiKeyCommandError {
    move |error| match error {
        StoreError::CommitOutcomeUnknown => ApiKeyCommandError::OutcomeUnknown {
            action,
            at: time::now(),
        },
        error => ApiKeyCommandError::Store { action, error },
    }
}

/// Runs one command and writes its result to `out`.
pub async fn run(
    store: &PostgresStore,
    command: ApiKeyCommand,
    out: &mut impl io::Write,
) -> Result<(), ApiKeyCommandError> {
    match command {
        ApiKeyCommand::Create { name, expires_at } => {
            create(store, name, expires_at, ApiKeySecret::generate, out).await
        }
        ApiKeyCommand::List => {
            let keys = store
                .list_api_keys()
                .await
                .map_err(store_error("list API keys"))?;
            write_keys(out, &keys, time::now()).map_err(ApiKeyCommandError::Output)
        }
        ApiKeyCommand::Revoke { id } => {
            let revocation = store
                .revoke_api_key(id)
                .await
                .map_err(store_error("revoke the API key"))?;
            write_revocation(out, id, revocation).map_err(ApiKeyCommandError::ResultNotWritten)
        }
        ApiKeyCommand::Grant {
            id,
            connection_id,
            permissions,
        } => {
            // Repeated permissions are one request for the set.
            let permissions: BTreeSet<Permission> = permissions.into_iter().collect();
            store
                .grant_api_key_permissions(id, connection_id, &permissions)
                .await
                .map_err(store_error("grant the permissions"))?;
            write_line(
                out,
                format_args!(
                    "Granted {} on connection {connection_id} to API key {id}.",
                    PermissionList(&permissions)
                ),
            )
            .map_err(ApiKeyCommandError::ResultNotWritten)
        }
        ApiKeyCommand::Ungrant {
            id,
            connection_id,
            permission,
        } => {
            let removed = store
                .ungrant_api_key_permission(id, connection_id, permission)
                .await
                .map_err(store_error("remove the permission"))?;
            let permission = permission.as_str();
            let result = if removed {
                write_line(
                    out,
                    format_args!(
                        "Removed {permission} on connection {connection_id} from API key {id}."
                    ),
                )
            } else {
                write_line(
                    out,
                    format_args!(
                        "API key {id} did not hold {permission} on connection {connection_id}."
                    ),
                )
            };
            result.map_err(ApiKeyCommandError::ResultNotWritten)
        }
        ApiKeyCommand::Permissions { id } => {
            let permissions = store
                .list_api_key_permissions(id)
                .await
                .map_err(store_error("list the permissions"))?;
            write_permissions(out, &permissions).map_err(ApiKeyCommandError::Output)
        }
    }
}

/// `generate` makes the key: `ApiKeySecret::generate` in `run`, a failing source in tests.
async fn create(
    store: &PostgresStore,
    name: ApiKeyName,
    expires_at: Option<DateTime<Utc>>,
    generate: impl FnOnce() -> Result<ApiKeySecret, GenerateError>,
    out: &mut impl io::Write,
) -> Result<(), ApiKeyCommandError> {
    let key = generate().map_err(ApiKeyCommandError::Generate)?;
    let metadata =
        ApiKeyMetadata::new(key.id(), name, expires_at).map_err(ApiKeyCommandError::Invalid)?;
    match store.create_api_key(&key, &metadata).await {
        Ok(()) => {}
        Err(StoreError::CommitAppliedWithError) => {
            return Err(ApiKeyCommandError::CreatedWithError(key.id()));
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            return Err(ApiKeyCommandError::CreateOutcomeUnknown {
                id: key.id(),
                at: time::now(),
            });
        }
        Err(error) => return Err(store_error("create the API key")(error)),
    }
    write_created(out, &metadata, &key).map_err(|error| ApiKeyCommandError::KeyNotWritten {
        id: key.id(),
        error,
    })
}

/// The metadata of a created key, then the key itself on the last line. The key is written
/// from its own buffer, without a formatted copy.
fn write_created(
    out: &mut impl io::Write,
    metadata: &ApiKeyMetadata,
    key: &ApiKeySecret,
) -> io::Result<()> {
    writeln!(out, "id: {}", metadata.id())?;
    writeln!(out, "name: {}", metadata.name().as_str())?;
    writeln!(
        out,
        "created_at: {}",
        Timestamp(Some(metadata.created_at()))
    )?;
    writeln!(out, "expires_at: {}", Timestamp(metadata.expires_at()))?;
    out.write_all(b"api_key: ")?;
    out.write_all(key.expose())?;
    out.write_all(b"\n")?;
    out.flush()
}

/// One line per key: ID, name, creation, expiry and revocation times, and the state at `now`,
/// separated by tabs. A name holds no tab or line break, so the columns are unambiguous.
fn write_keys(
    out: &mut impl io::Write,
    keys: &[ApiKeyMetadata],
    now: DateTime<Utc>,
) -> io::Result<()> {
    for key in keys {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}",
            key.id(),
            key.name().as_str(),
            Timestamp(Some(key.created_at())),
            Timestamp(key.expires_at()),
            Timestamp(key.revoked_at()),
            key.status(now).as_str(),
        )?;
    }
    out.flush()
}

fn write_revocation(
    out: &mut impl io::Write,
    id: ApiKeyId,
    revocation: Revocation,
) -> io::Result<()> {
    match revocation {
        Revocation::Revoked(at) => write_line(
            out,
            format_args!("Revoked API key {id} at {}.", Timestamp(Some(at))),
        ),
        Revocation::AlreadyRevoked(at) => write_line(
            out,
            format_args!(
                "API key {id} was already revoked at {}.",
                Timestamp(Some(at))
            ),
        ),
    }
}

/// One line per connection: its ID and the permissions, comma-separated, separated by a tab.
fn write_permissions(
    out: &mut impl io::Write,
    permissions: &[ConnectionPermissions],
) -> io::Result<()> {
    for entry in permissions {
        writeln!(
            out,
            "{}\t{}",
            entry.connection_id,
            PermissionList(&entry.permissions)
        )?;
    }
    out.flush()
}

fn write_line(out: &mut impl io::Write, line: std::fmt::Arguments<'_>) -> io::Result<()> {
    writeln!(out, "{line}")?;
    out.flush()
}

/// RFC 3339 in UTC with microseconds and a `Z` suffix, or `-` for no value.
struct Timestamp(Option<DateTime<Utc>>);

impl std::fmt::Display for Timestamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(value) => f.write_str(&value.to_rfc3339_opts(SecondsFormat::Micros, true)),
            None => f.write_str("-"),
        }
    }
}

struct PermissionList<'a>(&'a BTreeSet<Permission>);

impl std::fmt::Display for PermissionList<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, permission) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            f.write_str(permission.as_str())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
