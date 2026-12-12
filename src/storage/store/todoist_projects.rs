use chrono::{DateTime, Utc};
use sqlx::{AssertSqlSafe, PgConnection};

use super::{
    MAX_BIND_PARAMETERS, PostgresStore, ResourceSnapshot, StoreError, begin_write, check_provider,
    check_unique_ids, connection_provider, finish_commit, finish_snapshot, lock_resource,
    mark_success, send_commit, values_clause,
};
use crate::domain::{
    ConnectionId, DomainError, Resource,
    todoist::{TodoistProject, TodoistProjectFields, TodoistProjectId},
};

const TABLE: &str = "todoist_projects";

/// The stored columns other than `connection_id`, in table order.
macro_rules! data_columns {
    () => {
        "project_id, name, description, color, parent_id, workspace_id, folder_id, \
         child_order, default_order, order_key, default_order_key, is_collapsed, is_favorite, \
         is_shared, is_inbox, is_frozen, view_style, created_at, updated_at"
    };
}

pub(super) const COLUMNS: &str = concat!("connection_id, ", data_columns!());
pub(super) const COLUMN_COUNT: usize = 20;
/// 20,000 parameters per statement, within PostgreSQL's limit.
const ROWS_PER_INSERT: usize = 1_000;
const _: () = assert!(ROWS_PER_INSERT * COLUMN_COUNT <= MAX_BIND_PARAMETERS);

#[derive(sqlx::FromRow)]
struct ProjectRow {
    project_id: String,
    name: String,
    description: String,
    color: String,
    parent_id: Option<String>,
    workspace_id: Option<String>,
    folder_id: Option<String>,
    child_order: i32,
    default_order: i32,
    order_key: Option<String>,
    default_order_key: Option<String>,
    is_collapsed: bool,
    is_favorite: bool,
    is_shared: bool,
    is_inbox: bool,
    is_frozen: bool,
    view_style: String,
    created_at: Option<DateTime<Utc>>,
    updated_at: Option<DateTime<Utc>>,
}

impl TryFrom<ProjectRow> for TodoistProject {
    type Error = StoreError;

    fn try_from(row: ProjectRow) -> Result<Self, Self::Error> {
        let restore = || -> Result<Self, DomainError> {
            TodoistProject::new(TodoistProjectFields {
                id: TodoistProjectId::new(row.project_id)?,
                name: row.name,
                description: row.description,
                color: row.color,
                parent_id: row.parent_id.map(TodoistProjectId::new).transpose()?,
                workspace_id: row.workspace_id,
                folder_id: row.folder_id,
                child_order: row.child_order,
                default_order: row.default_order,
                order_key: row.order_key,
                default_order_key: row.default_order_key,
                is_collapsed: row.is_collapsed,
                is_favorite: row.is_favorite,
                is_shared: row.is_shared,
                is_inbox: row.is_inbox,
                is_frozen: row.is_frozen,
                view_style: row.view_style,
                created_at: row.created_at,
                updated_at: row.updated_at,
            })
        };
        restore().map_err(StoreError::stored(TABLE))
    }
}

async fn insert(
    conn: &mut PgConnection,
    id: ConnectionId,
    projects: &[TodoistProject],
) -> Result<(), StoreError> {
    let sql = format!(
        "INSERT INTO todoist_projects ({COLUMNS}){}",
        values_clause(COLUMN_COUNT, projects.len())
    );
    // Not cached: the last chunk of each replacement has its own statement text.
    let mut query = sqlx::query(AssertSqlSafe(sql)).persistent(false);
    for project in projects {
        let p = project.fields();
        query = query
            .bind(id.as_uuid())
            .bind(p.id.as_str())
            .bind(&p.name)
            .bind(&p.description)
            .bind(&p.color)
            .bind(p.parent_id.as_ref().map(TodoistProjectId::as_str))
            .bind(p.workspace_id.as_deref())
            .bind(p.folder_id.as_deref())
            .bind(p.child_order)
            .bind(p.default_order)
            .bind(p.order_key.as_deref())
            .bind(p.default_order_key.as_deref())
            .bind(p.is_collapsed)
            .bind(p.is_favorite)
            .bind(p.is_shared)
            .bind(p.is_inbox)
            .bind(p.is_frozen)
            .bind(&p.view_style)
            .bind(p.created_at)
            .bind(p.updated_at);
    }
    query.execute(conn).await.map_err(StoreError::database)?;
    Ok(())
}

fn restore_all(rows: Vec<ProjectRow>) -> Result<Vec<TodoistProject>, StoreError> {
    rows.into_iter().map(TodoistProject::try_from).collect()
}

impl PostgresStore {
    /// Replaces every cached project of the connection with a complete, validated retrieval,
    /// and records the retrieval as successful in the same transaction. An empty slice is a
    /// valid retrieval of zero projects.
    ///
    /// A failure before `COMMIT` or [`StoreError::CommitRejected`] leaves the replacement and
    /// the success record unapplied. [`StoreError::CommitAppliedWithError`] means PostgreSQL
    /// confirmed both changes were applied after `COMMIT` returned an error.
    /// [`StoreError::CommitOutcomeUnknown`] means both changes may have been applied.
    pub async fn replace_todoist_projects(
        &self,
        id: ConnectionId,
        projects: &[TodoistProject],
    ) -> Result<(), StoreError> {
        check_unique_ids(projects.iter().map(|p| p.fields().id.as_str()))?;
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        lock_resource(&mut tx, id, Resource::Projects).await?;
        sqlx::query("DELETE FROM todoist_projects WHERE connection_id = $1")
            .bind(id.as_uuid())
            .execute(&mut *tx)
            .await
            .map_err(StoreError::database)?;
        for chunk in projects.chunks(ROWS_PER_INSERT) {
            insert(&mut tx, id, chunk).await?;
        }
        mark_success(&mut tx, id, Resource::Projects).await?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// One cached project, or `None` when the connection or the project does not exist.
    pub async fn get_todoist_project(
        &self,
        id: ConnectionId,
        project_id: &TodoistProjectId,
    ) -> Result<Option<TodoistProject>, StoreError> {
        let mut conn = self.pool.acquire().await.map_err(StoreError::database)?;
        let Some(provider) = connection_provider(&mut conn, id).await? else {
            return Ok(None);
        };
        check_provider(provider, Resource::Projects)?;
        let row: Option<ProjectRow> = sqlx::query_as(concat!(
            "SELECT ",
            data_columns!(),
            " FROM todoist_projects WHERE connection_id = $1 AND project_id = $2"
        ))
        .bind(id.as_uuid())
        .bind(project_id.as_str())
        .fetch_optional(&mut *conn)
        .await
        .map_err(StoreError::read(TABLE))?;
        row.map(TodoistProject::try_from).transpose()
    }

    /// All cached projects with the projects retrieval state, from one snapshot.
    pub async fn list_todoist_projects(
        &self,
        id: ConnectionId,
    ) -> Result<ResourceSnapshot<TodoistProject>, StoreError> {
        let (mut tx, state) = self.open_snapshot(id, Resource::Projects).await?;
        let rows: Vec<ProjectRow> = sqlx::query_as(concat!(
            "SELECT ",
            data_columns!(),
            " FROM todoist_projects WHERE connection_id = $1 ORDER BY project_id"
        ))
        .bind(id.as_uuid())
        .fetch_all(&mut *tx)
        .await
        .map_err(StoreError::read(TABLE))?;
        finish_snapshot(tx, state, restore_all(rows)?).await
    }
}
