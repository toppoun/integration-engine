use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, SubsecRound, Timelike, Utc};
use uuid::Uuid;

use super::{
    AccessDenied, ApiKeyId, ApiKeyMetadata, ApiKeyName, ApiKeyStatus, Connection, ConnectionId,
    DomainError, Permission, Provider, Resource, ResourceState,
    api_key::check_access,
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

const V7: &str = "0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a";

#[test]
fn ids_accept_only_the_canonical_text() {
    let uuid = Uuid::parse_str(V7).unwrap();
    assert_eq!(V7.parse::<ApiKeyId>(), ApiKeyId::from_uuid(uuid));
    assert_eq!(V7.parse::<ConnectionId>(), ConnectionId::from_uuid(uuid));
    assert_eq!(V7.parse::<ApiKeyId>().unwrap().to_string(), V7);
    assert_eq!(V7.parse::<ConnectionId>().unwrap().to_string(), V7);
    let generated = ApiKeyId::from_parts(0x0190_f6a8_4b6e, &[0x5a; 10]);
    assert_eq!(generated.as_uuid().get_version_num(), 7);
    assert_eq!(
        generated.to_string(),
        "0190f6a8-4b6e-7a5a-9a5a-5a5a5a5a5a5a"
    );
    assert_eq!(generated.to_string().parse(), Ok(generated));

    for text in [
        "0190F6A8-4B6E-7C3D-8B1A-2F3E4D5C6B7A".to_owned(),
        format!("{{{V7}}}"),
        format!("urn:uuid:{V7}"),
        V7.replace('-', ""),
        format!(" {V7}"),
        format!("{V7} "),
        "8f3a8e1c-5f5a-4c1d-9b1a-2f3e4d5c6b7a".to_owned(), // v4
        "0190f6a8-4b6e-7c3d-cb1a-2f3e4d5c6b7a".to_owned(), // v7 bits, wrong variant
        String::new(),
    ] {
        assert_eq!(
            text.parse::<ApiKeyId>(),
            Err(DomainError::ApiKeyId),
            "{text}"
        );
        assert_eq!(
            text.parse::<ConnectionId>(),
            Err(DomainError::ConnectionId),
            "{text}"
        );
    }
    assert_eq!(
        ApiKeyId::from_uuid(Uuid::parse_str("8f3a8e1c-5f5a-4c1d-9b1a-2f3e4d5c6b7a").unwrap()),
        Err(DomainError::ApiKeyId)
    );
}

#[test]
fn api_key_names_follow_the_approved_rules() {
    let name = ApiKeyName::new;
    for accepted in [
        "a",
        "ci reader",
        " padded ",
        "日本語の名前",
        "zero\u{200B}width",
        "emoji 🔑",
        &"名".repeat(100),
    ] {
        assert_eq!(name(accepted).unwrap().as_str(), accepted);
    }
    // A key or a hash as the whole name (R1-N04); the shapes are tested in `security`.
    let key = crate::security::ApiKeySecret::generate().unwrap();
    let key = std::str::from_utf8(key.expose()).unwrap();
    for secret in [
        key,
        &"0a".repeat(32),
        &"0A".repeat(32),
        &format!("{}=", "A".repeat(43)),
    ] {
        assert_eq!(name(secret), Err(DomainError::ApiKeyNameSecret));
    }
    for near in [
        &"0a".repeat(31),
        &format!("CI {}", "0a".repeat(32)),
        "A".repeat(42).as_str(),
    ] {
        assert_eq!(name(near).unwrap().as_str(), near);
    }
    assert_eq!(name(""), Err(DomainError::ApiKeyNameLength));
    assert_eq!(name(&"名".repeat(101)), Err(DomainError::ApiKeyNameLength));
    assert_eq!(name(&"a".repeat(101)), Err(DomainError::ApiKeyNameLength));
    for blank in [" ", "   ", "\u{3000}", "\u{00A0} \u{2003}"] {
        assert_eq!(name(blank), Err(DomainError::ApiKeyNameBlank), "{blank:?}");
    }
    for control in [
        "\t",
        "a\tb",
        "line\nbreak",
        "a\u{7f}",
        "\u{1b}[31mred",
        "a\u{0}",
        "\u{85}",
        // Bidi_Control: ALM, LRM, RLM, LRE..RLO, LRI..PDI.
        "a\u{061C}",
        "a\u{200E}",
        "a\u{200F}",
        "a\u{202A}",
        "a\u{202E}",
        "a\u{2066}",
        "a\u{2069}",
    ] {
        assert_eq!(
            name(control),
            Err(DomainError::ApiKeyNameCharacter),
            "{control:?}"
        );
    }
}

#[test]
fn key_status_is_derived_from_time_and_revocation() {
    let expires = utc("2027-01-01T00:00:00Z");
    let revoked = Some(utc("2026-12-01T00:00:00Z"));
    let before = utc("2026-12-31T23:59:59.999999Z");
    assert_eq!(ApiKeyStatus::at(None, None, before), ApiKeyStatus::Active);
    assert_eq!(
        ApiKeyStatus::at(None, Some(expires), before),
        ApiKeyStatus::Active
    );
    // A key is invalid from its expiry time on, including that exact time.
    assert_eq!(
        ApiKeyStatus::at(None, Some(expires), expires),
        ApiKeyStatus::Expired
    );
    assert_eq!(
        ApiKeyStatus::at(None, Some(expires), utc("2027-01-01T00:00:00.000001Z")),
        ApiKeyStatus::Expired
    );
    // Revocation wins over expiry and over a key that would still be active.
    assert_eq!(
        ApiKeyStatus::at(revoked, Some(expires), expires),
        ApiKeyStatus::Revoked
    );
    assert_eq!(
        ApiKeyStatus::at(revoked, None, before),
        ApiKeyStatus::Revoked
    );
    assert_eq!(
        [
            ApiKeyStatus::Active,
            ApiKeyStatus::Expired,
            ApiKeyStatus::Revoked
        ]
        .map(ApiKeyStatus::as_str),
        ["active", "expired", "revoked"]
    );
}

#[test]
fn api_key_metadata_checks_its_timestamps() {
    let id: ApiKeyId = V7.parse().unwrap();
    let name = ApiKeyName::new("ci").unwrap();
    let created = utc("2026-12-07T00:00:00Z");

    let fresh = ApiKeyMetadata::new(id, name.clone(), None).unwrap();
    assert_eq!(fresh.created_at().nanosecond() % 1_000, 0);
    assert_eq!(fresh.revoked_at(), None);
    assert_eq!(fresh.status(fresh.created_at()), ApiKeyStatus::Active);
    // The expiry must be later than the creation time.
    assert_eq!(
        ApiKeyMetadata::new(id, name.clone(), Some(utc("2026-01-01T00:00:00Z"))),
        Err(DomainError::ExpiresAt)
    );
    assert_eq!(
        ApiKeyMetadata::restore(id, name.clone(), created, Some(created), None),
        Err(DomainError::ExpiresAt)
    );
    let later = utc("2026-12-07T00:00:00.000001Z");
    let restored =
        ApiKeyMetadata::restore(id, name.clone(), created, Some(later), Some(later)).unwrap();
    assert_eq!(
        (restored.id(), restored.name(), restored.created_at()),
        (id, &name, created)
    );
    assert_eq!(restored.status(created), ApiKeyStatus::Revoked);
    // Stored values that PostgreSQL cannot hold exactly are rejected on restore.
    let sub_micro = created + chrono::Duration::nanoseconds(1);
    assert_eq!(
        ApiKeyMetadata::restore(id, name.clone(), sub_micro, None, None),
        Err(DomainError::SubMicrosecond("created_at"))
    );
    assert_eq!(
        ApiKeyMetadata::restore(id, name.clone(), created, Some(sub_micro), None),
        Err(DomainError::SubMicrosecond("expires_at"))
    );
    assert_eq!(
        ApiKeyMetadata::restore(id, name, created, None, Some(sub_micro)),
        Err(DomainError::SubMicrosecond("revoked_at"))
    );
}

#[test]
fn permissions_round_trip_and_unknown_values_are_rejected() {
    for permission in [Permission::Read, Permission::Refresh] {
        assert_eq!(permission.as_str().parse(), Ok(permission));
    }
    assert!(Permission::Read < Permission::Refresh);
    for unknown in ["", "Read", "admin", "write", "*"] {
        assert_eq!(
            unknown.parse::<Permission>(),
            Err(DomainError::Unknown("permission"))
        );
    }
}

#[test]
fn access_follows_the_decision_table() {
    use AccessDenied::{Forbidden, InvalidKey, NotFound};
    use Permission::{Read, Refresh};
    let active = Some(ApiKeyStatus::Active);
    for (status, granted, required, expected) in [
        (active, &[Read, Refresh][..], Read, Ok(())),
        (active, &[Read, Refresh][..], Refresh, Ok(())),
        (active, &[Read][..], Read, Ok(())),
        (active, &[Read][..], Refresh, Err(Forbidden)),
        (active, &[Refresh][..], Read, Err(Forbidden)),
        (active, &[Refresh][..], Refresh, Ok(())),
        // No permission at all: the same answer whether or not the connection exists.
        (active, &[][..], Read, Err(NotFound)),
        (active, &[][..], Refresh, Err(NotFound)),
        // An unknown, expired or revoked key fails before its permissions are considered.
        (None, &[Read][..], Read, Err(InvalidKey)),
        (
            Some(ApiKeyStatus::Expired),
            &[Read][..],
            Read,
            Err(InvalidKey),
        ),
        (
            Some(ApiKeyStatus::Revoked),
            &[Read][..],
            Read,
            Err(InvalidKey),
        ),
        (Some(ApiKeyStatus::Revoked), &[][..], Read, Err(InvalidKey)),
    ] {
        assert_eq!(
            check_access(status, granted, required),
            expected,
            "{status:?} {granted:?} {required:?}"
        );
    }
}

#[test]
fn rfc3339_input_must_be_exact_to_the_microsecond() {
    let parse = |text| time::parse_rfc3339_utc("expires_at", text);
    assert_eq!(
        parse("2027-01-01T09:00:00+09:00"),
        Ok(utc("2027-01-01T00:00:00Z"))
    );
    assert_eq!(
        parse("2027-01-01T00:00:00.123456Z"),
        Ok(utc("2027-01-01T00:00:00.123456Z"))
    );
    // Nine digits are read exactly; trailing zeros below a microsecond are exact.
    assert_eq!(
        parse("2027-01-01T00:00:00.000001000Z"),
        Ok(utc("2027-01-01T00:00:00.000001Z"))
    );
    assert_eq!(
        parse("2027-01-01T00:00:00.0000001Z"),
        Err(DomainError::SubMicrosecond("expires_at"))
    );
    // chrono would drop digits after the ninth, so more digits are refused before parsing,
    // whatever their value.
    for text in [
        "2027-01-01T00:00:00.0000010001Z",
        "2027-01-01T00:00:00.0000010000Z",
        "2027-01-01T00:00:00.123456789123Z",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::FractionDigits("expires_at")),
            "{text}"
        );
    }
    assert_eq!(
        parse("2026-12-31T23:59:60Z"),
        Err(DomainError::LeapSecond("expires_at"))
    );
    for text in [
        "",
        "2027-01-01",
        "2027-01-01T00:00:00",
        "tomorrow",
        "2027-13-01T00:00:00Z",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::Rfc3339("expires_at")),
            "{text}"
        );
    }
}

