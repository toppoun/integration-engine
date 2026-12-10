use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    PostgresStore, StoreError, begin_write, connection_id, finish_commit, parse, send_commit,
};
use crate::domain::{Connection, ConnectionId, time};

const TABLE: &str = "connections";
const SELECT_ONE: &str = "SELECT connection_id, provider, display_name, created_at, updated_at \
     FROM connections WHERE connection_id = $1";

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    connection_id: Uuid,
    provider: String,
    display_name: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ConnectionRow> for Connection {
    type Error = StoreError;

    fn try_from(row: ConnectionRow) -> Result<Self, Self::Error> {
        Connection::restore(
            connection_id(TABLE, row.connection_id)?,
            parse(TABLE, &row.provider)?,
            row.display_name,
            row.created_at,
            row.updated_at,
        )
        .map_err(StoreError::stored(TABLE))
    }
}

impl PostgresStore {
    /// Registers a connection and creates an empty state row for each of its provider's
    /// resources in the same transaction.
    pub async fn create_connection(&self, connection: &Connection) -> Result<(), StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        let inserted = sqlx::query(
            "INSERT INTO connections \
             (connection_id, provider, display_name, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (connection_id) DO NOTHING",
        )
        .bind(connection.id().as_uuid())
        .bind(connection.provider().as_str())
        .bind(connection.display_name())
        .bind(connection.created_at())
        .bind(connection.updated_at())
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        if inserted.rows_affected() == 0 {
            return Err(StoreError::AlreadyExists);
        }
        let resources: Vec<&str> = connection
            .provider()
            .resources()
            .iter()
            .map(|resource| resource.as_str())
            .collect();
        sqlx::query(
            "INSERT INTO resource_states (connection_id, resource) \
             SELECT $1, resource FROM UNNEST($2::text[]) AS resource",
        )
        .bind(connection.id().as_uuid())
        .bind(&resources)
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    pub async fn get_connection(&self, id: ConnectionId) -> Result<Option<Connection>, StoreError> {
        let row: Option<ConnectionRow> = sqlx::query_as(SELECT_ONE)
            .bind(id.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(StoreError::read(TABLE))?;
        row.map(Connection::try_from).transpose()
    }

    /// All connections in registration order.
    pub async fn list_connections(&self) -> Result<Vec<Connection>, StoreError> {
        let rows: Vec<ConnectionRow> = sqlx::query_as(
            "SELECT connection_id, provider, display_name, created_at, updated_at \
                 FROM connections ORDER BY created_at, connection_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(StoreError::read(TABLE))?;
        rows.into_iter().map(Connection::try_from).collect()
    }

    pub async fn update_connection_name(
        &self,
        id: ConnectionId,
        display_name: &str,
    ) -> Result<(), StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        let updated = sqlx::query(
            "UPDATE connections SET display_name = $2, updated_at = $3 WHERE connection_id = $1",
        )
        .bind(id.as_uuid())
        .bind(display_name)
        .bind(time::now())
        .execute(&mut *tx)
        .await
        .map_err(StoreError::database)?;
        if updated.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// Deletes the connection and, through `ON DELETE CASCADE`, every IE row that belongs to
    /// it. Data in the external service is not touched.
    pub async fn delete_connection(&self, id: ConnectionId) -> Result<(), StoreError> {
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        let deleted = sqlx::query("DELETE FROM connections WHERE connection_id = $1")
            .bind(id.as_uuid())
            .execute(&mut *tx)
            .await
            .map_err(StoreError::database)?;
        if deleted.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }
}

/// Reads a connection inside the caller's transaction.
pub(super) async fn read(
    conn: &mut PgConnection,
    id: ConnectionId,
) -> Result<Option<Connection>, StoreError> {
    let row: Option<ConnectionRow> = sqlx::query_as(SELECT_ONE)
        .bind(id.as_uuid())
        .fetch_optional(conn)
        .await
        .map_err(StoreError::read(TABLE))?;
    row.map(Connection::try_from).transpose()
}
