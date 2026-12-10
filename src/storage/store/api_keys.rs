//! API keys, their permissions on connections, and the access checks of requests.
//!
//! Management writes run in `READ COMMITTED` and lock rows in a fixed order: the `api_keys` row
//! `FOR UPDATE`, then the `connections` row `FOR KEY SHARE`, then the permission rows. Every
//! write to one key is serialized, so no permission is added after the key's revocation
//! commits. Writes to other keys only share the connection lock and run in parallel. Deleting
//! a connection waits for running grants and removes the permissions by `ON DELETE CASCADE`.
//!
//! An access check reads from one `REPEATABLE READ READ ONLY` snapshot and takes no locks. It
//! runs within [`ACCESS_TIMEOUT`], pool acquisition included. Its connection is closed instead
//! of returned to the pool unless every answer was read, so a deadline, an error or a dropped
//! request never leaves a session in an unknown state in the pool.

use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    time::Duration,
};

use chrono::{DateTime, Utc};
use sqlx::{Connection as _, PgConnection, Row as _, postgres::PgRow};
use thiserror::Error;
use tokio::time::timeout;
use uuid::Uuid;

use super::{
    PooledConnection, PostgresStore, StoreError, begin_write, connection_id, connections,
    finish_commit, parse, send_commit,
};
use crate::{
    domain::{
        AccessDenied, ApiKeyId, ApiKeyMetadata, ApiKeyName, ApiKeyStatus, Connection, ConnectionId,
        ConnectionPermissions, Permission,
        api_key::{check_access, check_times},
        time,
    },
    security::{ApiKeyHash, ApiKeySecret, AuthenticatedKey, PresentedApiKey},
};

const KEYS: &str = "api_keys";
const PERMISSIONS: &str = "api_key_permissions";

/// How long one authentication, or one authorization, may take in all: from asking the pool
/// for a connection until the last answer is read. Closing an abandoned connection happens
/// after the deadline, in the background, and is bounded by SQLx (5 seconds).
pub const ACCESS_TIMEOUT: Duration = Duration::from_secs(2);

/// Why an authentication or an authorization did not succeed.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AccessError {
    #[error("access denied: {0}")]
    Denied(#[from] AccessDenied),
    #[error("the access check did not finish within {ACCESS_TIMEOUT:?}")]
    TimedOut,
    #[error("the access check failed")]
    Store(#[from] StoreError),
}

/// What revoking a key did. The first revocation time is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revocation {
    /// The key is revoked from this time on.
    Revoked(DateTime<Utc>),
    /// The key had been revoked at this time; nothing changed.
    AlreadyRevoked(DateTime<Utc>),
}

/// Rebuilds a stored key from its row. The ID and the times are decoded first. The name is then
/// checked while borrowed from the row, so a refused name, which may be a key or a hash pasted
/// as a whole (R1-N04), is never copied into a `String` of IE's, whatever else in the row is
/// invalid; only an accepted name is copied (R2-N03). The row's own buffer belongs to SQLx.
fn restore_key(row: &PgRow) -> Result<ApiKeyMetadata, StoreError> {
    let id: Uuid = row.try_get("api_key_id").map_err(StoreError::read(KEYS))?;
    let created_at = row.try_get("created_at").map_err(StoreError::read(KEYS))?;
    let expires_at = row.try_get("expires_at").map_err(StoreError::read(KEYS))?;
    let revoked_at = row.try_get("revoked_at").map_err(StoreError::read(KEYS))?;
    let id = ApiKeyId::from_uuid(id).map_err(StoreError::stored(KEYS))?;
    let name: &str = row.try_get("name").map_err(StoreError::read(KEYS))?;
    let name = ApiKeyName::new(name).map_err(StoreError::stored(KEYS))?;
    ApiKeyMetadata::restore(id, name, created_at, expires_at, revoked_at)
        .map_err(StoreError::stored(KEYS))
}

