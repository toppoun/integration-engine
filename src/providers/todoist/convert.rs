//! Conversion of decoded pages into Domain values
//! ([Phase 4 spec](../../../docs/phase-4.md), section 6.5).
//!
//! Presence and `null` are checked here, per the Phase 2 tables, and so are the two project
//! forms and the kind of a due date. The meaning of a value is checked by the Domain
//! constructors and parsers, not again here. Strings and vectors move from the DTO into the
//! Domain value without a copy. One failed item fails the page: no partial page is returned.
//!
//! Errors are `todoist.invalid_field` for what this module finds (missing, `null`, a form or
//! combination IE does not accept) and `todoist.invalid_value` for what the Domain rejects. The
//! position is the attribute for a constructor or parser of one attribute, and the object (the
//! item, or its `due`, `deadline` or `duration`) for a constructor that checks several.

use chrono::{DateTime, Utc};

use super::{
    decode::{PageError, PageErrorKind, SafePath, Step},
    dto::{DeadlineDto, DueDto, DurationDto, Field, Object, PageDto, ProjectDto, TaskDto},
};
use crate::domain::{
    DomainError, time,
    todoist::{
        Deadline, Due, DueDate, Duration, DurationUnit, Priority, TodoistProject,
        TodoistProjectFields, TodoistProjectId, TodoistTask, TodoistTaskFields, TodoistTaskId,
    },
};

/// One page as Domain values, in page order, with the `next_cursor` it gave: `None` for an
/// explicit `null`, the last page. Checking the cursor itself is part of paging.
pub(super) struct Page<T> {
    pub(super) items: Vec<T>,
    pub(super) next_cursor: Option<String>,
}

pub(super) fn projects(
    page: PageDto<Object<ProjectDto>>,
) -> Result<Page<TodoistProject>, PageError> {
    let (results, next_cursor) = parts(page)?;
    let items = results
        .into_iter()
        .enumerate()
        .map(|(index, Object(project))| convert_project(project, At::item(index)))
        .collect::<Result<_, _>>()?;
    Ok(Page { items, next_cursor })
}

pub(super) fn tasks(page: PageDto<TaskDto>) -> Result<Page<TodoistTask>, PageError> {
    let (results, next_cursor) = parts(page)?;
    let items = results
        .into_iter()
        .enumerate()
        .map(|(index, task)| convert_task(task, At::item(index)))
        .collect::<Result<_, _>>()?;
    Ok(Page { items, next_cursor })
}

/// `results` must be an array and `next_cursor` a string or an explicit `null` (spec 6.4).
fn parts<T>(page: PageDto<T>) -> Result<(Vec<T>, Option<String>), PageError> {
    let PageDto {
        results,
        next_cursor,
    } = page;
    let Field::Value(results) = results else {
        return Err(PageError::new(
            PageErrorKind::InvalidPage,
            Some(SafePath::new(vec![Step::Key("results")])),
        ));
    };
    let next_cursor = match next_cursor {
        Field::Value(cursor) => Some(cursor),
        Field::Null => None,
        Field::Missing => {
            return Err(PageError::new(
                PageErrorKind::InvalidCursor,
                Some(SafePath::new(vec![Step::Key("next_cursor")])),
            ));
        }
    };
    Ok((results.into_vec(), next_cursor))
}

