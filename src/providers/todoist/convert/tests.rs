//! Conversion to Domain values (spec 6.5, 10.2: DTO, conversion): every row of the Phase 2
//! Projects, Inbox, Tasks and Due, Deadline and Duration tables, the kinds of a due date, no
//! partial page, and strings that move without a copy.

use std::error::Error as _;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde_json::{Value, json};

use crate::{
    domain::{
        DomainError,
        todoist::{
            Deadline, Due, DueDate, Duration, DurationUnit, Priority, TodoistProject,
            TodoistProjectFields, TodoistProjectId, TodoistTask, TodoistTaskFields, TodoistTaskId,
        },
    },
    providers::todoist::{
        convert,
        decode::{self, LabelBudget, PageError, PageErrorKind},
        dto::Field,
        test_support::{
            assert_fails, failure, one, page, personal_project, projects, shown, success, task,
            tasks, with, without, workspace_project,
        },
    },
};

fn utc(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().to_utc()
}

fn local(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap()
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn project(item: Value) -> Result<TodoistProject, PageError> {
    projects(&one(item)).map(|page| page.items.into_iter().next().unwrap())
}

fn task_of(item: Value) -> Result<TodoistTask, PageError> {
    tasks(&one(item)).map(|page| page.items.into_iter().next().unwrap())
}

/// A task with its `name` object (`due`, `deadline` or `duration`) set to `object`.
fn task_with(name: &str, object: Value) -> Result<TodoistTask, PageError> {
    task_of(with(task(), name, object))
}

/// Asserts a Domain rejection: `todoist.invalid_value` at `position`, with the `DomainError`
/// as the source.
#[track_caller]
fn assert_rejected<T>(result: Result<T, PageError>, position: &str, expected: DomainError) {
    let error = failure(result);
    assert_eq!(
        (error.kind(), shown(&error).as_str()),
        (PageErrorKind::InvalidValue, position),
        "{error}"
    );
    let source = error
        .source()
        .and_then(|source| source.downcast_ref::<DomainError>());
    assert_eq!(source, Some(&expected));
}

fn due(date: &str, timezone: Option<Value>) -> Value {
    let due = json!({"date": date, "is_recurring": false, "string": "every day", "lang": "en"});
    match timezone {
        Some(timezone) => with(due, "timezone", timezone),
        None => due,
    }
}

fn due_date(item: Result<TodoistTask, PageError>) -> DueDate {
    success(item).fields().due.as_ref().unwrap().date().clone()
}

// Projects

#[test]
fn a_personal_project_keeps_every_attribute() {
    let page = success(projects(&page([personal_project()], json!("CURSOR-1"))));
    assert_eq!(page.next_cursor.as_deref(), Some("CURSOR-1"));
    assert_eq!(page.items.len(), 1);
    let expected = TodoistProjectFields {
        id: TodoistProjectId::new("2203306141".into()).unwrap(),
        name: "Inbox".into(),
        description: String::new(),
        color: "charcoal".into(),
        parent_id: None,
        workspace_id: None,
        folder_id: None,
        child_order: 0,
        default_order: 0,
        order_key: None,
        default_order_key: None,
        is_collapsed: false,
        is_favorite: false,
        is_shared: false,
        is_inbox: true,
        is_frozen: false,
        view_style: "list".into(),
        created_at: Some(utc("2026-12-01T09:00:00Z")),
        updated_at: Some(utc("2026-12-02T09:00:00.123456Z")),
    };
    assert_eq!(page.items[0].fields(), &expected);

    let mut item = personal_project();
    for (name, value) in [
        ("parent_id", json!("2203306140")),
        ("order_key", json!("a0")),
        ("default_order_key", json!("")),
        ("is_collapsed", json!(true)),
        ("is_favorite", json!(true)),
        ("is_shared", json!(true)),
        ("is_frozen", json!(true)),
        ("created_at", Value::Null),
        ("updated_at", Value::Null),
    ] {
        item = with(item, name, value);
    }
    let fields = success(project(item)).into_fields();
    assert_eq!(
        fields.parent_id,
        Some(TodoistProjectId::new("2203306140".into()).unwrap())
    );
    assert_eq!(fields.order_key.as_deref(), Some("a0"));
    assert_eq!(fields.default_order_key.as_deref(), Some(""));
    assert!(fields.is_collapsed && fields.is_favorite && fields.is_shared && fields.is_frozen);
    assert_eq!((fields.created_at, fields.updated_at), (None, None));
}

/// A workspace project's time with an offset becomes the same instant in UTC.
#[test]
fn a_workspace_project_keeps_every_attribute() {
    let expected = TodoistProjectFields {
        id: TodoistProjectId::new("6Jf8VQXxpwv56VQ7".into()).unwrap(),
        name: "Shared".into(),
        description: "Team work".into(),
        color: "blue".into(),
        parent_id: None,
        workspace_id: Some("31".into()),
        folder_id: None,
        child_order: 3,
        default_order: -1,
        order_key: Some("a0".into()),
        default_order_key: Some("b1".into()),
        is_collapsed: true,
        is_favorite: true,
        is_shared: true,
        is_inbox: false,
        is_frozen: false,
        view_style: "board".into(),
        created_at: None,
        updated_at: Some(utc("2026-12-02T09:00:00Z")),
    };
    assert_eq!(success(project(workspace_project())).fields(), &expected);
    let fields =
        success(project(with(workspace_project(), "folder_id", json!("77")))).into_fields();
    assert_eq!(fields.folder_id.as_deref(), Some("77"));
}

/// The Phase 2 Inbox table, row by row.
#[test]
fn the_inbox_table_row_by_row() {
    let is_inbox = |item| success(project(item)).fields().is_inbox;
    // Personal: true, false, missing.
    assert!(is_inbox(with(
        personal_project(),
        "inbox_project",
        json!(true)
    )));
    assert!(!is_inbox(with(
        personal_project(),
        "inbox_project",
        json!(false)
    )));
    assert!(!is_inbox(without(personal_project(), "inbox_project")));
    // Personal: an explicit null or a value of another type.
    for value in [
        Value::Null,
        json!("true"),
        json!(1),
        json!(0),
        json!([]),
        json!({}),
    ] {
        assert_fails(
            project(with(personal_project(), "inbox_project", value)),
            PageErrorKind::InvalidField,
            "results[0].inbox_project",
        );
    }
    // Workspace: missing.
    assert!(!is_inbox(workspace_project()));
    // Workspace: present, whatever the value.
    for value in [json!(true), json!(false), Value::Null, json!("x")] {
        assert_fails(
            project(with(workspace_project(), "inbox_project", value)),
            PageErrorKind::InvalidField,
            "results[0].inbox_project",
        );
    }
}

const PROJECT_REQUIRED: [&str; 11] = [
    "id",
    "name",
    "description",
    "color",
    "child_order",
    "default_order",
    "is_collapsed",
    "is_favorite",
    "is_shared",
    "is_frozen",
    "view_style",
];

#[test]
fn required_project_attributes_are_present_and_not_null() {
    for fixture in [personal_project(), workspace_project()] {
        for name in PROJECT_REQUIRED {
            let position = format!("results[0].{name}");
            assert_fails(
                project(without(fixture.clone(), name)),
                PageErrorKind::InvalidField,
                &position,
            );
            assert_fails(
                project(with(fixture.clone(), name, Value::Null)),
                PageErrorKind::InvalidField,
                &position,
            );
        }
    }
    // The workspace form's own required string.
    assert_fails(
        project(with(workspace_project(), "workspace_id", Value::Null)),
        PageErrorKind::InvalidField,
        "results[0].workspace_id",
    );
}

/// Attributes that are required but may be `null`: `null` is `None`, missing is an error.
#[test]
fn nullable_project_attributes_are_present() {
    let cases = [
        (personal_project(), "order_key"),
        (personal_project(), "default_order_key"),
        (personal_project(), "created_at"),
        (personal_project(), "updated_at"),
        (personal_project(), "parent_id"),
        (workspace_project(), "order_key"),
        (workspace_project(), "default_order_key"),
        (workspace_project(), "created_at"),
        (workspace_project(), "updated_at"),
        (workspace_project(), "folder_id"),
    ];
    for (fixture, name) in cases {
        assert_fails(
            project(without(fixture.clone(), name)),
            PageErrorKind::InvalidField,
            &format!("results[0].{name}"),
        );
        let fields = success(project(with(fixture, name, Value::Null))).into_fields();
        let stored = match name {
            "order_key" => fields.order_key.is_none(),
            "default_order_key" => fields.default_order_key.is_none(),
            "created_at" => fields.created_at.is_none(),
            "updated_at" => fields.updated_at.is_none(),
            "parent_id" => fields.parent_id.is_none(),
            "folder_id" => fields.folder_id.is_none(),
            _ => unreachable!(),
        };
        assert!(stored, "{name}");
    }
}

/// B4-2: a personal project has no `folder_id`. Only its absence is accepted: present, even as
/// `null` or an empty string, it is `todoist.invalid_field` at the attribute. A workspace
/// project keeps its contract: `folder_id` is required, a string or `null`.
#[test]
fn a_personal_project_has_no_folder_id() {
    let personal = personal_project();
    assert!(personal.get("folder_id").is_none());
    assert_eq!(success(project(personal)).fields().folder_id, None);
    for value in [Value::Null, json!("77"), json!(""), json!(77), json!({})] {
        assert_fails(
            project(with(personal_project(), "folder_id", value)),
            PageErrorKind::InvalidField,
            "results[0].folder_id",
        );
    }
    assert_fails(
        project(without(workspace_project(), "folder_id")),
        PageErrorKind::InvalidField,
        "results[0].folder_id",
    );
    assert_eq!(
        success(project(workspace_project())).fields().folder_id,
        None
    );
    let folder = with(workspace_project(), "folder_id", json!("77"));
    assert_eq!(
        success(project(folder)).fields().folder_id.as_deref(),
        Some("77")
    );
}

/// Each form allows only its own attributes: a workspace project's `parent_id` is missing or
/// `null` only (the personal `folder_id` has its own test above).
#[test]
fn each_project_form_has_its_own_attributes() {
    for parent in [
        without(workspace_project(), "parent_id"),
        with(workspace_project(), "parent_id", Value::Null),
    ] {
        assert_eq!(success(project(parent)).fields().parent_id, None);
    }
    assert_fails(
        project(with(workspace_project(), "parent_id", json!("2203306140"))),
        PageErrorKind::InvalidField,
        "results[0].parent_id",
    );
    // `workspace_id` makes the form: a personal project with one is a workspace project,
    // which needs `folder_id` and does not allow `inbox_project`.
    let item = with(personal_project(), "workspace_id", json!("31"));
    assert_fails(
        project(item.clone()),
        PageErrorKind::InvalidField,
        "results[0].folder_id",
    );
    assert_fails(
        project(with(item, "folder_id", Value::Null)),
        PageErrorKind::InvalidField,
        "results[0].inbox_project",
    );
}

#[test]
fn project_attributes_of_another_type_are_rejected() {
    let strings = [
        "id",
        "name",
        "description",
        "color",
        "order_key",
        "default_order_key",
        "view_style",
        "created_at",
        "updated_at",
    ];
    for name in strings {
        for value in [json!(1), json!(true), json!([]), json!({})] {
            for fixture in [personal_project(), workspace_project()] {
                assert_fails(
                    project(with(fixture, name, value.clone())),
                    PageErrorKind::InvalidField,
                    &format!("results[0].{name}"),
                );
            }
        }
    }
    for (fixture, name) in [
        (personal_project(), "parent_id"),
        (workspace_project(), "workspace_id"),
        (workspace_project(), "folder_id"),
    ] {
        for value in [json!(31), json!(true), json!(["31"])] {
            assert_fails(
                project(with(fixture.clone(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
    for name in ["child_order", "default_order"] {
        for value in [
            json!("1"),
            json!(1.0),
            json!(1.5),
            json!(1e3),
            json!(true),
            json!(i64::from(i32::MAX) + 1),
            json!(i64::from(i32::MIN) - 1),
            json!(u64::MAX),
        ] {
            assert_fails(
                project(with(personal_project(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
    for name in ["is_collapsed", "is_favorite", "is_shared", "is_frozen"] {
        for value in [json!(0), json!(1), json!("true"), json!([])] {
            assert_fails(
                project(with(personal_project(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
}

/// Integers are kept over the whole `i32` range; empty strings are kept where the Domain
/// allows them.
#[test]
fn project_values_are_kept_as_given() {
    for (value, expected) in [(json!(i32::MIN), i32::MIN), (json!(i32::MAX), i32::MAX)] {
        let item = with(
            with(personal_project(), "child_order", value.clone()),
            "default_order",
            value,
        );
        let fields = success(project(item)).into_fields();
        assert_eq!(
            (fields.child_order, fields.default_order),
            (expected, expected)
        );
    }
    let mut item = personal_project();
    for name in ["name", "description", "color", "view_style"] {
        item = with(item, name, json!(""));
    }
    let fields = success(project(item)).into_fields();
    assert_eq!(
        [
            fields.name,
            fields.description,
            fields.color,
            fields.view_style
        ],
        ["", "", "", ""]
    );
}

#[test]
fn project_values_are_checked_by_the_domain() {
    assert_rejected(
        project(with(personal_project(), "id", json!(""))),
        "results[0].id",
        DomainError::Empty("project ID"),
    );
    assert_rejected(
        project(with(personal_project(), "parent_id", json!(""))),
        "results[0].parent_id",
        DomainError::Empty("project ID"),
    );
    assert_rejected(
        project(with(workspace_project(), "workspace_id", json!(""))),
        "results[0]",
        DomainError::Empty("workspace ID"),
    );
    assert_rejected(
        project(with(workspace_project(), "folder_id", json!(""))),
        "results[0]",
        DomainError::Empty("folder ID"),
    );
    for (name, field) in [
        ("created_at", "project created_at"),
        ("updated_at", "project updated_at"),
    ] {
        let position = format!("results[0].{name}");
        for (text, expected) in [
            ("2026-12-01", DomainError::Rfc3339(field)),
            ("tomorrow", DomainError::Rfc3339(field)),
            (
                "2026-12-01T09:00:00.0000001Z",
                DomainError::SubMicrosecond(field),
            ),
            (
                "2026-12-01T09:00:00.0000000001Z",
                DomainError::FractionDigits(field),
            ),
            ("2016-12-31T23:59:60Z", DomainError::LeapSecond(field)),
        ] {
            assert_rejected(
                project(with(personal_project(), name, json!(text))),
                &position,
                expected,
            );
        }
    }
}

// Tasks

#[test]
fn a_task_keeps_every_attribute() {
    let item = json!({
        "id": "6X7rM8997g3RQmvh",
        "content": "Buy milk",
        "description": "Two litres",
        "priority": 4,
        "labels": ["NULL", "", "家事", "a b"],
        "project_id": "2203306141",
        "section_id": "7025",
        "parent_id": "6X7rfFVPjhvv84XG",
        "child_order": 2,
        "day_order": -1,
        "order_key": "a0",
        "is_collapsed": true,
        "user_id": "2671355",
        "added_by_uid": "2671355",
        "assigned_by_uid": "2671362",
        "responsible_uid": "2671362",
        "added_at": "2026-12-01T09:00:00.000001Z",
        "updated_at": "2026-12-01T18:00:00+09:00",
        "due": {"date": "2026-12-15", "timezone": null, "is_recurring": true, "string": "every day", "lang": "en"},
        "deadline": {"date": "2026-12-20", "lang": "ja"},
        "duration": {"amount": 30, "unit": "minute"},
    });
    let page = success(tasks(&page([item], Value::Null)));
    assert_eq!(page.next_cursor, None);
    let expected = TodoistTaskFields {
        id: TodoistTaskId::new("6X7rM8997g3RQmvh".into()).unwrap(),
        content: "Buy milk".into(),
        description: "Two litres".into(),
        priority: Priority::new(4).unwrap(),
        labels: vec!["NULL".into(), String::new(), "家事".into(), "a b".into()],
        project_id: TodoistProjectId::new("2203306141".into()).unwrap(),
        section_id: Some("7025".into()),
        parent_id: Some(TodoistTaskId::new("6X7rfFVPjhvv84XG".into()).unwrap()),
        child_order: 2,
        day_order: -1,
        order_key: Some("a0".into()),
        is_collapsed: true,
        user_id: "2671355".into(),
        added_by_uid: Some("2671355".into()),
        assigned_by_uid: Some("2671362".into()),
        responsible_uid: Some("2671362".into()),
        added_at: Some(utc("2026-12-01T09:00:00.000001Z")),
        updated_at: Some(utc("2026-12-01T09:00:00Z")),
        due: Some(
            Due::new(
                DueDate::Date(date(2026, 12, 15)),
                true,
                "every day".into(),
                Some("en".into()),
            )
            .unwrap(),
        ),
        deadline: Some(Deadline::new(date(2026, 12, 20), Some("ja".into())).unwrap()),
        duration: Some(Duration::new(30, DurationUnit::Minute).unwrap()),
    };
    assert_eq!(page.items[0].fields(), &expected);
}

const TASK_REQUIRED: [&str; 10] = [
    "id",
    "content",
    "description",
    "priority",
    "labels",
    "project_id",
    "child_order",
    "day_order",
    "is_collapsed",
    "user_id",
];

const TASK_NULLABLE: [&str; 11] = [
    "section_id",
    "parent_id",
    "order_key",
    "added_by_uid",
    "assigned_by_uid",
    "responsible_uid",
    "added_at",
    "updated_at",
    "due",
    "deadline",
    "duration",
];

#[test]
fn required_task_attributes_are_present_and_not_null() {
    for name in TASK_REQUIRED {
        let position = format!("results[0].{name}");
        assert_fails(
            task_of(without(task(), name)),
            PageErrorKind::InvalidField,
            &position,
        );
        assert_fails(
            task_of(with(task(), name, Value::Null)),
            PageErrorKind::InvalidField,
            &position,
        );
    }
}

/// Every Tasks attribute is required; these may be `null`, which is `None`.
#[test]
fn nullable_task_attributes_are_present() {
    for name in TASK_NULLABLE {
        assert_fails(
            task_of(without(task(), name)),
            PageErrorKind::InvalidField,
            &format!("results[0].{name}"),
        );
        let fields = success(task_of(with(task(), name, Value::Null))).into_fields();
        let stored = match name {
            "section_id" => fields.section_id.is_none(),
            "parent_id" => fields.parent_id.is_none(),
            "order_key" => fields.order_key.is_none(),
            "added_by_uid" => fields.added_by_uid.is_none(),
            "assigned_by_uid" => fields.assigned_by_uid.is_none(),
            "responsible_uid" => fields.responsible_uid.is_none(),
            "added_at" => fields.added_at.is_none(),
            "updated_at" => fields.updated_at.is_none(),
            "due" => fields.due.is_none(),
            "deadline" => fields.deadline.is_none(),
            "duration" => fields.duration.is_none(),
            _ => unreachable!(),
        };
        assert!(stored, "{name}");
    }
}

#[test]
fn task_attributes_of_another_type_are_rejected() {
    let strings = [
        "id",
        "content",
        "description",
        "project_id",
        "section_id",
        "parent_id",
        "order_key",
        "user_id",
        "added_by_uid",
        "assigned_by_uid",
        "responsible_uid",
        "added_at",
        "updated_at",
    ];
    for name in strings {
        for value in [json!(1), json!(true), json!([]), json!({})] {
            assert_fails(
                task_of(with(task(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
    let integers = [
        ("priority", i64::from(i16::MAX) + 1, i64::from(i16::MIN) - 1),
        (
            "child_order",
            i64::from(i32::MAX) + 1,
            i64::from(i32::MIN) - 1,
        ),
        (
            "day_order",
            i64::from(i32::MAX) + 1,
            i64::from(i32::MIN) - 1,
        ),
    ];
    for (name, above, below) in integers {
        for value in [
            json!("1"),
            json!(1.0),
            json!(1.5),
            json!(true),
            json!(above),
            json!(below),
        ] {
            assert_fails(
                task_of(with(task(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
    for value in [json!(0), json!(1), json!("false"), json!([])] {
        assert_fails(
            task_of(with(task(), "is_collapsed", value)),
            PageErrorKind::InvalidField,
            "results[0].is_collapsed",
        );
    }
    for name in ["due", "deadline", "duration"] {
        for value in [json!(1), json!("x"), json!(true), json!([])] {
            assert_fails(
                task_of(with(task(), name, value)),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
}

#[test]
fn task_values_are_kept_as_given() {
    for value in 1..=4 {
        let fields = success(task_of(with(task(), "priority", json!(value)))).into_fields();
        assert_eq!(fields.priority.get(), value);
    }
    for (value, expected) in [(json!(i32::MIN), i32::MIN), (json!(i32::MAX), i32::MAX)] {
        let item = with(
            with(task(), "child_order", value.clone()),
            "day_order",
            value,
        );
        let fields = success(task_of(item)).into_fields();
        assert_eq!((fields.child_order, fields.day_order), (expected, expected));
    }
    let fields = success(task_of(with(
        with(task(), "content", json!("")),
        "order_key",
        json!(""),
    )))
    .into_fields();
    assert_eq!(
        (fields.content.as_str(), fields.order_key.as_deref()),
        ("", Some(""))
    );
}

#[test]
fn task_values_are_checked_by_the_domain() {
    assert_rejected(
        task_of(with(task(), "id", json!(""))),
        "results[0].id",
        DomainError::Empty("task ID"),
    );
    assert_rejected(
        task_of(with(task(), "parent_id", json!(""))),
        "results[0].parent_id",
        DomainError::Empty("task ID"),
    );
    assert_rejected(
        task_of(with(task(), "project_id", json!(""))),
        "results[0].project_id",
        DomainError::Empty("project ID"),
    );
    for value in [0, 5, -1, i16::MAX, i16::MIN] {
        assert_rejected(
            task_of(with(task(), "priority", json!(value))),
            "results[0].priority",
            DomainError::Priority,
        );
    }
    for (name, field) in [
        ("user_id", "user ID"),
        ("section_id", "section ID"),
        ("added_by_uid", "added_by_uid"),
        ("assigned_by_uid", "assigned_by_uid"),
        ("responsible_uid", "responsible_uid"),
    ] {
        assert_rejected(
            task_of(with(task(), name, json!(""))),
            "results[0]",
            DomainError::Empty(field),
        );
    }
    for (name, field) in [
        ("added_at", "task added_at"),
        ("updated_at", "task updated_at"),
    ] {
        assert_rejected(
            task_of(with(task(), name, json!("2026-12-01T09:00"))),
            &format!("results[0].{name}"),
            DomainError::Rfc3339(field),
        );
    }
}

// Due, Deadline and Duration

/// The kinds of a due date (spec 6.5), each with and without `lang`.
#[test]
fn due_kinds_follow_the_decision_table() {
    for timezone in [Some(Value::Null), None] {
        assert_eq!(
            due_date(task_with("due", due("2026-12-15", timezone))),
            DueDate::Date(date(2026, 12, 15))
        );
    }
    assert_eq!(
        due_date(task_with(
            "due",
            due("2026-12-15T10:30:00", Some(Value::Null))
        )),
        DueDate::Floating(local("2026-12-15T10:30:00"))
    );
    assert_eq!(
        due_date(task_with(
            "due",
            due("2026-12-15T01:30:00.000000Z", Some(json!("Asia/Tokyo")))
        )),
        DueDate::Fixed {
            at: utc("2026-12-15T01:30:00Z"),
            timezone: "Asia/Tokyo".into(),
        }
    );
    for date in ["2026-12-15", "2026-12-15T10:30:00"] {
        for lang in [Some(Value::Null), None] {
            let mut object = due(date, Some(Value::Null));
            object = match &lang {
                Some(value) => with(object, "lang", value.clone()),
                None => without(object, "lang"),
            };
            let fields = success(task_with("due", object)).into_fields();
            let due = fields.due.unwrap();
            assert_eq!(due.lang(), None);
            assert!(!due.is_recurring());
            assert_eq!(due.string(), "every day");
        }
    }
    let fields = success(task_with(
        "due",
        due("2026-12-15T01:30:00Z", Some(json!("UTC"))),
    ))
    .into_fields();
    assert_eq!(fields.due.unwrap().lang(), Some("en"));
}

/// The rows of the kind table that IE does not accept.
#[test]
fn due_combinations_outside_the_table_are_rejected() {
    let zone = || Some(json!("Asia/Tokyo"));
    let field = |object, position| {
        assert_fails(
            task_with("due", object),
            PageErrorKind::InvalidField,
            position,
        );
    };
    // A date and time without a zone needs an explicit null.
    field(due("2026-12-15T10:30:00", None), "results[0].due.timezone");
    field(due("2026-12-15T01:30:00Z", None), "results[0].due.timezone");
    // A zone needs a UTC time written with an upper-case T and Z [Q-13, B4-1].
    for date in [
        "2026-12-15T10:30:00",
        "2026-12-15T10:30:00+09:00",
        "2026-12-15T01:30:00+00:00",
        "2026-12-15T01:30:00-00:00",
        "2026-12-15T01:30:00z",
        "2026-12-15",
        "Z",
    ] {
        field(due(date, zone()), "results[0].due.date");
    }
    // Without a zone, Z and offsets are not a local time.
    for date in ["2026-12-15T01:30:00Z", "2026-12-15T10:30:00+09:00"] {
        assert_rejected(
            task_with("due", due(date, Some(Value::Null))),
            "results[0].due.date",
            DomainError::LocalDateTime("due.date"),
        );
    }
    // A zone must not be empty.
    assert_rejected(
        task_with("due", due("2026-12-15T01:30:00Z", Some(json!("")))),
        "results[0].due",
        DomainError::Empty("due.timezone"),
    );
    // Forms the parsers do not read.
    for (date, timezone, expected) in [
        ("tomorrow", Some(Value::Null), DomainError::Date("due.date")),
        ("", None, DomainError::Date("due.date")),
        ("2026-02-30", None, DomainError::Date("due.date")),
        (
            "2026-12-15T25:00:00",
            Some(Value::Null),
            DomainError::LocalDateTime("due.date"),
        ),
        (
            "2026-13-01T00:00:00Z",
            zone(),
            DomainError::Rfc3339("due.date"),
        ),
        (
            "2026-12-15T1:30:00Z",
            zone(),
            DomainError::Rfc3339("due.date"),
        ),
    ] {
        assert_rejected(
            task_with("due", due(date, timezone)),
            "results[0].due.date",
            expected,
        );
    }
}

/// B4-1: a Fixed due date is `YYYY-MM-DDThh:mm:ss`, an optional fraction and `Z`, with an
/// upper-case `T` and `Z`. The common RFC 3339 parser, which other attributes use, also reads
/// a lower-case `t`, a space, a lower-case `z` and offsets; the Provider rejects them before
/// that parser, as `todoist.invalid_field` at `due.date`. The parser still checks the rest of
/// the form, the precision and the range.
#[test]
fn a_fixed_due_date_is_written_with_upper_case_t_and_z() {
    let fixed = |text: &str| due_date(task_with("due", due(text, Some(json!("Asia/Tokyo")))));
    for (text, instant) in [
        ("2026-12-15T01:30:00Z", "2026-12-15T01:30:00Z"),
        ("2026-12-15T01:30:00.5Z", "2026-12-15T01:30:00.5Z"),
        ("2026-12-15T01:30:00.123456Z", "2026-12-15T01:30:00.123456Z"),
        (
            "2026-12-15T01:30:00.123456000Z",
            "2026-12-15T01:30:00.123456Z",
        ),
        // The bounds of the four-digit years.
        ("0000-01-01T00:00:00Z", "0000-01-01T00:00:00Z"),
        ("9999-12-31T23:59:59.999999Z", "9999-12-31T23:59:59.999999Z"),
    ] {
        assert_eq!(
            fixed(text),
            DueDate::Fixed {
                at: utc(instant),
                timezone: "Asia/Tokyo".into(),
            },
            "{text}"
        );
    }
    for text in [
        // The separator.
        "2026-12-15t01:30:00Z",
        "2026-12-15 01:30:00Z",
        "2026-12-15_01:30:00Z",
        "2026-12-15t01:30:00.123456Z",
        // The zone.
        "2026-12-15T01:30:00z",
        "2026-12-15T01:30:00.123456z",
        "2026-12-15T01:30:00+00:00",
        "2026-12-15T01:30:00-00:00",
        "2026-12-15T10:30:00+09:00",
        "2026-12-14T20:30:00-05:00",
        "2026-12-15T01:30:00",
        // Both.
        "2026-12-15t01:30:00z",
        "2026-12-15 01:30:00+00:00",
    ] {
        assert_fails(
            task_with("due", due(text, Some(json!("Asia/Tokyo")))),
            PageErrorKind::InvalidField,
            "results[0].due.date",
        );
    }
    // With the upper-case T and Z, the common parser's contract still holds.
    for (text, expected) in [
        (
            "2026-12-15T01:30:00.0000001Z",
            DomainError::SubMicrosecond("due.date"),
        ),
        (
            "2026-12-15T01:30:00.1234567890Z",
            DomainError::FractionDigits("due.date"),
        ),
        ("2016-12-31T23:59:60Z", DomainError::LeapSecond("due.date")),
        ("2026-02-30T01:30:00Z", DomainError::Rfc3339("due.date")),
        ("2026-12-15T24:00:00Z", DomainError::Rfc3339("due.date")),
        ("2026-12-15TT1:30:00Z", DomainError::Rfc3339("due.date")),
    ] {
        assert_rejected(
            task_with("due", due(text, Some(json!("Asia/Tokyo")))),
            "results[0].due.date",
            expected,
        );
    }
}

#[test]
fn a_due_date_has_its_required_attributes() {
    let object = || due("2026-12-15", Some(Value::Null));
    for name in ["date", "is_recurring", "string"] {
        let position = format!("results[0].due.{name}");
        assert_fails(
            task_with("due", without(object(), name)),
            PageErrorKind::InvalidField,
            &position,
        );
        assert_fails(
            task_with("due", with(object(), name, Value::Null)),
            PageErrorKind::InvalidField,
            &position,
        );
    }
    for (name, value) in [
        ("date", json!(20261215)),
        ("timezone", json!(9)),
        ("is_recurring", json!("true")),
        ("is_recurring", json!(1)),
        ("string", json!(1)),
        ("lang", json!(1)),
        ("lang", json!(["en"])),
    ] {
        assert_fails(
            task_with("due", with(object(), name, value)),
            PageErrorKind::InvalidField,
            &format!("results[0].due.{name}"),
        );
    }
}

/// Due dates and times are exact to the microsecond (Phase 2 and 3): 0 to 9 fraction digits
/// while exact, not 10 or more, no leap second.
#[test]
fn due_dates_are_exact_to_the_microsecond() {
    for digits in 0..=9 {
        let fraction = if digits == 0 {
            String::new()
        } else {
            format!(".{}", "123456000".get(..digits).unwrap())
        };
        assert_eq!(
            due_date(task_with(
                "due",
                due(&format!("2026-12-15T10:30:00{fraction}"), Some(Value::Null))
            )),
            DueDate::Floating(local(&format!("2026-12-15T10:30:00{fraction}"))),
            "{digits}"
        );
        assert!(
            matches!(
                due_date(task_with(
                    "due",
                    due(
                        &format!("2026-12-15T01:30:00{fraction}Z"),
                        Some(json!("UTC"))
                    )
                )),
                DueDate::Fixed { .. }
            ),
            "{digits}"
        );
    }
    for (fraction, expected) in [
        (".1234567", DomainError::SubMicrosecond("due.date")),
        (".123456789", DomainError::SubMicrosecond("due.date")),
        (".1234560000", DomainError::FractionDigits("due.date")),
    ] {
        assert_rejected(
            task_with(
                "due",
                due(&format!("2026-12-15T10:30:00{fraction}"), Some(Value::Null)),
            ),
            "results[0].due.date",
            expected,
        );
        assert_rejected(
            task_with(
                "due",
                due(
                    &format!("2026-12-15T01:30:00{fraction}Z"),
                    Some(json!("UTC")),
                ),
            ),
            "results[0].due.date",
            expected,
        );
    }
    assert_rejected(
        task_with("due", due("2016-12-31T23:59:60", Some(Value::Null))),
        "results[0].due.date",
        DomainError::LeapSecond("due.date"),
    );
    assert_rejected(
        task_with("due", due("2016-12-31T23:59:60Z", Some(json!("UTC")))),
        "results[0].due.date",
        DomainError::LeapSecond("due.date"),
    );
    // The bounds of the four-digit years.
    assert_eq!(
        due_date(task_with("due", due("0000-01-01", None))),
        DueDate::Date(date(0, 1, 1))
    );
    assert_eq!(
        due_date(task_with(
            "due",
            due("9999-12-31T23:59:59.999999", Some(Value::Null))
        )),
        DueDate::Floating(local("9999-12-31T23:59:59.999999"))
    );
}

/// The Deadline row of the state table: a date, and a language that may be missing or null.
#[test]
fn deadline_states() {
    let deadline = |object| {
        success(task_with("deadline", object))
            .into_fields()
            .deadline
    };
    assert_eq!(
        deadline(json!({"date": "2026-12-20", "lang": "en"})),
        Some(Deadline::new(date(2026, 12, 20), Some("en".into())).unwrap())
    );
    for object in [
        json!({"date": "2026-12-20"}),
        json!({"date": "2026-12-20", "lang": null}),
    ] {
        assert_eq!(
            deadline(object),
            Some(Deadline::new(date(2026, 12, 20), None).unwrap())
        );
    }
    for object in [
        json!({"lang": "en"}),
        json!({"date": null, "lang": "en"}),
        json!({"date": 20261220}),
    ] {
        assert_fails(
            task_with("deadline", object),
            PageErrorKind::InvalidField,
            "results[0].deadline.date",
        );
    }
    for text in ["2026-12-20T00:00:00", "20261220", "2026-02-30", ""] {
        assert_rejected(
            task_with("deadline", json!({"date": text})),
            "results[0].deadline.date",
            DomainError::Date("deadline.date"),
        );
    }
    assert_fails(
        task_with("deadline", json!({"date": "2026-12-20", "lang": 1})),
        PageErrorKind::InvalidField,
        "results[0].deadline.lang",
    );
}

/// The Duration row of the state table: both attributes, a positive amount and a known unit.
#[test]
fn duration_states() {
    let duration = |object| {
        success(task_with("duration", object))
            .into_fields()
            .duration
    };
    assert_eq!(
        duration(json!({"amount": 30, "unit": "minute"})),
        Some(Duration::new(30, DurationUnit::Minute).unwrap())
    );
    assert_eq!(
        duration(json!({"amount": i32::MAX, "unit": "day"})),
        Some(Duration::new(i32::MAX, DurationUnit::Day).unwrap())
    );
    for (object, position) in [
        (json!({"unit": "day"}), "amount"),
        (json!({"amount": null, "unit": "day"}), "amount"),
        (json!({"amount": "30", "unit": "day"}), "amount"),
        (json!({"amount": 1.5, "unit": "day"}), "amount"),
        (
            json!({"amount": i64::from(i32::MAX) + 1, "unit": "day"}),
            "amount",
        ),
        (json!({"amount": 30}), "unit"),
        (json!({"amount": 30, "unit": null}), "unit"),
        (json!({"amount": 30, "unit": 1}), "unit"),
    ] {
        assert_fails(
            task_with("duration", object),
            PageErrorKind::InvalidField,
            &format!("results[0].duration.{position}"),
        );
    }
    for amount in [0, -1, i32::MIN] {
        assert_rejected(
            task_with("duration", json!({"amount": amount, "unit": "minute"})),
            "results[0].duration",
            DomainError::DurationAmount,
        );
    }
    for unit in ["hour", "Minute", "minutes", ""] {
        assert_rejected(
            task_with("duration", json!({"amount": 30, "unit": unit})),
            "results[0].duration.unit",
            DomainError::Unknown("duration unit"),
        );
    }
}

// Pages

/// `results` must be an array and `next_cursor` present; an explicit `null` ends the paging.
/// The cursor's own checks (empty, length, cycle) are paging's, in Phase 4C.
#[test]
fn results_and_next_cursor_are_checked_at_the_page() {
    let both = |body: &[u8], kind, position: &str| {
        assert_fails(projects(body), kind, position);
        assert_fails(tasks(body), kind, position);
    };
    both(
        br#"{"next_cursor": null}"#,
        PageErrorKind::InvalidPage,
        "results",
    );
    both(
        br#"{"results": null, "next_cursor": null}"#,
        PageErrorKind::InvalidPage,
        "results",
    );
    both(
        br#"{"results": []}"#,
        PageErrorKind::InvalidCursor,
        "next_cursor",
    );
    for (cursor, expected) in [
        (Value::Null, None),
        (json!(""), Some("")),
        (json!("abc"), Some("abc")),
    ] {
        let body = page([], cursor.clone());
        assert_eq!(success(projects(&body)).next_cursor.as_deref(), expected);
        assert_eq!(success(tasks(&body)).next_cursor.as_deref(), expected);
    }
}

/// One invalid item fails the page: the error is all there is, for the first invalid item in
/// page order.
#[test]
fn one_invalid_item_fails_the_whole_page() {
    let items = [
        task(),
        task(),
        with(task(), "id", json!("")),
        without(task(), "user_id"),
    ];
    assert_fails(
        tasks(&page(items, Value::Null)),
        PageErrorKind::InvalidValue,
        "results[2].id",
    );
    let items = [
        personal_project(),
        workspace_project(),
        without(personal_project(), "name"),
    ];
    assert_fails(
        projects(&page(items, Value::Null)),
        PageErrorKind::InvalidField,
        "results[2].name",
    );
}

/// Strings and vectors move from the DTO into the Domain value: the buffers are the same.
#[test]
fn strings_and_labels_move_without_a_copy() {
    let item = with(
        with(task(), "labels", json!(["home", "errand"])),
        "due",
        due("2026-12-15", Some(Value::Null)),
    );
    let budget = LabelBudget::new();
    let decoded = success(decode::tasks(&one(item), &budget));
    let Field::Value(results) = &decoded.results else {
        panic!("results was decoded");
    };
    let dto = &results.as_vec()[0];
    let pointer = |field: &Field<String>| match field {
        Field::Value(text) => text.as_ptr(),
        _ => panic!("the attribute was decoded"),
    };
    let content = pointer(&dto.content);
    let Field::Value(labels) = &dto.labels else {
        panic!("labels were decoded");
    };
    let labels = (labels.as_ptr(), labels[0].as_ptr());
    let Field::Value(due) = &dto.due else {
        panic!("due was decoded");
    };
    let due_string = pointer(&due.0.string);
    let fields = success(convert::tasks(decoded))
        .items
        .remove(0)
        .into_fields();
    assert_eq!(fields.content.as_ptr(), content);
    assert_eq!((fields.labels.as_ptr(), fields.labels[0].as_ptr()), labels);
    assert_eq!(fields.due.unwrap().string().as_ptr(), due_string);

    let decoded = success(decode::projects(&one(personal_project())));
    let Field::Value(results) = &decoded.results else {
        panic!("results was decoded");
    };
    let name = pointer(&results.as_vec()[0].0.name);
    let fields = success(convert::projects(decoded))
        .items
        .remove(0)
        .into_fields();
    assert_eq!(fields.name.as_ptr(), name);
}