/// The times of a key, which decide whether it may be used.
#[derive(sqlx::FromRow)]
struct KeyValidity {
    created_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

impl KeyValidity {
    /// The stored times, checked like those of [`ApiKeyMetadata`] (`check_times`): a time
    /// that breaks an invariant is invalid stored data, never a valid or an invalid key.
    fn checked(self) -> Result<Self, StoreError> {
        check_times(self.created_at, self.expires_at, self.revoked_at)
            .map_err(StoreError::stored(KEYS))?;
        Ok(self)
    }

    fn status(&self, now: DateTime<Utc>) -> ApiKeyStatus {
        ApiKeyStatus::at(self.revoked_at, self.expires_at, now)
    }
}

impl PostgresStore {
    /// Stores a new key: its metadata and the hash of `key`, never the key itself.
    pub async fn create_api_key(
        &self,
        key: &ApiKeySecret,
        metadata: &ApiKeyMetadata,
    ) -> Result<(), StoreError> {
        if key.id() != metadata.id() {
            return Err(StoreError::InvalidInput(
                "the API key and its metadata have different IDs",
            ));
        }
        let hash = key.hash();
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        let inserted = sqlx::query(
            "INSERT INTO api_keys \
             (api_key_id, name, key_hash, created_at, expires_at, revoked_at) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT DO NOTHING",
        )
        .bind(metadata.id().as_uuid())
        .bind(metadata.name().as_str())
        .bind(hash.as_bytes())
        .bind(metadata.created_at())
        .bind(metadata.expires_at())
        .bind(metadata.revoked_at())
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        if inserted.rows_affected() == 0 {
            return Err(StoreError::ApiKeyAlreadyExists);
        }
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// The metadata of every key, revoked and expired ones included, in creation order.
    pub async fn list_api_keys(&self) -> Result<Vec<ApiKeyMetadata>, StoreError> {
        let mut conn = self.acquire().await?;
        let rows = sqlx::query(
            "SELECT api_key_id, name, created_at, expires_at, revoked_at \
             FROM api_keys ORDER BY created_at, api_key_id",
        )
        .fetch_all(&mut *conn.conn)
        .await
        .map_err(StoreError::read(KEYS))?;
        rows.iter().map(restore_key).collect()
    }

    /// Revokes the key now, by IE's clock, or keeps the first revocation time if it is already
    /// revoked. An expired key can be revoked too. A time from a clock gone wrong is refused
    /// with [`StoreError::InvalidInput`] and nothing is written.
    pub async fn revoke_api_key(&self, id: ApiKeyId) -> Result<Revocation, StoreError> {
        self.revoke_with_clock(id, time::now).await
    }

    /// The entry of the PostgreSQL tests to [`Self::revoke_api_key`] with a clock of their own,
    /// to show that a time from a clock gone wrong is never written. Only builds with the
    /// `postgres-tests` feature, which builds the PostgreSQL tests and nothing that ships, have
    /// it: no caller of IE can choose a revocation time.
    #[cfg(feature = "postgres-tests")]
    #[doc(hidden)]
    pub async fn revoke_api_key_with_clock(
        &self,
        id: ApiKeyId,
        clock: impl FnOnce() -> DateTime<Utc>,
    ) -> Result<Revocation, StoreError> {
        self.revoke_with_clock(id, clock).await
    }

    /// [`Self::revoke_api_key`], reading the revocation time from `clock` once the key is
    /// locked, and only if it has not been revoked yet. A time that breaks the invariants of a
    /// key's times (`check_times`) is refused before anything is written, so a clock gone wrong
    /// cannot store a revocation that `list` and authentication would then report as invalid
    /// data.
    async fn revoke_with_clock(
        &self,
        id: ApiKeyId,
        clock: impl FnOnce() -> DateTime<Utc>,
    ) -> Result<Revocation, StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        let key = lock_key(&mut tx, id).await?;
        if let Some(revoked_at) = key.revoked_at {
            return Ok(Revocation::AlreadyRevoked(revoked_at));
        }
        let revoked_at = clock();
        check_times(key.created_at, key.expires_at, Some(revoked_at)).map_err(|_| {
            StoreError::InvalidInput(
                "the clock gave a revocation time that is not a UTC time to the microsecond \
                 in the years 0000 to 9999",
            )
        })?;
        sqlx::query("UPDATE api_keys SET revoked_at = $2 WHERE api_key_id = $1")
            .bind(id.as_uuid())
            .bind(revoked_at)
            .execute(&mut *tx)
            .await
            .map_err(StoreError::database)?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await?;
        Ok(Revocation::Revoked(revoked_at))
    }