/// A personal or a workspace project, per the Phase 2 Projects and Inbox tables.
fn convert_project(dto: ProjectDto, at: At) -> Result<TodoistProject, PageError> {
    let ProjectDto {
        id,
        name,
        description,
        color,
        parent_id,
        workspace_id,
        folder_id,
        child_order,
        default_order,
        order_key,
        default_order_key,
        is_collapsed,
        is_favorite,
        is_shared,
        inbox_project,
        is_frozen,
        view_style,
        created_at,
        updated_at,
    } = dto;
    let id = project_id(required(id, at, "id")?, at, "id")?;
    // The two forms are told apart by the presence of `workspace_id`, as the official SDK
    // does (Phase 2). An attribute a form does not define must be absent from it.
    let (parent_id, workspace_id, folder_id, is_inbox) = if workspace_id.is_missing() {
        // Personal: `parent_id` is a string or `null`. `inbox_project` follows the Inbox table:
        // missing is `false`, `null` is an error.
        let parent_id = nullable(parent_id, at, "parent_id")?
            .map(|parent| project_id(parent, at, "parent_id"))
            .transpose()?;
        absent(&folder_id, at, "folder_id")?;
        let is_inbox = match inbox_project {
            Field::Missing => false,
            Field::Value(is_inbox) => is_inbox,
            Field::Null => return Err(at.invalid("inbox_project")),
        };
        (parent_id, None, None, is_inbox)
    } else {
        // Workspace: `workspace_id` is a string, `parent_id` is missing or `null` only and
        // `folder_id` is a string or `null`. `inbox_project`, whatever its value, is an error.
        let workspace_id = required(workspace_id, at, "workspace_id")?;
        if let Field::Value(_) = parent_id {
            return Err(at.invalid("parent_id"));
        }
        let folder_id = nullable(folder_id, at, "folder_id")?;
        absent(&inbox_project, at, "inbox_project")?;
        (None, Some(workspace_id), folder_id, false)
    };
    let fields = TodoistProjectFields {
        id,
        name: required(name, at, "name")?,
        description: required(description, at, "description")?,
        color: required(color, at, "color")?,
        parent_id,
        workspace_id,
        folder_id,
        child_order: required(child_order, at, "child_order")?,
        default_order: required(default_order, at, "default_order")?,
        order_key: nullable(order_key, at, "order_key")?,
        default_order_key: nullable(default_order_key, at, "default_order_key")?,
        is_collapsed: required(is_collapsed, at, "is_collapsed")?,
        is_favorite: required(is_favorite, at, "is_favorite")?,
        is_shared: required(is_shared, at, "is_shared")?,
        is_inbox,
        is_frozen: required(is_frozen, at, "is_frozen")?,
        view_style: required(view_style, at, "view_style")?,
        created_at: timestamp(created_at, at, "created_at", "project created_at")?,
        updated_at: timestamp(updated_at, at, "updated_at", "project updated_at")?,
    };
    TodoistProject::new(fields).map_err(|error| at.rejected_object(error))
}

/// An active task, per the Phase 2 Tasks table: every attribute is required, some may be
/// `null`.
fn convert_task(dto: TaskDto, at: At) -> Result<TodoistTask, PageError> {
    let TaskDto {
        id,
        content,
        description,
        priority,
        labels,
        project_id: task_project_id,
        section_id,
        parent_id,
        child_order,
        day_order,
        order_key,
        is_collapsed,
        user_id,
        added_by_uid,
        assigned_by_uid,
        responsible_uid,
        added_at,
        updated_at,
        due,
        deadline,
        duration,
    } = dto;
    let fields = TodoistTaskFields {
        id: task_id(required(id, at, "id")?, at, "id")?,
        content: required(content, at, "content")?,
        description: required(description, at, "description")?,
        priority: Priority::new(required(priority, at, "priority")?)
            .map_err(|error| at.rejected("priority", error))?,
        labels: required(labels, at, "labels")?,
        project_id: project_id(
            required(task_project_id, at, "project_id")?,
            at,
            "project_id",
        )?,
        section_id: nullable(section_id, at, "section_id")?,
        parent_id: nullable(parent_id, at, "parent_id")?
            .map(|parent| task_id(parent, at, "parent_id"))
            .transpose()?,
        child_order: required(child_order, at, "child_order")?,
        day_order: required(day_order, at, "day_order")?,
        order_key: nullable(order_key, at, "order_key")?,
        is_collapsed: required(is_collapsed, at, "is_collapsed")?,
        user_id: required(user_id, at, "user_id")?,
        added_by_uid: nullable(added_by_uid, at, "added_by_uid")?,
        assigned_by_uid: nullable(assigned_by_uid, at, "assigned_by_uid")?,
        responsible_uid: nullable(responsible_uid, at, "responsible_uid")?,
        added_at: timestamp(added_at, at, "added_at", "task added_at")?,
        updated_at: timestamp(updated_at, at, "updated_at", "task updated_at")?,
        due: nullable(due, at, "due")?
            .map(|Object(due)| convert_due(due, at.inside("due")))
            .transpose()?,
        deadline: nullable(deadline, at, "deadline")?
            .map(|Object(deadline)| convert_deadline(deadline, at.inside("deadline")))
            .transpose()?,
        duration: nullable(duration, at, "duration")?
            .map(|Object(duration)| convert_duration(duration, at.inside("duration")))
            .transpose()?,
    };
    TodoistTask::new(fields).map_err(|error| at.rejected_object(error))
}

