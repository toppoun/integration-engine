use chrono::{DateTime, Utc};

use super::{check_non_empty, check_optional_non_empty};
use crate::domain::{DomainError, time};

/// A Todoist project ID, kept in its original string form.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TodoistProjectId(String);

impl TodoistProjectId {
    pub fn new(value: String) -> Result<Self, DomainError> {
        check_non_empty("project ID", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The stored fields of an active personal or workspace Todoist project.
///
/// Optional IDs must not be empty when present, and date-times must be exactly representable
/// in `TIMESTAMPTZ(6)`. [`TodoistProject::new`] enforces both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoistProjectFields {
    pub id: TodoistProjectId,
    pub name: String,
    pub description: String,
    pub color: String,
    pub parent_id: Option<TodoistProjectId>,
    pub workspace_id: Option<String>,
    pub folder_id: Option<String>,
    pub child_order: i32,
    pub default_order: i32,
    pub order_key: Option<String>,
    pub default_order_key: Option<String>,
    pub is_collapsed: bool,
    pub is_favorite: bool,
    pub is_shared: bool,
    pub is_inbox: bool,
    pub is_frozen: bool,
    pub view_style: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// A validated Todoist project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoistProject(TodoistProjectFields);

impl TodoistProject {
    pub fn new(fields: TodoistProjectFields) -> Result<Self, DomainError> {
        check_optional_non_empty("workspace ID", fields.workspace_id.as_deref())?;
        check_optional_non_empty("folder ID", fields.folder_id.as_deref())?;
        time::check_optional_utc("project created_at", fields.created_at)?;
        time::check_optional_utc("project updated_at", fields.updated_at)?;
        Ok(Self(fields))
    }

    pub fn fields(&self) -> &TodoistProjectFields {
        &self.0
    }

    pub fn into_fields(self) -> TodoistProjectFields {
        self.0
    }
}