    /// Grants the permissions on the connection in one transaction. Permissions the key already
    /// holds stay as they are. Only an active key can be granted permissions.
    pub async fn grant_api_key_permissions(
        &self,
        id: ApiKeyId,
        connection: ConnectionId,
        permissions: &BTreeSet<Permission>,
    ) -> Result<(), StoreError> {
        if permissions.is_empty() {
            return Err(StoreError::InvalidInput("no permission to grant"));
        }
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        // The state is judged after the lock is held, so a revocation that committed first
        // is seen.
        let key = lock_key(&mut tx, id).await?;
        if key.status(time::now()) != ApiKeyStatus::Active {
            return Err(StoreError::ApiKeyInactive);
        }
        lock_connection(&mut tx, connection).await?;
        let permissions: Vec<&str> = permissions.iter().map(|p| p.as_str()).collect();
        sqlx::query(
            "INSERT INTO api_key_permissions (api_key_id, connection_id, permission) \
             SELECT $1, $2, permission FROM UNNEST($3::text[]) AS permission \
             ON CONFLICT DO NOTHING",
        )
        .bind(id.as_uuid())
        .bind(connection.as_uuid())
        .bind(&permissions)
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// Removes one permission. Returns whether the key held it; removing a permission the key
    /// does not hold succeeds without a change. Revoked and expired keys are allowed.
    pub async fn ungrant_api_key_permission(
        &self,
        id: ApiKeyId,
        connection: ConnectionId,
        permission: Permission,
    ) -> Result<bool, StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        lock_key(&mut tx, id).await?;
        lock_connection(&mut tx, connection).await?;
        let deleted = sqlx::query(
            "DELETE FROM api_key_permissions \
             WHERE api_key_id = $1 AND connection_id = $2 AND permission = $3",
        )
        .bind(id.as_uuid())
        .bind(connection.as_uuid())
        .bind(permission.as_str())
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await?;
        Ok(true)
    }

    /// The key's permissions grouped by connection, in connection ID order. Revoked and expired
    /// keys keep theirs. A key without permissions has an empty list.
    ///
    /// The key's times are read and checked like everywhere else (`check_times`) before its
    /// permissions, from the same snapshot (R2-N04): a key whose stored times break their
    /// invariants is invalid stored data, and none of its permissions is returned.
    pub async fn list_api_key_permissions(
        &self,
        id: ApiKeyId,
    ) -> Result<Vec<ConnectionPermissions>, StoreError> {
        let mut conn = self.acquire().await?;
        let mut tx = conn
            .conn
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await
            .map_err(StoreError::database)?;
        // The first statement takes the snapshot.
        let key: Option<KeyValidity> = sqlx::query_as(
            "SELECT created_at, expires_at, revoked_at FROM api_keys WHERE api_key_id = $1",
        )
        .bind(id.as_uuid())
        .fetch_optional(&mut *tx)
        .await
        .map_err(StoreError::read(KEYS))?;
        key.ok_or(StoreError::ApiKeyNotFound)?.checked()?;
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT connection_id, permission FROM api_key_permissions \
             WHERE api_key_id = $1 ORDER BY connection_id, permission",
        )
        .bind(id.as_uuid())
        .fetch_all(&mut *tx)
        .await
        .map_err(StoreError::read(PERMISSIONS))?;
        tx.commit().await.map_err(StoreError::database)?;