/// A due date. Its kind comes from `timezone` and whether `date` has a time (spec 6.5):
///
/// | `timezone` | `date` has a time | Kind |
/// | --- | --- | --- |
/// | a string | — | Fixed: `date` has an upper-case `T` and ends with an upper-case `Z` [Q-13, B4-1] |
/// | `null` | yes | Floating |
/// | missing | yes | error: only Date may omit `timezone` |
/// | `null` or missing | no | Date |
///
/// Todoist writes the time after a `T`, so a `date` without one can only be a date. The
/// Domain parser of each kind then checks the whole text.
fn convert_due(dto: DueDto, at: At) -> Result<Due, PageError> {
    let DueDto {
        date,
        timezone,
        is_recurring,
        string,
        lang,
    } = dto;
    let text = required(date, at, "date")?;
    let has_time = text.contains('T');
    let date = match (timezone, has_time) {
        (Field::Value(timezone), _) => {
            // The common RFC 3339 parser accepts any offset and a `t` or a space between the
            // date and the time, as other attributes need. A Fixed due date is a UTC instant
            // written with an upper-case `T` and a trailing upper-case `Z`, so the other
            // separators, `+00:00`, a lower-case `z` and other offsets stop here.
            if !is_fixed_form(&text) {
                return Err(at.invalid("date"));
            }
            let instant = time::parse_rfc3339_utc("due.date", &text)
                .map_err(|error| at.rejected("date", error))?;
            DueDate::Fixed {
                at: instant,
                timezone,
            }
        }
        (Field::Null, true) => DueDate::Floating(
            time::parse_local_datetime("due.date", &text)
                .map_err(|error| at.rejected("date", error))?,
        ),
        (Field::Missing, true) => return Err(at.invalid("timezone")),
        (Field::Null | Field::Missing, false) => DueDate::Date(
            time::parse_date("due.date", &text).map_err(|error| at.rejected("date", error))?,
        ),
    };
    let is_recurring = required(is_recurring, at, "is_recurring")?;
    let string = required(string, at, "string")?;
    Due::new(date, is_recurring, string, optional(lang)).map_err(|error| at.rejected_object(error))
}

/// Whether a Fixed due date has the separator and the zone IE accepts: an upper-case `T`
/// between the date and the time and an upper-case `Z` at the end [Q-13, B4-1]. The full
/// date of RFC 3339 has exactly ten bytes (`YYYY-MM-DD`), so the separator of any text the
/// RFC 3339 parser accepts is the eleventh byte. The rest of the form, the precision and the
/// range are left to that parser.
fn is_fixed_form(text: &str) -> bool {
    text.as_bytes().get(10) == Some(&b'T') && text.ends_with('Z')
}

/// A deadline: a date, and a language that may be missing or `null`.
fn convert_deadline(dto: DeadlineDto, at: At) -> Result<Deadline, PageError> {
    let DeadlineDto { date, lang } = dto;
    let date = time::parse_date("deadline.date", &required(date, at, "date")?)
        .map_err(|error| at.rejected("date", error))?;
    Deadline::new(date, optional(lang)).map_err(|error| at.rejected_object(error))
}

