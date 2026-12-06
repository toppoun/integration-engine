use chrono::{DateTime, Utc};
use sqlx::PgConnection;

use super::{
    PostgresStore, StoreError, begin_write, check_provider, finish_commit, lock_resource, parse,
    send_commit,
};
use crate::domain::{ConnectionId, Provider, Resource, ResourceState, time};

const TABLE: &str = "resource_states";

/// A state row. `resource` is NULL only when a LEFT JOIN found no state row.
#[derive(sqlx::FromRow)]
struct StateRow {
    resource: Option<String>,
    last_attempt_at: Option<DateTime<Utc>>,
    last_success_at: Option<DateTime<Utc>>,
    last_error_code: Option<String>,
    last_error_message: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ConnectionStateRow {
    provider: String,
    #[sqlx(flatten)]
    state: StateRow,
}

impl StateRow {
    /// `Ok(None)` when no state row was joined.
    fn restore(self, id: ConnectionId) -> Result<Option<ResourceState>, StoreError> {
        let Some(resource) = self.resource else {
            return Ok(None);
        };
        ResourceState::restore(
            id,
            parse(TABLE, &resource)?,
            self.last_attempt_at,
            self.last_success_at,
            self.last_error_code,
            self.last_error_message,
        )
        .map(Some)
        .map_err(StoreError::stored(TABLE))
    }
}

/// Reads one state row inside the caller's transaction.
pub(super) async fn read(
    conn: &mut PgConnection,
    id: ConnectionId,
    resource: Resource,
) -> Result<Option<ResourceState>, StoreError> {
    let row: Option<StateRow> = sqlx::query_as(
        "SELECT resource, last_attempt_at, last_success_at, last_error_code, last_error_message \
         FROM resource_states WHERE connection_id = $1 AND resource = $2",
    )
    .bind(id.as_uuid())
    .bind(resource.as_str())
    .fetch_optional(conn)
    .await
    .map_err(StoreError::read(TABLE))?;
    Ok(row.map(|row| row.restore(id)).transpose()?.flatten())
}

impl PostgresStore {
    /// The state of one resource, or `None` when the connection does not exist.
    pub async fn get_resource_state(
        &self,
        id: ConnectionId,
        resource: Resource,
    ) -> Result<Option<ResourceState>, StoreError> {
        // One statement reads the connection and its state from the same snapshot.
        let row: Option<ConnectionStateRow> = sqlx::query_as(
            "SELECT c.provider, s.resource, s.last_attempt_at, s.last_success_at, \
             s.last_error_code, s.last_error_message \
             FROM connections c \
             LEFT JOIN resource_states s \
             ON s.connection_id = c.connection_id AND s.resource = $2 \
             WHERE c.connection_id = $1",
        )
        .bind(id.as_uuid())
        .bind(resource.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(StoreError::read(TABLE))?;
        let Some(row) = row else {
            return Ok(None);
        };
        check_provider(parse("connections", &row.provider)?, resource)?;
        row.state
            .restore(id)?
            .ok_or(StoreError::InvariantViolation("resource state is missing"))
            .map(Some)
    }

    /// The states of every resource of the connection, in the provider's resource order.
    pub async fn list_resource_states(
        &self,
        id: ConnectionId,
    ) -> Result<Vec<ResourceState>, StoreError> {
        let rows: Vec<ConnectionStateRow> = sqlx::query_as(
            "SELECT c.provider, s.resource, s.last_attempt_at, s.last_success_at, \
             s.last_error_code, s.last_error_message \
             FROM connections c \
             LEFT JOIN resource_states s ON s.connection_id = c.connection_id \
             WHERE c.connection_id = $1",
        )
        .bind(id.as_uuid())
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::read(TABLE))?;
        let Some(first) = rows.first() else {
            return Err(StoreError::NotFound);
        };
        let provider: Provider = parse("connections", &first.provider)?;
        let mut states = Vec::with_capacity(rows.len());
        for row in rows {
            if let Some(state) = row.state.restore(id)? {
                check_provider(provider, state.resource())
                    .map_err(|_| StoreError::InvariantViolation("state of a foreign resource"))?;
                states.push(state);
            }
        }
        let mut ordered = Vec::with_capacity(states.len());
        for resource in provider.resources() {
            let state = states
                .iter()
                .position(|state| state.resource() == *resource)
                .ok_or(StoreError::InvariantViolation("resource state is missing"))?;
            ordered.push(states.swap_remove(state));
        }
        Ok(ordered)
    }

    /// Records the start of a retrieval. Only `last_attempt_at` changes; a previous error
    /// stays until a retrieval succeeds.
    pub async fn record_refresh_attempt(
        &self,
        id: ConnectionId,
        resource: Resource,
    ) -> Result<(), StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        lock_resource(&mut tx, id, resource).await?;
        sqlx::query(
            "UPDATE resource_states SET last_attempt_at = $3 \
             WHERE connection_id = $1 AND resource = $2",
        )
        .bind(id.as_uuid())
        .bind(resource.as_str())
        .bind(time::now())
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// Records a failed retrieval. Only the error code and message change; the last
    /// successfully retrieved data and its success time are kept. The caller must keep
    /// secrets out of both values.
    pub async fn record_refresh_failure(
        &self,
        id: ConnectionId,
        resource: Resource,
        error_code: &str,
        error_message: &str,
    ) -> Result<(), StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        lock_resource(&mut tx, id, resource).await?;
        sqlx::query(
            "UPDATE resource_states SET last_error_code = $3, last_error_message = $4 \
             WHERE connection_id = $1 AND resource = $2",
        )
        .bind(id.as_uuid())
        .bind(resource.as_str())
        .bind(error_code)
        .bind(error_message)
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }
}