        let mut grouped: BTreeMap<ConnectionId, BTreeSet<Permission>> = BTreeMap::new();
        for (connection, permission) in rows {
            grouped
                .entry(connection_id(PERMISSIONS, connection)?)
                .or_default()
                .insert(parse(PERMISSIONS, &permission)?);
        }
        Ok(grouped
            .into_iter()
            .map(|(connection_id, permissions)| ConnectionPermissions {
                connection_id,
                permissions,
            })
            .collect())
    }

    /// Authenticates a presented key: finds it by its public ID, compares the hash of the whole
    /// key with the stored hash in constant time, then checks that it is neither revoked nor
    /// expired. Every reason for a refusal is reported as [`AccessDenied::InvalidKey`].
    pub async fn authenticate(
        &self,
        key: &PresentedApiKey<'_>,
    ) -> Result<AuthenticatedKey, AccessError> {
        let id = key.id();
        let row = within_deadline(async {
            let mut conn = self.acquire_for_access().await?;
            let row = sqlx::query(
                "SELECT key_hash, created_at, expires_at, revoked_at FROM api_keys \
                 WHERE api_key_id = $1",
            )
            .bind(id.as_uuid())
            .fetch_optional(&mut *conn.conn)
            .await
            .map_err(StoreError::database)?;
            conn.unsettled = false;
            Ok(row)
        })
        .await?;
        let Some(row) = row else {
            return Err(AccessDenied::InvalidKey.into());
        };
        let stored = StoredCredential::decode(&row)?;
        if !stored.key_hash.matches(&key.hash())
            || stored.validity.status(time::now()) != ApiKeyStatus::Active
        {
            return Err(AccessDenied::InvalidKey.into());
        }
        Ok(AuthenticatedKey::new(id))
    }

    /// Authorizes reading the connection: in one snapshot, checks that the key is valid and
    /// holds `read` on the connection, and reads the connection's metadata. Phase 7 reads the
    /// cached data in the same snapshot.
    pub async fn authorize_read(
        &self,
        key: &AuthenticatedKey,
        connection: ConnectionId,
    ) -> Result<Connection, AccessError> {
        let (decision, found) =
            within_deadline(self.authorization(key.id(), connection, Permission::Read)).await?;
        decision?;
        Ok(found.ok_or(StoreError::InvariantViolation(
            "a permission refers to a missing connection",
        ))?)
    }

    /// Authorizes a refresh of the connection: in one snapshot, checks that the key is valid
    /// and holds `refresh` on the connection. Returns no data of the connection.
    pub async fn authorize_refresh(
        &self,
        key: &AuthenticatedKey,
        connection: ConnectionId,
    ) -> Result<(), AccessError> {
        let (decision, _) =
            within_deadline(self.authorization(key.id(), connection, Permission::Refresh)).await?;
        Ok(decision?)
    }

    /// A connection for an access check, unsettled from before its first statement.
    async fn acquire_for_access(&self) -> Result<PooledConnection, StoreError> {
        let mut conn = self.acquire().await?;
        conn.unsettled = true;
        Ok(conn)
    }

