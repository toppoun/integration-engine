//! Fixtures for the Todoist provider tests: valid items as JSON values, to change one attribute
//! at a time, pages built from them, and the two steps run together.

use serde_json::{Map, Value, json};

use super::{
    convert::{self, Page},
    decode::{self, LabelBudget, PageError, PageErrorKind},
};
use crate::domain::todoist::{TodoistProject, TodoistTask};

/// A personal project, with attributes IE does not store, as the API returns them.
pub(super) fn personal_project() -> Value {
    json!({
        "id": "2203306141",
        "name": "Inbox",
        "description": "",
        "color": "charcoal",
        "parent_id": null,
        "child_order": 0,
        "default_order": 0,
        "order_key": null,
        "default_order_key": null,
        "is_collapsed": false,
        "is_favorite": false,
        "is_shared": false,
        "inbox_project": true,
        "is_frozen": false,
        "view_style": "list",
        "created_at": "2026-12-01T09:00:00.000000Z",
        "updated_at": "2026-12-02T09:00:00.123456Z",
        "can_assign_tasks": false,
        "creator_uid": "2671355",
        "access": {"visibility": "restricted", "configuration": {}},
    })
}

/// A workspace project directly in its workspace: no `inbox_project`, `folder_id` is `null`.
pub(super) fn workspace_project() -> Value {
    json!({
        "id": "6Jf8VQXxpwv56VQ7",
        "name": "Shared",
        "description": "Team work",
        "color": "blue",
        "parent_id": null,
        "workspace_id": "31",
        "folder_id": null,
        "child_order": 3,
        "default_order": -1,
        "order_key": "a0",
        "default_order_key": "b1",
        "is_collapsed": true,
        "is_favorite": true,
        "is_shared": true,
        "is_frozen": false,
        "view_style": "board",
        "created_at": null,
        "updated_at": "2026-12-02T18:00:00+09:00",
        "status": "IN_PROGRESS",
        "is_invite_only": false,
    })
}

/// A task without due date, deadline or duration, with attributes IE does not store.
pub(super) fn task() -> Value {
    json!({
        "id": "6X7rM8997g3RQmvh",
        "content": "Buy milk",
        "description": "",
        "priority": 1,
        "labels": [],
        "project_id": "2203306141",
        "section_id": null,
        "parent_id": null,
        "child_order": 1,
        "day_order": -1,
        "order_key": null,
        "is_collapsed": false,
        "user_id": "2671355",
        "added_by_uid": "2671355",
        "assigned_by_uid": null,
        "responsible_uid": null,
        "added_at": "2026-12-01T09:00:00.000000Z",
        "updated_at": null,
        "due": null,
        "deadline": null,
        "duration": null,
        "checked": false,
        "note_count": 0,
    })
}

/// `value` with the attribute `name` set to `attribute`.
pub(super) fn with(mut value: Value, name: &str, attribute: Value) -> Value {
    object(&mut value).insert(name.into(), attribute);
    value
}

/// `value` without `name`.
pub(super) fn without(mut value: Value, name: &str) -> Value {
    object(&mut value).remove(name);
    value
}

fn object(value: &mut Value) -> &mut Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("the fixture is an object"),
    }
}

pub(super) fn page(results: impl IntoIterator<Item = Value>, next_cursor: Value) -> Vec<u8> {
    let results: Vec<Value> = results.into_iter().collect();
    serde_json::to_vec(&json!({"results": results, "next_cursor": next_cursor})).unwrap()
}

/// A last page (`next_cursor` is `null`) with one item.
pub(super) fn one(item: Value) -> Vec<u8> {
    page([item], Value::Null)
}

/// A Tasks page with one task per count, each with that many empty labels. Built as text, since
/// a million labels as `Value`s would be slow.
pub(super) fn tasks_with_labels(counts: &[usize]) -> Vec<u8> {
    const MARK: &str = "\"@LABELS@\"";
    let template = serde_json::to_string(&with(task(), "labels", json!("@LABELS@"))).unwrap();
    let (before, after) = template.split_once(MARK).unwrap();
    let mut body = String::from(r#"{"next_cursor":null,"results":["#);
    for (index, &count) in counts.iter().enumerate() {
        if index > 0 {
            body.push(',');
        }
        body.push_str(before);
        body.push('[');
        for label in 0..count {
            body.push_str(if label == 0 { "\"\"" } else { ",\"\"" });
        }
        body.push(']');
        body.push_str(after);
    }
    body.push_str("]}");
    body.into_bytes()
}

/// Decodes and converts a Projects page.
pub(super) fn projects(body: &[u8]) -> Result<Page<TodoistProject>, PageError> {
    convert::projects(decode::projects(body)?)
}

/// Decodes and converts a Tasks page with a budget of its own.
pub(super) fn tasks(body: &[u8]) -> Result<Page<TodoistTask>, PageError> {
    let budget = LabelBudget::new();
    convert::tasks(decode::tasks(body, &budget)?)
}

/// The error of a result whose value has no `Debug` to `unwrap_err` with.
pub(super) fn failure<T>(result: Result<T, PageError>) -> PageError {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(error) => error,
    }
}

/// The value of a result whose error is reported with its code and position.
pub(super) fn success<T>(result: Result<T, PageError>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{} at {}", error.code(), shown(&error)),
    }
}

/// The error's position as text, empty when it has none.
pub(super) fn shown(error: &PageError) -> String {
    error
        .position()
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// Asserts the kind and the position of a failure.
#[track_caller]
pub(super) fn assert_fails<T>(result: Result<T, PageError>, kind: PageErrorKind, position: &str) {
    let error = failure(result);
    assert_eq!(
        (error.kind(), shown(&error).as_str()),
        (kind, position),
        "{error}"
    );
}