/// API key times must be printable as RFC 3339 in UTC: years 0000 to 9999 after conversion to
/// UTC. The other checks keep applying, and other times keep the wider PostgreSQL range.
#[test]
fn api_key_times_stay_within_the_years_rfc3339_shows() {
    let checked = |text| {
        time::parse_rfc3339_utc("expires_at", text)
            .and_then(|value| time::check_rfc3339_utc("expires_at", value))
    };
    let out = Err(DomainError::Rfc3339Year("expires_at"));
    // The upper bound, in UTC and from an offset.
    assert_eq!(
        checked("9999-12-31T23:59:59.999999Z"),
        Ok(utc("9999-12-31T23:59:59.999999Z"))
    );
    assert_eq!(
        checked("9999-12-31T22:59:59.999999-01:00"),
        Ok(utc("9999-12-31T23:59:59.999999Z"))
    );
    assert_eq!(checked("9999-12-31T23:00:00-01:00"), out);
    assert_eq!(checked("9999-12-31T23:59:59.999999-00:01"), out);
    // The lower bound.
    assert_eq!(
        checked("0000-01-01T00:00:00Z"),
        Ok(utc("0000-01-01T00:00:00Z"))
    );
    assert_eq!(
        checked("0000-01-01T01:00:00+01:00"),
        Ok(utc("0000-01-01T00:00:00Z"))
    );
    assert_eq!(checked("0000-01-01T00:59:59.999999+01:00"), out);
    // The earlier checks still come first.
    assert_eq!(
        checked("9999-12-31T23:59:59.9999999Z"),
        Err(DomainError::SubMicrosecond("expires_at"))
    );
    assert_eq!(
        checked("9999-12-31T23:59:59.9999999999Z"),
        Err(DomainError::FractionDigits("expires_at"))
    );
    assert_eq!(
        checked("9999-12-31T23:59:60Z"),
        Err(DomainError::LeapSecond("expires_at"))
    );

    // Stored key times are held to the same range.
    let id: ApiKeyId = V7.parse().unwrap();
    let name = ApiKeyName::new("ci").unwrap();
    let year_10000 = utc("9999-12-31T23:00:00-01:00");
    let year_minus_1 = utc("0000-01-01T00:59:59+01:00");
    let created = utc("2026-12-07T00:00:00Z");
    for (created_at, expires_at, revoked_at, field) in [
        (year_10000, None, None, "created_at"),
        (year_minus_1, None, None, "created_at"),
        (created, Some(year_10000), None, "expires_at"),
        (created, None, Some(year_10000), "revoked_at"),
        (created, None, Some(year_minus_1), "revoked_at"),
    ] {
        assert_eq!(
            ApiKeyMetadata::restore(id, name.clone(), created_at, expires_at, revoked_at),
            Err(DomainError::Rfc3339Year(field)),
            "{field}"
        );
    }
    let latest = utc("9999-12-31T23:59:59.999999Z");
    assert!(ApiKeyMetadata::new(id, name, Some(latest)).is_ok());

    // Other times keep the range PostgreSQL stores.
    assert_eq!(time::check_utc("due", year_10000), Ok(year_10000));
    assert_eq!(time::check_utc("due", year_minus_1), Ok(year_minus_1));
}

