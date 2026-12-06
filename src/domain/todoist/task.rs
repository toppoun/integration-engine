use chrono::{DateTime, Utc};

use super::{Deadline, Due, Duration, TodoistProjectId, check_non_empty, check_optional_non_empty};
use crate::domain::{DomainError, time};

/// A Todoist task ID, kept in its original string form.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TodoistTaskId(String);

impl TodoistTaskId {
    pub fn new(value: String) -> Result<Self, DomainError> {
        check_non_empty("task ID", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A Todoist priority value: 1 (normal) to 4 (urgent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Priority(i16);

impl Priority {
    pub fn new(value: i16) -> Result<Self, DomainError> {
        if !(1..=4).contains(&value) {
            return Err(DomainError::Priority);
        }
        Ok(Self(value))
    }

    pub fn get(self) -> i16 {
        self.0
    }
}

/// The stored fields of an active Todoist task.
///
/// The user ID and the optional IDs must not be empty, and date-times must be exactly
/// representable in `TIMESTAMPTZ(6)`. [`TodoistTask::new`] enforces both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoistTaskFields {
    pub id: TodoistTaskId,
    pub content: String,
    pub description: String,
    pub priority: Priority,
    pub labels: Vec<String>,
    pub project_id: TodoistProjectId,
    pub section_id: Option<String>,
    pub parent_id: Option<TodoistTaskId>,
    pub child_order: i32,
    pub day_order: i32,
    pub order_key: Option<String>,
    pub is_collapsed: bool,
    pub user_id: String,
    pub added_by_uid: Option<String>,
    pub assigned_by_uid: Option<String>,
    pub responsible_uid: Option<String>,
    pub added_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    pub due: Option<Due>,
    pub deadline: Option<Deadline>,
    pub duration: Option<Duration>,
}

/// A validated Todoist task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoistTask(TodoistTaskFields);

impl TodoistTask {
    pub fn new(fields: TodoistTaskFields) -> Result<Self, DomainError> {
        check_non_empty("user ID", &fields.user_id)?;
        check_optional_non_empty("section ID", fields.section_id.as_deref())?;
        check_optional_non_empty("added_by_uid", fields.added_by_uid.as_deref())?;
        check_optional_non_empty("assigned_by_uid", fields.assigned_by_uid.as_deref())?;
        check_optional_non_empty("responsible_uid", fields.responsible_uid.as_deref())?;
        time::check_optional_utc("task added_at", fields.added_at)?;
        time::check_optional_utc("task updated_at", fields.updated_at)?;
        Ok(Self(fields))
    }

    pub fn fields(&self) -> &TodoistTaskFields {
        &self.0
    }

    pub fn into_fields(self) -> TodoistTaskFields {
        self.0
    }
}
