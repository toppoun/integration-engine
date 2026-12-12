use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use sqlx::{AssertSqlSafe, PgConnection};

use super::{
    MAX_BIND_PARAMETERS, PostgresStore, ResourceSnapshot, StoreError, begin_write, check_provider,
    check_unique_ids, connection_provider, finish_commit, finish_snapshot, lock_resource,
    mark_success, parse, send_commit, values_clause,
};
use crate::domain::{
    ConnectionId, DomainError, Resource,
    todoist::{
        Deadline, Due, DueDate, Duration, Priority, TodoistProjectId, TodoistTask,
        TodoistTaskFields, TodoistTaskId,
    },
};

const TABLE: &str = "todoist_tasks";

/// The stored columns other than `connection_id`, in table order.
macro_rules! data_columns {
    () => {
        "task_id, content, description, priority, labels, project_id, section_id, parent_id, \
         child_order, day_order, order_key, is_collapsed, user_id, added_by_uid, \
         assigned_by_uid, responsible_uid, added_at, updated_at, due_kind, due_date, \
         due_local_datetime, due_datetime, due_timezone, due_is_recurring, due_string, \
         due_lang, deadline_date, deadline_lang, duration_amount, duration_unit"
    };
}

pub(super) const COLUMNS: &str = concat!("connection_id, ", data_columns!());
pub(super) const COLUMN_COUNT: usize = 31;
/// 31,000 parameters per statement, within PostgreSQL's limit.
const ROWS_PER_INSERT: usize = 1_000;
const _: () = assert!(ROWS_PER_INSERT * COLUMN_COUNT <= MAX_BIND_PARAMETERS);

// Values of `due_kind`. The table's CHECK constraint accepts exactly these.
const DUE_DATE: &str = "date";
const DUE_FLOATING: &str = "floating";
const DUE_FIXED: &str = "fixed";

#[derive(sqlx::FromRow)]
struct TaskRow {
    task_id: String,
    content: String,
    description: String,
    priority: i16,
    labels: Vec<String>,
    project_id: String,
    section_id: Option<String>,
    parent_id: Option<String>,
    child_order: i32,
    day_order: i32,
    order_key: Option<String>,
    is_collapsed: bool,
    user_id: String,
    added_by_uid: Option<String>,
    assigned_by_uid: Option<String>,
    responsible_uid: Option<String>,
    added_at: Option<DateTime<Utc>>,
    updated_at: Option<DateTime<Utc>>,
    due_kind: Option<String>,
    due_date: Option<NaiveDate>,
    due_local_datetime: Option<NaiveDateTime>,
    due_datetime: Option<DateTime<Utc>>,
    due_timezone: Option<String>,
    due_is_recurring: Option<bool>,
    due_string: Option<String>,
    due_lang: Option<String>,
    deadline_date: Option<NaiveDate>,
    deadline_lang: Option<String>,
    duration_amount: Option<i32>,
    duration_unit: Option<String>,
}

/// The eight due columns of one task.
struct DueColumns<'a> {
    kind: Option<&'static str>,
    date: Option<NaiveDate>,
    local_datetime: Option<NaiveDateTime>,
    datetime: Option<DateTime<Utc>>,
    timezone: Option<&'a str>,
    is_recurring: Option<bool>,
    string: Option<&'a str>,
    lang: Option<&'a str>,
}

impl<'a> DueColumns<'a> {
    fn new(due: Option<&'a Due>) -> Self {
        let Some(due) = due else {
            return Self {
                kind: None,
                date: None,
                local_datetime: None,
                datetime: None,
                timezone: None,
                is_recurring: None,
                string: None,
                lang: None,
            };
        };
        let (kind, date, local_datetime, datetime, timezone) = match due.date() {
            DueDate::Date(date) => (DUE_DATE, Some(*date), None, None, None),
            DueDate::Floating(local) => (DUE_FLOATING, None, Some(*local), None, None),
            DueDate::Fixed { at, timezone } => {
                (DUE_FIXED, None, None, Some(*at), Some(timezone.as_str()))
            }
        };
        Self {
            kind: Some(kind),
            date,
            local_datetime,
            datetime,
            timezone,
            is_recurring: Some(due.is_recurring()),
            string: Some(due.string()),
            lang: due.lang(),
        }
    }
}

fn invalid_columns() -> StoreError {
    StoreError::InvalidStoredData {
        table: TABLE,
        reason: None,
    }
}