/// Phase 4B: a date is exactly `YYYY-MM-DD`. The form is checked before chrono, which would
/// also read a sign or a longer year, and chrono rejects dates the calendar does not have.
#[test]
fn dates_are_read_only_in_the_form_yyyy_mm_dd() {
    let parse = |text| time::parse_date("deadline.date", text);
    for (text, expected) in [
        ("2026-12-15", date(2026, 12, 15)),
        ("2024-02-29", date(2024, 2, 29)),
        // The whole range of the form; it lies within PostgreSQL's `DATE`.
        ("0000-01-01", date(0, 1, 1)),
        ("9999-12-31", date(9999, 12, 31)),
    ] {
        assert_eq!(parse(text), Ok(expected), "{text}");
    }
    for text in [
        "",
        "2026-12-1",
        "2026-1-15",
        "26-12-15",
        "+2026-12-15",
        "-2026-12-15",
        "02026-12-15",
        "2026/12/15",
        "20261215",
        " 2026-12-15",
        "2026-12-15 ",
        "2026-12-15Z",
        "2026-12-15T00:00:00",
        "2026-1a-15",
        "\u{ff12}026-12-15",
        // The form is right, the date is not.
        "2026-13-01",
        "2026-00-10",
        "2026-12-32",
        "2026-12-00",
        "2025-02-29",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::Date("deadline.date")),
            "{text}"
        );
    }
}

