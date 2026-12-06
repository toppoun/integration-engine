//! Todoist data stored by IE. Conversion from Todoist JSON belongs to the Provider layer.

pub mod due;
pub mod project;
pub mod task;

pub use due::{Deadline, Due, DueDate, Duration, DurationUnit};
pub use project::{TodoistProject, TodoistProjectFields, TodoistProjectId};
pub use task::{Priority, TodoistTask, TodoistTaskFields, TodoistTaskId};

use super::DomainError;

fn check_non_empty(field: &'static str, value: &str) -> Result<(), DomainError> {
    if value.is_empty() {
        return Err(DomainError::Empty(field));
    }
    Ok(())
}

fn check_optional_non_empty(field: &'static str, value: Option<&str>) -> Result<(), DomainError> {
    value.map_or(Ok(()), |value| check_non_empty(field, value))
}