impl TaskRow {
    /// Rebuilds the due date, applying the same column combinations as the CHECK constraint.
    fn due(&mut self) -> Result<Option<Due>, StoreError> {
        let Some(kind) = self.due_kind.take() else {
            let empty = self.due_date.is_none()
                && self.due_local_datetime.is_none()
                && self.due_datetime.is_none()
                && self.due_timezone.is_none()
                && self.due_is_recurring.is_none()
                && self.due_string.is_none()
                && self.due_lang.is_none();
            return if empty {
                Ok(None)
            } else {
                Err(invalid_columns())
            };
        };
        let date = match (
            kind.as_str(),
            self.due_date,
            self.due_local_datetime,
            self.due_datetime,
            self.due_timezone.take(),
        ) {
            (DUE_DATE, Some(date), None, None, None) => DueDate::Date(date),
            (DUE_FLOATING, None, Some(local), None, None) => DueDate::Floating(local),
            (DUE_FIXED, None, None, Some(at), Some(timezone)) => DueDate::Fixed { at, timezone },
            (DUE_DATE | DUE_FLOATING | DUE_FIXED, ..) => return Err(invalid_columns()),
            _ => {
                return Err(StoreError::stored(TABLE)(DomainError::Unknown("due kind")));
            }
        };
        let (Some(is_recurring), Some(string)) = (self.due_is_recurring, self.due_string.take())
        else {
            return Err(invalid_columns());
        };
        Due::new(date, is_recurring, string, self.due_lang.take())
            .map(Some)
            .map_err(StoreError::stored(TABLE))
    }

    fn deadline(&mut self) -> Result<Option<Deadline>, StoreError> {
        match (self.deadline_date, self.deadline_lang.take()) {
            (None, None) => Ok(None),
            (Some(date), lang) => Deadline::new(date, lang)
                .map(Some)
                .map_err(StoreError::stored(TABLE)),
            (None, Some(_)) => Err(invalid_columns()),
        }
    }

    fn duration(&mut self) -> Result<Option<Duration>, StoreError> {
        match (self.duration_amount, self.duration_unit.take()) {
            (None, None) => Ok(None),
            (Some(amount), Some(unit)) => Duration::new(amount, parse(TABLE, &unit)?)
                .map(Some)
                .map_err(StoreError::stored(TABLE)),
            _ => Err(invalid_columns()),
        }
    }
}

impl TryFrom<TaskRow> for TodoistTask {
    type Error = StoreError;

    fn try_from(mut row: TaskRow) -> Result<Self, Self::Error> {
        let due = row.due()?;
        let deadline = row.deadline()?;
        let duration = row.duration()?;
        let restore = || -> Result<Self, DomainError> {
            TodoistTask::new(TodoistTaskFields {
                id: TodoistTaskId::new(row.task_id)?,
                content: row.content,
                description: row.description,
                priority: Priority::new(row.priority)?,
                labels: row.labels,
                project_id: TodoistProjectId::new(row.project_id)?,
                section_id: row.section_id,
                parent_id: row.parent_id.map(TodoistTaskId::new).transpose()?,
                child_order: row.child_order,
                day_order: row.day_order,
                order_key: row.order_key,
                is_collapsed: row.is_collapsed,
                user_id: row.user_id,
                added_by_uid: row.added_by_uid,
                assigned_by_uid: row.assigned_by_uid,
                responsible_uid: row.responsible_uid,
                added_at: row.added_at,
                updated_at: row.updated_at,
                due,
                deadline,
                duration,
            })
        };
        restore().map_err(StoreError::stored(TABLE))
    }
}

