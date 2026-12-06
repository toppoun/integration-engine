use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, SubsecRound, Timelike, Utc};
use uuid::Uuid;

use super::{
    Connection, ConnectionId, DomainError, Provider, Resource, ResourceState,
    time::{self, check_date, check_local, check_utc},
    todoist::{
        Deadline, Due, DueDate, Duration, DurationUnit, Priority, TodoistProject,
        TodoistProjectFields, TodoistProjectId, TodoistTask, TodoistTaskFields, TodoistTaskId,
    },
};

fn local(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap()
}

fn utc(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().to_utc()
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn connection_ids_are_uuid_v7() {
    let first = ConnectionId::generate();
    let second = ConnectionId::generate();
    assert_ne!(first, second);
    assert_eq!(first.as_uuid().get_version_num(), 7);
    assert_eq!(ConnectionId::from_uuid(first.as_uuid()), Ok(first));

    for uuid in [
        Uuid::nil(),
        Uuid::max(),
        Uuid::parse_str("8f3a8e1c-5f5a-4c1d-9b1a-2f3e4d5c6b7a").unwrap(), // v4
        Uuid::parse_str("0190f6a8-4b6e-7c3d-cb1a-2f3e4d5c6b7a").unwrap(), // v7 bits, wrong variant
    ] {
        assert_eq!(
            ConnectionId::from_uuid(uuid),
            Err(DomainError::ConnectionId)
        );
    }
}

#[test]
fn provider_and_resource_names_round_trip() {
    assert_eq!("todoist".parse(), Ok(Provider::Todoist));
    assert_eq!(Provider::Todoist.as_str(), "todoist");
    assert_eq!(
        Provider::Todoist.resources(),
        [Resource::Projects, Resource::Tasks]
    );
    for resource in [Resource::Projects, Resource::Tasks] {
        assert_eq!(resource.as_str().parse(), Ok(resource));
    }
    for unknown in ["", "Todoist", "notion"] {
        assert_eq!(
            unknown.parse::<Provider>(),
            Err(DomainError::Unknown("provider"))
        );
    }
    assert_eq!(
        "labels".parse::<Resource>(),
        Err(DomainError::Unknown("resource"))
    );
}

#[test]
fn new_connection_uses_generated_id_and_truncated_time() {
    let connection = Connection::new(Provider::Todoist, "Personal".into());
    assert_eq!(connection.id().as_uuid().get_version_num(), 7);
    assert_eq!(connection.created_at(), connection.updated_at());
    assert_eq!(connection.created_at().nanosecond() % 1_000, 0);
    assert_eq!(connection.display_name(), "Personal");
}

#[test]
fn generated_times_are_truncated_to_microseconds() {
    for _ in 0..1_000 {
        let now = time::now();
        assert_eq!(now.nanosecond() % 1_000, 0);
        assert_eq!(check_utc("now", now), Ok(now));
    }
}

#[test]
fn restored_values_are_validated() {
    let id = ConnectionId::generate();
    assert_eq!(
        Connection::restore(
            id,
            Provider::Todoist,
            String::new(),
            utc("2026-12-05T00:00:00.000000001Z"),
            utc("2026-12-05T00:00:00Z"),
        ),
        Err(DomainError::SubMicrosecond("created_at"))
    );
    assert_eq!(
        ResourceState::restore(
            id,
            Resource::Tasks,
            None,
            Some(utc("2026-12-05T00:00:00.1234567Z")),
            None,
            None,
        ),
        Err(DomainError::SubMicrosecond("last_success_at"))
    );
}

#[test]
fn external_ids_must_not_be_empty() {
    assert_eq!(
        TodoistTaskId::new(String::new()),
        Err(DomainError::Empty("task ID"))
    );
    assert_eq!(
        TodoistProjectId::new(String::new()),
        Err(DomainError::Empty("project ID"))
    );
    // Numeric IDs keep their original text, including leading zeros.
    assert_eq!(TodoistTaskId::new("007".into()).unwrap().as_str(), "007");
    assert_eq!(TodoistProjectId::new(" ".into()).unwrap().as_str(), " ");
}

#[test]
fn priority_accepts_one_to_four() {
    for value in 1..=4 {
        assert_eq!(Priority::new(value).unwrap().get(), value);
    }
    for value in [i16::MIN, -1, 0, 5, i16::MAX] {
        assert_eq!(Priority::new(value), Err(DomainError::Priority));
    }
}

#[test]
fn due_supports_three_forms_with_and_without_lang() {
    let forms = [
        DueDate::Date(date(2026, 12, 5)),
        DueDate::Floating(local("2026-12-05T09:30:00.123456")),
        DueDate::Fixed {
            at: utc("2026-12-05T00:30:00.5Z"),
            timezone: "Asia/Tokyo".into(),
        },
    ];
    for form in forms {
        for lang in [None, Some("ja".to_owned()), Some(String::new())] {
            let due = Due::new(form.clone(), true, "every day".into(), lang.clone()).unwrap();
            assert_eq!(due.date(), &form);
            assert!(due.is_recurring());
            assert_eq!(due.string(), "every day");
            assert_eq!(due.lang(), lang.as_deref());
        }
    }
}

#[test]
fn due_rejects_invalid_values() {
    let fixed = |timezone: &str| DueDate::Fixed {
        at: utc("2026-12-05T00:00:00Z"),
        timezone: timezone.into(),
    };
    assert_eq!(
        Due::new(fixed(""), false, "today".into(), None),
        Err(DomainError::Empty("due.timezone"))
    );
    assert_eq!(
        Due::new(
            DueDate::Floating(local("2026-12-05T09:30:00.0000001")),
            false,
            String::new(),
            None
        ),
        Err(DomainError::SubMicrosecond("due.date"))
    );
    assert_eq!(
        Due::new(
            DueDate::Date(date(-4713, 11, 23)),
            false,
            String::new(),
            None
        ),
        Err(DomainError::OutOfRange("due.date"))
    );
}

#[test]
fn deadline_and_duration_invariants() {
    let deadline = Deadline::new(date(2026, 12, 31), Some("en".into())).unwrap();
    assert_eq!(deadline.date(), date(2026, 12, 31));
    assert_eq!(deadline.lang(), Some("en"));
    assert_eq!(
        Deadline::new(date(2026, 12, 31), None).unwrap().lang(),
        None
    );
    assert_eq!(
        Deadline::new(date(-5000, 1, 1), None),
        Err(DomainError::OutOfRange("deadline.date"))
    );

    for unit in [DurationUnit::Minute, DurationUnit::Day] {
        assert_eq!(unit.as_str().parse(), Ok(unit));
        for amount in [1, i32::MAX] {
            let duration = Duration::new(amount, unit).unwrap();
            assert_eq!((duration.amount(), duration.unit()), (amount, unit));
        }
        for amount in [i32::MIN, -1, 0] {
            assert_eq!(
                Duration::new(amount, unit),
                Err(DomainError::DurationAmount)
            );
        }
    }
    for unit in ["", "minutes", "Day", "hour"] {
        assert_eq!(
            unit.parse::<DurationUnit>(),
            Err(DomainError::Unknown("duration unit"))
        );
    }
}

/// `time::MIN_DATE` relies on chrono ending before the PostgreSQL upper limits.
#[test]
fn chrono_ends_at_year_262142() {
    assert_eq!(NaiveDate::MAX.year(), 262_142);
    assert_eq!(
        NaiveDateTime::MAX.trunc_subsecs(6),
        NaiveDate::MAX
            .and_hms_micro_opt(23, 59, 59, 999_999)
            .unwrap()
    );
}

#[test]
fn microsecond_values_are_accepted_exactly() {
    for value in [
        local("2026-12-05T23:59:59.999999"),
        local("2026-12-05T00:00:00.000001"),
        local("2026-12-05T00:00:00"),
        date(-4713, 11, 24).and_hms_opt(0, 0, 0).unwrap(),
        NaiveDate::MAX
            .and_hms_micro_opt(23, 59, 59, 999_999)
            .unwrap(),
    ] {
        assert_eq!(check_local("value", value), Ok(value), "{value}");
        let instant = value.and_utc();
        assert_eq!(check_utc("value", instant), Ok(instant), "{value}");
    }
    assert_eq!(
        check_date("value", date(-4713, 11, 24)),
        Ok(date(-4713, 11, 24))
    );
}

#[test]
fn values_beyond_microsecond_precision_are_rejected() {
    for text in [
        "2026-12-05T00:00:00.0000001",
        "2026-12-05T00:00:00.000000999",
        "2026-12-05T00:00:00.999999999",
    ] {
        assert_eq!(
            check_local("value", local(text)),
            Err(DomainError::SubMicrosecond("value"))
        );
        assert_eq!(
            check_utc("value", local(text).and_utc()),
            Err(DomainError::SubMicrosecond("value"))
        );
    }
}

#[test]
fn leap_seconds_and_out_of_range_values_are_rejected() {
    let leap = date(2016, 12, 31)
        .and_hms_micro_opt(23, 59, 59, 1_500_000)
        .unwrap();
    assert_eq!(
        check_local("value", leap),
        Err(DomainError::LeapSecond("value"))
    );
    assert_eq!(
        check_utc("value", leap.and_utc()),
        Err(DomainError::LeapSecond("value"))
    );

    let before_min = date(-4713, 11, 23)
        .and_hms_micro_opt(23, 59, 59, 999_999)
        .unwrap();
    assert_eq!(
        check_local("value", before_min),
        Err(DomainError::OutOfRange("value"))
    );
    assert_eq!(
        check_utc("value", before_min.and_utc()),
        Err(DomainError::OutOfRange("value"))
    );
    assert_eq!(
        check_date("value", NaiveDate::MIN),
        Err(DomainError::OutOfRange("value"))
    );
}

fn project_fields() -> TodoistProjectFields {
    TodoistProjectFields {
        id: TodoistProjectId::new("2203306141".into()).unwrap(),
        name: "Inbox".into(),
        description: String::new(),
        color: "grey".into(),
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
        created_at: None,
        updated_at: None,
    }
}

fn task_fields() -> TodoistTaskFields {
    TodoistTaskFields {
        id: TodoistTaskId::new("2995104339".into()).unwrap(),
        content: "Buy milk".into(),
        description: String::new(),
        priority: Priority::new(1).unwrap(),
        labels: Vec::new(),
        project_id: TodoistProjectId::new("2203306141".into()).unwrap(),
        section_id: None,
        parent_id: None,
        child_order: 1,
        day_order: -1,
        order_key: None,
        is_collapsed: false,
        user_id: "2671355".into(),
        added_by_uid: None,
        assigned_by_uid: None,
        responsible_uid: None,
        added_at: None,
        updated_at: None,
        due: None,
        deadline: None,
        duration: None,
    }
}

#[test]
fn project_optional_ids_and_times_are_checked() {
    assert!(TodoistProject::new(project_fields()).is_ok());
    let mut fields = project_fields();
    fields.workspace_id = Some(String::new());
    assert_eq!(
        TodoistProject::new(fields),
        Err(DomainError::Empty("workspace ID"))
    );
    let mut fields = project_fields();
    fields.folder_id = Some(String::new());
    assert_eq!(
        TodoistProject::new(fields),
        Err(DomainError::Empty("folder ID"))
    );
    let mut fields = project_fields();
    fields.updated_at = Some(utc("2026-12-05T00:00:00.0000005Z"));
    assert_eq!(
        TodoistProject::new(fields),
        Err(DomainError::SubMicrosecond("project updated_at"))
    );
}

#[test]
fn task_ids_and_times_are_checked() {
    assert!(TodoistTask::new(task_fields()).is_ok());
    type Change = fn(&mut TodoistTaskFields);
    let cases: [(Change, DomainError); 6] = [
        (|f| f.user_id.clear(), DomainError::Empty("user ID")),
        (
            |f| f.section_id = Some(String::new()),
            DomainError::Empty("section ID"),
        ),
        (
            |f| f.added_by_uid = Some(String::new()),
            DomainError::Empty("added_by_uid"),
        ),
        (
            |f| f.assigned_by_uid = Some(String::new()),
            DomainError::Empty("assigned_by_uid"),
        ),
        (
            |f| f.responsible_uid = Some(String::new()),
            DomainError::Empty("responsible_uid"),
        ),
        (
            |f| f.added_at = Some(utc("2026-12-05T00:00:00.0000005Z")),
            DomainError::SubMicrosecond("task added_at"),
        ),
    ];
    for (change, error) in cases {
        let mut fields = task_fields();
        change(&mut fields);
        assert_eq!(TodoistTask::new(fields), Err(error));
    }
}

#[test]
fn domain_errors_do_not_include_input_values() {
    let error = Due::new(
        DueDate::Fixed {
            at: utc("2026-12-05T00:00:00.0000001Z"),
            timezone: "secret-zone".into(),
        },
        false,
        "secret-string".into(),
        None,
    )
    .unwrap_err();
    let message = format!("{error} {error:?}");
    assert!(!message.contains("secret"));
    assert!(!message.contains("2026"));
}