    /// Reads, in one snapshot, the key's validity and its permissions on the connection, and
    /// the connection itself when `read` is required and granted. The decision is returned
    /// with the snapshot's data after the transaction ended, so a refusal closes nothing.
    async fn authorization(
        &self,
        key: ApiKeyId,
        connection: ConnectionId,
        required: Permission,
    ) -> Result<(Result<(), AccessDenied>, Option<Connection>), StoreError> {
        let mut conn = self.acquire_for_access().await?;
        let mut tx = conn
            .conn
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await
            .map_err(StoreError::database)?;
        // The first statement takes the snapshot.
        let row: Option<KeyAccess> = sqlx::query_as(
            "SELECT k.created_at, k.expires_at, k.revoked_at, ARRAY( \
                 SELECT p.permission FROM api_key_permissions p \
                 WHERE p.api_key_id = k.api_key_id AND p.connection_id = $2 \
             ) AS permissions \
             FROM api_keys k WHERE k.api_key_id = $1",
        )
        .bind(key.as_uuid())
        .bind(connection.as_uuid())
        .fetch_optional(&mut *tx)
        .await
        .map_err(StoreError::read(KEYS))?;
        let now = time::now();
        let (status, granted) = match row {
            Some(row) => (
                Some(row.validity.checked()?.status(now)),
                row.permissions
                    .iter()
                    .map(|permission| parse(PERMISSIONS, permission))
                    .collect::<Result<Vec<Permission>, _>>()?,
            ),
            None => (None, Vec::new()),
        };
        let decision = check_access(status, &granted, required);
        let found = match (decision, required) {
            (Ok(()), Permission::Read) => connections::read(&mut tx, connection).await?,
            _ => None,
        };
        tx.commit().await.map_err(StoreError::database)?;
        conn.unsettled = false;
        Ok((decision, found))
    }
}

/// What authentication reads of a key. The hash is held only in [`ApiKeyHash`], which erases
/// it on drop, from the moment it leaves the driver's row.
struct StoredCredential {
    key_hash: ApiKeyHash,
    validity: KeyValidity,
}

impl StoredCredential {
    /// Decodes the columns that are not secret first. The hash is then copied from the row's
    /// bytes, borrowed without an owned copy, straight into [`ApiKeyHash`]: whatever fails
    /// afterwards, the copy IE owns is erased. The row's own buffer belongs to SQLx.
    fn decode(row: &PgRow) -> Result<Self, StoreError> {
        let validity = KeyValidity {
            created_at: row.try_get("created_at").map_err(StoreError::read(KEYS))?,
            expires_at: row.try_get("expires_at").map_err(StoreError::read(KEYS))?,
            revoked_at: row.try_get("revoked_at").map_err(StoreError::read(KEYS))?,
        }
        .checked()?;
        let stored: &[u8] = row.try_get("key_hash").map_err(StoreError::read(KEYS))?;
        let key_hash =
            ApiKeyHash::from_stored(stored).map_err(|_| StoreError::InvalidStoredData {
                table: KEYS,
                reason: None,
            })?;
        Ok(Self { key_hash, validity })
    }
}

#[derive(sqlx::FromRow)]
struct KeyAccess {
    #[sqlx(flatten)]
    validity: KeyValidity,
    permissions: Vec<String>,
}

/// Runs an access check within [`ACCESS_TIMEOUT`]. At the deadline the check is dropped, and
/// with it its unsettled connection, which is then closed.
async fn within_deadline<T>(
    check: impl Future<Output = Result<T, StoreError>>,
) -> Result<T, AccessError> {
    timeout(ACCESS_TIMEOUT, check)
        .await
        .map_err(|_| AccessError::TimedOut)?
        .map_err(AccessError::Store)
}

/// Locks the key row for the rest of the transaction and returns its validity.
async fn lock_key(conn: &mut PgConnection, id: ApiKeyId) -> Result<KeyValidity, StoreError> {
    let key: Option<KeyValidity> = sqlx::query_as(
        "SELECT created_at, expires_at, revoked_at FROM api_keys \
         WHERE api_key_id = $1 FOR UPDATE",
    )
    .bind(id.as_uuid())
    .fetch_optional(conn)
    .await
    .map_err(StoreError::read(KEYS))?;
    key.ok_or(StoreError::ApiKeyNotFound)?.checked()
}

/// Locks the connection row against deletion for the rest of the transaction, like a resource
/// write does.
async fn lock_connection(conn: &mut PgConnection, id: ConnectionId) -> Result<(), StoreError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM connections WHERE connection_id = $1 FOR KEY SHARE")
            .bind(id.as_uuid())
            .fetch_optional(conn)
            .await
            .map_err(StoreError::database)?;
    found.map(|_| ()).ok_or(StoreError::NotFound)
}