async fn insert(
    conn: &mut PgConnection,
    id: ConnectionId,
    tasks: &[TodoistTask],
) -> Result<(), StoreError> {
    let sql = format!(
        "INSERT INTO todoist_tasks ({COLUMNS}){}",
        values_clause(COLUMN_COUNT, tasks.len())
    );
    // Not cached: the last chunk of each replacement has its own statement text.
    let mut query = sqlx::query(AssertSqlSafe(sql)).persistent(false);
    for task in tasks {
        let t = task.fields();
        let due = DueColumns::new(t.due.as_ref());
        query = query
            .bind(id.as_uuid())
            .bind(t.id.as_str())
            .bind(&t.content)
            .bind(&t.description)
            .bind(t.priority.get())
            .bind(&t.labels)
            .bind(t.project_id.as_str())
            .bind(t.section_id.as_deref())
            .bind(t.parent_id.as_ref().map(TodoistTaskId::as_str))
            .bind(t.child_order)
            .bind(t.day_order)
            .bind(t.order_key.as_deref())
            .bind(t.is_collapsed)
            .bind(&t.user_id)
            .bind(t.added_by_uid.as_deref())
            .bind(t.assigned_by_uid.as_deref())
            .bind(t.responsible_uid.as_deref())
            .bind(t.added_at)
            .bind(t.updated_at)
            .bind(due.kind)
            .bind(due.date)
            .bind(due.local_datetime)
            .bind(due.datetime)
            .bind(due.timezone)
            .bind(due.is_recurring)
            .bind(due.string)
            .bind(due.lang)
            .bind(t.deadline.as_ref().map(Deadline::date))
            .bind(t.deadline.as_ref().and_then(Deadline::lang))
            .bind(t.duration.map(Duration::amount))
            .bind(t.duration.map(|duration| duration.unit().as_str()));
    }
    query.execute(conn).await.map_err(StoreError::database)?;
    Ok(())
}

fn restore_all(rows: Vec<TaskRow>) -> Result<Vec<TodoistTask>, StoreError> {
    rows.into_iter().map(TodoistTask::try_from).collect()
}

impl PostgresStore {
    /// Replaces every cached task of the connection with a complete, validated retrieval, and
    /// records the retrieval as successful in the same transaction. An empty slice is a valid
    /// retrieval of zero tasks.
    ///
    /// A failure before `COMMIT` or [`StoreError::CommitRejected`] leaves the replacement and
    /// the success record unapplied. [`StoreError::CommitAppliedWithError`] means PostgreSQL
    /// confirmed both changes were applied after `COMMIT` returned an error.
    /// [`StoreError::CommitOutcomeUnknown`] means both changes may have been applied.
    pub async fn replace_todoist_tasks(
        &self,
        id: ConnectionId,
        tasks: &[TodoistTask],
    ) -> Result<(), StoreError> {
        check_unique_ids(tasks.iter().map(|t| t.fields().id.as_str()))?;
        let mut conn = self.acquire().await?;
        let (mut tx, pending) = begin_write(&mut conn).await?;
        lock_resource(&mut tx, id, Resource::Tasks).await?;
        sqlx::query("DELETE FROM todoist_tasks WHERE connection_id = $1")
            .bind(id.as_uuid())
            .execute(&mut *tx)
            .await
            .map_err(StoreError::database)?;
        for chunk in tasks.chunks(ROWS_PER_INSERT) {
            insert(&mut tx, id, chunk).await?;
        }
        mark_success(&mut tx, id, Resource::Tasks).await?;
        let sent = send_commit(tx, pending).await?;
        finish_commit(&mut conn, sent).await
    }

    /// One cached task, or `None` when the connection or the task does not exist.
    pub async fn get_todoist_task(
        &self,
        id: ConnectionId,
        task_id: &TodoistTaskId,
    ) -> Result<Option<TodoistTask>, StoreError> {
        let mut conn = self.pool.acquire().await.map_err(StoreError::database)?;
        let Some(provider) = connection_provider(&mut conn, id).await? else {
            return Ok(None);
        };
        check_provider(provider, Resource::Tasks)?;
        let row: Option<TaskRow> = sqlx::query_as(concat!(
            "SELECT ",
            data_columns!(),
            " FROM todoist_tasks WHERE connection_id = $1 AND task_id = $2"
        ))
        .bind(id.as_uuid())
        .bind(task_id.as_str())
        .fetch_optional(&mut *conn)
        .await
        .map_err(StoreError::read(TABLE))?;
        row.map(TodoistTask::try_from).transpose()
    }

    /// All cached tasks with the tasks retrieval state, from one snapshot.
    pub async fn list_todoist_tasks(
        &self,
        id: ConnectionId,
    ) -> Result<ResourceSnapshot<TodoistTask>, StoreError> {
        let (mut tx, state) = self.open_snapshot(id, Resource::Tasks).await?;
        let rows: Vec<TaskRow> = sqlx::query_as(concat!(
            "SELECT ",
            data_columns!(),
            " FROM todoist_tasks WHERE connection_id = $1 ORDER BY task_id"
        ))
        .bind(id.as_uuid())
        .fetch_all(&mut *tx)
        .await
        .map_err(StoreError::read(TABLE))?;
        finish_snapshot(tx, state, restore_all(rows)?).await
    }
}