/// Phase 4B: a Floating due date is `YYYY-MM-DDThh:mm:ss` and an optional fraction of one to
/// nine digits, with no offset. It must be exact to the microsecond, as in
/// `rfc3339_input_must_be_exact_to_the_microsecond`, and is never rounded.
#[test]
fn local_date_times_are_exact_and_have_no_offset() {
    let parse = |text| time::parse_local_datetime("due.date", text);
    for (text, expected) in [
        ("2026-12-15T10:30:00", "2026-12-15T10:30:00"),
        ("2026-12-15T10:30:00.1", "2026-12-15T10:30:00.1"),
        ("2026-12-15T10:30:00.12", "2026-12-15T10:30:00.12"),
        ("2026-12-15T10:30:00.123", "2026-12-15T10:30:00.123"),
        ("2026-12-15T10:30:00.1234", "2026-12-15T10:30:00.1234"),
        ("2026-12-15T10:30:00.12345", "2026-12-15T10:30:00.12345"),
        ("2026-12-15T10:30:00.123456", "2026-12-15T10:30:00.123456"),
        // Digits below a microsecond are exact when they are zero.
        ("2026-12-15T10:30:00.1234560", "2026-12-15T10:30:00.123456"),
        ("2026-12-15T10:30:00.12345600", "2026-12-15T10:30:00.123456"),
        (
            "2026-12-15T10:30:00.123456000",
            "2026-12-15T10:30:00.123456",
        ),
        ("2026-12-15T10:30:00.000000000", "2026-12-15T10:30:00"),
        // The range of the form.
        ("0000-01-01T00:00:00", "0000-01-01T00:00:00"),
        ("9999-12-31T23:59:59.999999", "9999-12-31T23:59:59.999999"),
    ] {
        assert_eq!(parse(text), Ok(local(expected)), "{text}");
    }
    for text in [
        "2026-12-15T10:30:00.1234567",
        "2026-12-15T10:30:00.12345678",
        "2026-12-15T10:30:00.123456789",
        "2026-12-15T10:30:00.000000001",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::SubMicrosecond("due.date")),
            "{text}"
        );
    }
    // chrono would drop the digits after the ninth, so ten or more are refused before it.
    for text in [
        "2026-12-15T10:30:00.1234560000",
        "2026-12-15T10:30:00.0000000000",
        "2026-12-15T10:30:00.123456789123",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::FractionDigits("due.date")),
            "{text}"
        );
    }
    for text in ["2016-12-31T23:59:60", "2016-12-31T23:59:60.5"] {
        assert_eq!(
            parse(text),
            Err(DomainError::LeapSecond("due.date")),
            "{text}"
        );
    }
    for text in [
        "",
        "2026-12-15",
        "2026-12-15T10:30",
        "2026-12-15T10:30:0",
        "2026-12-15t10:30:00",
        "2026-12-15 10:30:00",
        "2026-12-15T10:30:00Z",
        "2026-12-15T10:30:00z",
        "2026-12-15T10:30:00+09:00",
        "2026-12-15T10:30:00+00:00",
        "2026-12-15T10:30:00.123Z",
        "2026-12-15T10:30:00.",
        "2026-12-15T10:30:00.12a",
        "2026-12-15T10:30:00,5",
        "2026-12-15T10:30:00 ",
        "+2026-12-15T10:30:00",
        "2026-12-15T1:30:00",
        "2026-12-15T24:00:00",
        "2026-12-15T10:60:00",
        "2026-12-15T10:30:61",
        "2026-02-30T10:30:00",
    ] {
        assert_eq!(
            parse(text),
            Err(DomainError::LocalDateTime("due.date")),
            "{text}"
        );
    }
}