/// A duration: both the amount and the unit are required.
fn convert_duration(dto: DurationDto, at: At) -> Result<Duration, PageError> {
    let DurationDto { amount, unit } = dto;
    let amount = required(amount, at, "amount")?;
    let unit = required(unit, at, "unit")?
        .parse::<DurationUnit>()
        .map_err(|error| at.rejected("unit", error))?;
    Duration::new(amount, unit).map_err(|error| at.rejected_object(error))
}

/// A required attribute that may not be `null`.
fn required<T>(field: Field<T>, at: At, name: &'static str) -> Result<T, PageError> {
    match field {
        Field::Value(value) => Ok(value),
        Field::Missing | Field::Null => Err(at.invalid(name)),
    }
}

/// A required attribute that may be `null`.
fn nullable<T>(field: Field<T>, at: At, name: &'static str) -> Result<Option<T>, PageError> {
    match field {
        Field::Value(value) => Ok(Some(value)),
        Field::Null => Ok(None),
        Field::Missing => Err(at.invalid(name)),
    }
}

/// An attribute that may be missing or `null`: the `lang` of a due date or a deadline.
fn optional<T>(field: Field<T>) -> Option<T> {
    match field {
        Field::Value(value) => Some(value),
        Field::Missing | Field::Null => None,
    }
}

/// An attribute the object's form does not define: present with any value, it is an error.
fn absent<T>(field: &Field<T>, at: At, name: &'static str) -> Result<(), PageError> {
    if field.is_missing() {
        Ok(())
    } else {
        Err(at.invalid(name))
    }
}

/// An RFC 3339 date and time or `null`, parsed by the common parser.
fn timestamp(
    field: Field<String>,
    at: At,
    name: &'static str,
    domain_field: &'static str,
) -> Result<Option<DateTime<Utc>>, PageError> {
    nullable(field, at, name)?
        .map(|text| time::parse_rfc3339_utc(domain_field, &text))
        .transpose()
        .map_err(|error| at.rejected(name, error))
}

fn project_id(value: String, at: At, name: &'static str) -> Result<TodoistProjectId, PageError> {
    TodoistProjectId::new(value).map_err(|error| at.rejected(name, error))
}

fn task_id(value: String, at: At, name: &'static str) -> Result<TodoistTaskId, PageError> {
    TodoistTaskId::new(value).map_err(|error| at.rejected(name, error))
}

/// Where an attribute of one item is: `results[index]`, or inside its `due`, `deadline` or
/// `duration`. The path is built only when an error is returned.
#[derive(Clone, Copy)]
struct At {
    index: usize,
    object: Option<&'static str>,
}

impl At {
    fn item(index: usize) -> Self {
        Self {
            index,
            object: None,
        }
    }

    fn inside(self, object: &'static str) -> Self {
        Self {
            object: Some(object),
            ..self
        }
    }

    fn path(self, name: Option<&'static str>) -> SafePath {
        let steps = [
            Some(Step::Key("results")),
            Some(Step::Index(self.index)),
            self.object.map(Step::Key),
            name.map(Step::Key),
        ];
        SafePath::new(steps.into_iter().flatten().collect())
    }

    /// The attribute is missing, `null` where not allowed, or in a form or combination IE
    /// does not accept.
    fn invalid(self, name: &'static str) -> PageError {
        PageError::new(PageErrorKind::InvalidField, Some(self.path(Some(name))))
    }

    /// A Domain constructor or parser of this one attribute rejected it.
    fn rejected(self, name: &'static str, error: DomainError) -> PageError {
        PageError::rejected(self.path(Some(name)), error)
    }

    /// A Domain constructor that checks several attributes of the object rejected it.
    fn rejected_object(self, error: DomainError) -> PageError {
        PageError::rejected(self.path(None), error)
    }
}

#[cfg(test)]
mod tests;
