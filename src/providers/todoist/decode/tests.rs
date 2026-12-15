//! Decoding and its errors (spec 6.4, 7.1, 10.2: DTO, secrets): the classification table row
//! by row, positions made only of known names and indexes, no data after the page, and no
//! input in an error's `Display`, `Debug`, source chain or a `tracing` record.

use std::{
    error::Error as _,
    io,
    sync::{Arc, Mutex},
};

use serde::de::IgnoredAny;
use serde_json::{Value, error::Category, json};
use tracing_subscriber::{Layer, filter::LevelFilter, layer::SubscriberExt};

use super::{LabelBudget, LabelLimit, PageError, PageErrorKind, SafePath, Step, kind_of};
use crate::{
    domain::DomainError,
    providers::todoist::{
        convert,
        test_support::{
            assert_fails, failure, one, page, personal_project, projects, shown, success, task,
            tasks, tasks_with_labels, with,
        },
    },
};

const RESULTS: Step = Step::Key("results");
const NEXT_CURSOR: Step = Step::Key("next_cursor");

/// Every row of the table in spec 6.4, on the classification function itself. `Io` cannot
/// come from a body in memory, and the last row from no body: serde reports data errors only
/// at the page, its two attributes and the items.
#[test]
fn the_classification_table_row_by_row() {
    let at = |steps: &[Step]| SafePath::new(steps.to_vec());
    let paths = [
        at(&[]),
        at(&[RESULTS]),
        at(&[NEXT_CURSOR]),
        at(&[RESULTS, Step::Index(3)]),
        at(&[RESULTS, Step::Index(3), Step::Key("due"), Step::Key("date")]),
        at(&[Step::Unknown]),
    ];
    for category in [Category::Syntax, Category::Eof, Category::Io] {
        for path in &paths {
            assert_eq!(
                kind_of(category, path),
                PageErrorKind::InvalidJson,
                "{category:?} {path}"
            );
        }
    }
    let data = |steps: &[Step]| kind_of(Category::Data, &at(steps));
    // The page is not an object.
    assert_eq!(data(&[]), PageErrorKind::InvalidPage);
    // `results` is not an array, or has 201 items or more.
    assert_eq!(data(&[RESULTS]), PageErrorKind::InvalidPage);
    // `next_cursor` is neither a string nor `null`.
    assert_eq!(data(&[NEXT_CURSOR]), PageErrorKind::InvalidCursor);
    // An item is not an object, or repeats an attribute.
    assert_eq!(
        data(&[RESULTS, Step::Index(0)]),
        PageErrorKind::InvalidField
    );
    // An attribute of an item, at any depth, the 1,025th label included.
    for below in [
        vec![Step::Key("name")],
        vec![Step::Key("labels")],
        vec![Step::Key("labels"), Step::Index(4)],
        vec![Step::Key("due"), Step::Key("date")],
        vec![Step::Unknown],
    ] {
        let mut steps = vec![RESULTS, Step::Index(17)];
        steps.extend(below);
        assert_eq!(data(&steps), PageErrorKind::InvalidField, "{}", at(&steps));
    }
    // Anything else.
    for steps in [
        &[Step::Unknown][..],
        &[Step::Key("id")],
        &[RESULTS, Step::Unknown],
        &[RESULTS, Step::Key("id")],
        &[NEXT_CURSOR, Step::Index(0)],
        &[Step::Index(0)],
    ] {
        assert_eq!(data(steps), PageErrorKind::InvalidPage, "{}", at(steps));
    }
}

/// The rows a body can reach, end to end, for both lists.
#[test]
fn bodies_are_classified_by_the_table() {
    let budget = LabelBudget::new();
    let both = |body: &[u8], kind, position: &str| {
        assert_fails(super::projects(body), kind, position);
        assert_fails(super::tasks(body, &budget), kind, position);
    };
    // Syntax and Eof.
    // The position is where parsing stopped: here the first item.
    both(
        br#"{"results": [,], "next_cursor": null}"#,
        PageErrorKind::InvalidJson,
        "results[0]",
    );
    both(
        br#"{"results": [], "next_cursor": nul}"#,
        PageErrorKind::InvalidJson,
        "next_cursor",
    );
    both(
        br#"{"results": [], "next_cursor" null}"#,
        PageErrorKind::InvalidJson,
        "",
    );
    both(br#"{"results": ["#, PageErrorKind::InvalidJson, "results");
    both(b"", PageErrorKind::InvalidJson, "");
    // Cut before the first key: serde_path_to_error places it at an unknown key.
    both(b"{", PageErrorKind::InvalidJson, "?");
    // Not UTF-8, a lone surrogate and a number out of range are syntax errors too.
    both(
        b"{\"results\": [], \"next_cursor\": \"\xff\"}",
        PageErrorKind::InvalidJson,
        "next_cursor",
    );
    both(
        br#"{"results": [], "next_cursor": "\ud800"}"#,
        PageErrorKind::InvalidJson,
        "next_cursor",
    );
    // A number beyond `f64` where a value is read; serde_json skips an unknown attribute's
    // number without converting it.
    both(
        br#"{"results": [], "next_cursor": 1e400}"#,
        PageErrorKind::InvalidJson,
        "next_cursor",
    );
    let skipped = br#"{"results": [], "next_cursor": null, "x": 1e400}"#;
    success(super::projects(skipped));
    success(super::tasks(skipped, &budget));
    // serde_json skips an unknown attribute's value without recursion and without its depth
    // limit of 128, so deep nesting there is skipped. Where IE reads a value, nesting stops at
    // the first level with a type error.
    let deep = |nested: &str| {
        format!(
            r#"{{"results": [], "next_cursor": {nested}, "x": {}{}}}"#,
            "[".repeat(10_000),
            "]".repeat(10_000)
        )
    };
    success(super::projects(deep("null").as_bytes()));
    success(super::tasks(deep("null").as_bytes(), &budget));
    let nested = format!("{}{}", "[".repeat(200), "]".repeat(200));
    both(
        deep(&nested).as_bytes(),
        PageErrorKind::InvalidCursor,
        "next_cursor",
    );

    // Data at the page.
    for value in ["[]", "1", "\"page\"", "null", "true"] {
        both(value.as_bytes(), PageErrorKind::InvalidPage, "");
    }
    // Data at `results`.
    for value in ["{}", "1", "\"x\"", "true"] {
        let body = format!(r#"{{"results": {value}, "next_cursor": null}}"#);
        both(body.as_bytes(), PageErrorKind::InvalidPage, "results");
    }
    // Data at `next_cursor`.
    for value in ["1", "true", "[]", "{}", r#"["a"]"#] {
        let body = format!(r#"{{"results": [], "next_cursor": {value}}}"#);
        both(body.as_bytes(), PageErrorKind::InvalidCursor, "next_cursor");
    }
    // Data at an item and below it.
    both(&one(json!(1)), PageErrorKind::InvalidField, "results[0]");
    assert_fails(
        super::projects(&page(
            [
                personal_project(),
                with(personal_project(), "name", json!(1)),
            ],
            Value::Null,
        )),
        PageErrorKind::InvalidField,
        "results[1].name",
    );
    assert_fails(
        super::tasks(
            &page(
                [task(), task(), with(task(), "due", json!({"date": 1}))],
                Value::Null,
            ),
            &budget,
        ),
        PageErrorKind::InvalidField,
        "results[2].due.date",
    );
}

/// B4-4 (a): serde_json 1.0.154 counts the nesting of a value it reads and stops at 128
/// levels, but skips an unknown attribute's value (`IgnoredAny`) in a loop that counts no depth
/// (`Deserializer::ignore_value`). IE adds no limit of its own: unknown attributes nested past
/// 128 levels, at the page, in an item and in a nested object, are skipped; the known
/// attributes before and after them are read as usual; invalid JSON inside them is still
/// `todoist.invalid_json`. Time and memory of such bodies are measured in Phase 4D.
#[test]
fn unknown_attributes_are_skipped_at_any_depth() {
    let arrays = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let objects = |depth: usize| format!("{}1{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
    let mixed = |depth: usize| format!("{}1{}", r#"[{"a":"#.repeat(depth), "}]".repeat(depth));

    // The facts: a value serde_json reads stops at 128 levels, a skipped value does not.
    assert!(serde_json::from_str::<Value>(&arrays(127)).is_ok());
    for deep in [arrays(128), objects(128), mixed(64)] {
        let error = serde_json::from_str::<Value>(&deep).map(drop).unwrap_err();
        assert_eq!(error.classify(), Category::Syntax);
    }
    assert!(serde_json::from_str::<IgnoredAny>(&arrays(100_000)).is_ok());

    // `0deep` sorts before every known attribute and `~deep` after them.
    let around = |value: Value| with(with(value, "0deep", json!("DEEP")), "~deep", json!("DEEP"));
    let body = |value: &Value, deep: &str| {
        serde_json::to_string(value)
            .unwrap()
            .replace(r#""DEEP""#, deep)
            .into_bytes()
    };
    let labelled = with(task(), "labels", json!(["a", "b"]));
    let due = json!({"date": "2026-12-15", "timezone": null, "is_recurring": false, "string": "x"});
    let task_page = around(json!({
        "results": [around(with(labelled.clone(), "due", around(due.clone())))],
        "next_cursor": "c",
    }));
    let project_page = around(json!({"results": [around(personal_project())], "next_cursor": "c"}));
    let plain_tasks = success(tasks(&page([with(labelled, "due", due)], json!("c"))));
    // The deep values come first and last at the page, in the item and in `due`.
    let template = serde_json::to_string(&task_page).unwrap();
    assert!(
        template.starts_with(r#"{"0deep":"DEEP","next_cursor":"c","results":[{"0deep":"DEEP","#)
    );
    assert!(template.contains(r#""due":{"0deep":"DEEP","date":"#));
    assert!(template.contains(r#""timezone":null,"~deep":"DEEP"},"#));
    assert!(template.ends_with(r#""~deep":"DEEP"}],"~deep":"DEEP"}"#));
    let plain_projects = success(projects(&page([personal_project()], json!("c"))));

    for deep in [
        arrays(129),
        objects(129),
        mixed(65),
        arrays(100_000),
        objects(100_000),
        mixed(50_000),
        // Numbers are skipped without a range check.
        format!("{}1e400{}", "[".repeat(200), "]".repeat(200)),
    ] {
        let budget = LabelBudget::new();
        let decoded = super::tasks(&body(&task_page, &deep), &budget);
        let converted = success(decoded.and_then(convert::tasks));
        assert_eq!(converted.items, plain_tasks.items);
        assert_eq!(converted.next_cursor.as_deref(), Some("c"));
        assert_eq!(budget.accepted(), 2);
        let converted = success(projects(&body(&project_page, &deep)));
        assert_eq!(converted.items, plain_projects.items);
        assert_eq!(converted.next_cursor.as_deref(), Some("c"));
    }

    // Invalid JSON deep inside an unknown attribute.
    let depth = 1_000;
    let open = "[".repeat(depth);
    let close = "]".repeat(depth);
    let keys = r#"{"a":"#.repeat(depth);
    let ends = "}".repeat(depth);
    let page_level = |deep: &str| {
        format!(r#"{{"0deep": {deep}, "results": [], "next_cursor": null}}"#).into_bytes()
    };
    let item_level = |deep: &str| {
        let item = with(task(), "0deep", json!("DEEP"));
        body(&json!({"results": [item], "next_cursor": null}), deep)
    };
    for deep in [
        format!("{open}{}", "]".repeat(depth - 1)),
        format!("{open}}}{}", "]".repeat(depth - 1)),
        format!("{open}nul{close}"),
        format!("{open}1,{close}"),
        format!("{open}1 2{close}"),
        format!("{open}01{close}"),
        format!("{keys}{{1:2}}{ends}"),
        format!(r#"{keys}{{"b" 2}}{ends}"#),
        format!("{keys}{ends}"),
    ] {
        for (body, position) in [
            (page_level(&deep), "?"),
            (item_level(&deep), "results[0].?"),
        ] {
            assert_fails(
                super::tasks(&body, &LabelBudget::new()),
                PageErrorKind::InvalidJson,
                position,
            );
        }
        assert_fails(
            super::projects(&page_level(&deep)),
            PageErrorKind::InvalidJson,
            "?",
        );
    }
    // Cut off inside the unknown attribute.
    let cut = format!(r#"{{"results": [], "0deep": {open}"#).into_bytes();
    assert_fails(
        super::tasks(&cut, &LabelBudget::new()),
        PageErrorKind::InvalidJson,
        "?",
    );
}

/// R1-N03: the budget's invariant. A new budget has `TOTAL` labels left. Each accepted label
/// takes exactly one, so `accepted` grows by exactly one. With none left, accepting fails with
/// the fetch's limit and changes nothing, however often it is tried: no wrap-around, no panic,
/// no recorded limit (recording is the labels reader's).
#[test]
fn a_budget_only_goes_down_one_label_at_a_time() {
    let budget = LabelBudget::new();
    assert_eq!(
        (budget.remaining.get(), budget.accepted()),
        (LabelBudget::TOTAL, 0)
    );
    assert!(!budget.is_exhausted());
    for accepted in 1..=3 {
        assert_eq!(budget.accept(), Ok(()));
        assert_eq!(
            (budget.remaining.get(), budget.accepted()),
            (LabelBudget::TOTAL - accepted, accepted)
        );
    }

    let budget = LabelBudget::with_remaining(1).unwrap();
    assert!(!budget.is_exhausted());
    assert_eq!(budget.accept(), Ok(()));
    assert_eq!(
        (budget.remaining.get(), budget.accepted()),
        (0, LabelBudget::TOTAL)
    );
    assert!(budget.is_exhausted());
    for _ in 0..3 {
        assert_eq!(budget.accept(), Err(LabelLimit::Total));
        assert_eq!(
            (budget.remaining.get(), budget.accepted()),
            (0, LabelBudget::TOTAL)
        );
        assert!(budget.is_exhausted());
        assert_eq!(budget.exceeded.get(), None);
    }
}

/// R1-N03: only tests start a budget with fewer labels left, and never with more than `TOTAL`.
#[test]
fn a_test_budget_never_starts_above_the_total() {
    for remaining in [0, 1, LabelBudget::TOTAL - 1, LabelBudget::TOTAL] {
        let budget = LabelBudget::with_remaining(remaining).unwrap();
        assert_eq!(budget.remaining.get(), remaining);
        assert_eq!(budget.accepted(), LabelBudget::TOTAL - remaining);
        assert_eq!(budget.is_exhausted(), remaining == 0);
        assert_eq!(budget.exceeded.get(), None);
    }
    for remaining in [LabelBudget::TOTAL + 1, u32::MAX] {
        assert!(LabelBudget::with_remaining(remaining).is_none());
    }
}

/// A label limit is classified before the table, which would make the fetch's limit an
/// invalid field.
#[test]
fn a_label_limit_comes_before_the_table() {
    let budget = LabelBudget::new();
    assert_fails(
        super::tasks(&tasks_with_labels(&[1_025]), &budget),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );
    assert_eq!(budget.exceeded.get(), None);
    // One label left, so the second label of a task is the fetch's 1,000,001st.
    let budget = LabelBudget::with_remaining(1).unwrap();
    assert_fails(
        super::tasks(&tasks_with_labels(&[0, 2]), &budget),
        PageErrorKind::TooManyLabels,
        "results[1].labels",
    );
    assert_eq!(budget.accepted(), LabelBudget::TOTAL);
    assert_eq!(budget.exceeded.get(), None);
}

/// R2-N01: a decode that reaches a label limit without going past it succeeds and records no
/// limit, so a later, unrelated syntax error decoded with the same budget is still
/// `invalid_json`. A limit left behind would turn it into `invalid_field` or
/// `too_many_labels`. The successes end exactly at a limit: a task's 1,024th label, the
/// fetch's 1,000,000th label (over two pages), and empty `labels` with nothing left.
#[test]
fn reaching_a_label_limit_leaves_nothing_for_the_next_error() {
    // Outside `labels`, so they spend nothing.
    let broken: [(&[u8], &str); 2] = [
        (br#"{"results": [], "next_cursor": nul}"#, "next_cursor"),
        (br#"{"results": ["#, "results"),
    ];
    let cases: [(LabelBudget, &[&[usize]], u32); 3] = [
        (LabelBudget::new(), &[&[1_024]], 1_024),
        (
            LabelBudget::with_remaining(3).unwrap(),
            &[&[1], &[0, 2]],
            LabelBudget::TOTAL,
        ),
        (
            LabelBudget::with_remaining(0).unwrap(),
            &[&[0], &[0, 0]],
            LabelBudget::TOTAL,
        ),
    ];
    for (budget, pages, accepted) in cases {
        for counts in pages {
            let decoded = super::tasks(&tasks_with_labels(counts), &budget);
            let page = success(decoded.and_then(convert::tasks));
            let read: Vec<usize> = page
                .items
                .iter()
                .map(|task| task.fields().labels.len())
                .collect();
            assert_eq!(read, *counts);
        }
        let left = budget.exceeded.get();
        assert_eq!(budget.accepted(), accepted);
        for (body, position) in broken {
            // The classification first: it is what a limit left behind would change.
            assert_fails(
                super::tasks(body, &budget),
                PageErrorKind::InvalidJson,
                position,
            );
            assert_eq!(budget.accepted(), accepted);
            assert_eq!(budget.exceeded.get(), None);
        }
        assert_eq!(left, None);
    }
}

/// Only white space may follow the page.
#[test]
fn nothing_but_white_space_may_follow_the_page() {
    let budget = LabelBudget::new();
    let valid = br#"{"results": [], "next_cursor": null}"#;
    for after in ["", " ", "\n\t\r "] {
        let body = [&valid[..], after.as_bytes()].concat();
        success(super::projects(&body));
        success(super::tasks(&body, &budget));
    }
    for after in ["x", "{}", " []", "null", "\n1", ",", "}"] {
        let body = [&valid[..], after.as_bytes()].concat();
        let error = failure(super::projects(&body));
        assert_eq!(
            (error.kind(), error.position()),
            (PageErrorKind::InvalidJson, None)
        );
        let error = failure(super::tasks(&body, &budget));
        assert_eq!(
            (error.kind(), error.position()),
            (PageErrorKind::InvalidJson, None)
        );
    }
}

/// A position keeps known attribute names and indexes only: other keys become `?`, even
/// below a known name, and the input's key is not kept.
#[test]
fn positions_keep_only_known_names_and_indexes() {
    assert_eq!(
        SafePath::new(vec![
            RESULTS,
            Step::Index(17),
            Step::Key("due"),
            Step::Key("date")
        ])
        .to_string(),
        "results[17].due.date"
    );
    assert_eq!(
        SafePath::new(vec![RESULTS, Step::Index(3), Step::Unknown]).to_string(),
        "results[3].?"
    );
    assert_eq!(SafePath::new(vec![]).to_string(), "");

    let item = serde_json::to_string(&personal_project()).unwrap();
    let cut = |rest: &str| format!(r#"{{"results":[{item}, {}"#, rest);
    for (body, position) in [
        (cut(r#"{"SECRET-KEY-1": tru"#), "results[1].?"),
        // serde_json skips an unknown attribute's value whole, so no position is recorded
        // below its key.
        (
            cut(r#"{"name": "x", "SECRET-KEY-1": [1, {"SECRET-KEY-2": [1, @"#),
            "results[1].?",
        ),
        (cut(r#"{"SECRET-KEY-1": {"date": @"#), "results[1].?"),
        // A known name is kept as such, also where the object does not read it.
        (cut(r#"{"due": {"SECRET-KEY-1": @"#), "results[1].due"),
        (cut(r#"{"NAME": @"#), "results[1].?"),
        (cut(r#"{"name ": @"#), "results[1].?"),
    ] {
        let error = failure(projects(body.as_bytes()));
        assert_eq!(error.kind(), PageErrorKind::InvalidJson);
        assert_eq!(shown(&error), position);
        assert!(!format!("{error:?}").contains("SECRET"));
    }
    let body = br#"{"SECRET-KEY-1": [@"#;
    assert_eq!(shown(&failure(projects(body))), "?");
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

const MARK: &str = "MARK-7f3c";

/// Everything the error shows: `Display` and `Debug` of it and of every source.
fn shown_everywhere(error: &PageError) -> String {
    let mut text = format!("{error} {error:?} {error:#?} {}", shown(error));
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(&format!(" {cause} {cause:?}"));
        source = cause.source();
    }
    text
}

/// R-4: marked input (labels, values, unknown attribute names and values, a cursor, data after
/// the page) is in no error's `Display`, `Debug` or source chain, and in no `tracing` record of
/// any target, whether decoding records anything itself or a caller logs the error.
#[test]
fn no_error_or_record_shows_input() {
    let marked = |value: &str| format!("{MARK}-{value}");
    let label_page = {
        let labels: Vec<Value> = (0..1_025)
            .map(|label| json!(marked(&label.to_string())))
            .collect();
        one(with(task(), "labels", Value::Array(labels)))
    };
    let bodies: Vec<(Vec<u8>, PageErrorKind)> = vec![
        (label_page, PageErrorKind::InvalidField),
        (
            one(with(task(), "labels", json!([marked("a"), 1]))),
            PageErrorKind::InvalidField,
        ),
        (
            one(with(task(), "content", json!([marked("content")]))),
            PageErrorKind::InvalidField,
        ),
        (
            one(with(task(), "priority", json!(marked("1")))),
            PageErrorKind::InvalidField,
        ),
        (
            one(with(
                with(task(), &marked("key"), json!(marked("value"))),
                "user_id",
                Value::Null,
            )),
            PageErrorKind::InvalidField,
        ),
        (
            one(with(
                task(),
                "due",
                json!({"date": marked("date"), "timezone": null, "is_recurring": false, "string": marked("string")}),
            )),
            PageErrorKind::InvalidValue,
        ),
        (
            one(with(
                task(),
                "due",
                json!({"date": "2026-12-15T00:00:00+09:00", "timezone": marked("zone"), "is_recurring": false, "string": "x"}),
            )),
            PageErrorKind::InvalidField,
        ),
        (
            one(with(
                task(),
                "due",
                json!({"date": "2026-12-15T00:00:00Z", "timezone": "", "is_recurring": false, "string": marked("string")}),
            )),
            PageErrorKind::InvalidValue,
        ),
        (
            one(with(task(), "id", json!(""))),
            PageErrorKind::InvalidValue,
        ),
        (
            page([task()], json!([marked("cursor")])),
            PageErrorKind::InvalidCursor,
        ),
        (
            page([task()], json!({(marked("cursor")): 1})),
            PageErrorKind::InvalidCursor,
        ),
        (
            format!(
                r#"{{"results": [], "next_cursor": "{}"}} {}"#,
                marked("cursor"),
                marked("after")
            )
            .into_bytes(),
            PageErrorKind::InvalidJson,
        ),
        (
            format!(
                r#"{{"results": [{{"{}": "{}" @"#,
                marked("key"),
                marked("value")
            )
            .into_bytes(),
            PageErrorKind::InvalidJson,
        ),
        (
            format!(r#"{{"{}": [@"#, marked("key")).into_bytes(),
            PageErrorKind::InvalidJson,
        ),
        (marked("body").into_bytes(), PageErrorKind::InvalidJson),
    ];

    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .with_writer(move || writer.clone())
            .with_filter(LevelFilter::TRACE),
    );
    tracing::subscriber::with_default(subscriber, || {
        for (body, kind) in &bodies {
            let budget = LabelBudget::new();
            let error = failure(super::tasks(body, &budget).and_then(convert::tasks));
            assert_eq!(error.kind(), *kind, "{error}");
            let text = shown_everywhere(&error);
            assert!(!text.contains(MARK), "{text}");
            tracing::warn!(
                code = error.code(),
                position = %shown(&error),
                error = %error,
                debug = ?error,
                "the page failed"
            );
        }
        // A whole fetch whose labels are over the total, with marked names.
        let budget = LabelBudget::with_remaining(0).unwrap();
        let error = failure(super::tasks(
            &one(with(task(), "labels", json!([marked("over")]))),
            &budget,
        ));
        assert_eq!(error.kind(), PageErrorKind::TooManyLabels);
        assert!(!shown_everywhere(&error).contains(MARK));
        tracing::warn!(error = %error, debug = ?error, "the fetch failed");
        // Projects too, with a Domain error as the source.
        let project = with(personal_project(), "created_at", json!(marked("time")));
        let error = failure(projects(&one(project)));
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some("project created_at is not an RFC 3339 date and time")
        );
        assert!(!shown_everywhere(&error).contains(MARK));
        tracing::warn!(error = %error, debug = ?error, "the page failed");
    });
    let records = captured.text();
    assert_eq!(
        records.matches("failed").count(),
        bodies.len() + 2,
        "{records}"
    );
    assert!(!records.contains(MARK), "{records}");
}

/// The source of a Domain error is the `DomainError`, which names a field; decode errors have
/// no source.
#[test]
fn only_domain_errors_have_a_source() {
    let error = failure(tasks(&one(with(task(), "priority", json!(5)))));
    assert_eq!(error.code(), "todoist.invalid_value");
    assert_eq!(
        error
            .source()
            .and_then(|source| source.downcast_ref::<DomainError>()),
        Some(&DomainError::Priority)
    );
    let error = failure(tasks(&one(with(task(), "priority", json!("5")))));
    assert_eq!(error.code(), "todoist.invalid_field");
    assert!(error.source().is_none());
    let error = failure(tasks(b"{"));
    assert!(error.source().is_none());
}

/// Each kind has its stable code and a fixed message.
#[test]
fn codes_and_messages_are_fixed() {
    for (kind, code) in [
        (PageErrorKind::InvalidJson, "todoist.invalid_json"),
        (PageErrorKind::InvalidPage, "todoist.invalid_page"),
        (PageErrorKind::InvalidCursor, "todoist.invalid_cursor"),
        (PageErrorKind::InvalidField, "todoist.invalid_field"),
        (PageErrorKind::InvalidValue, "todoist.invalid_value"),
        (PageErrorKind::TooManyLabels, "todoist.too_many_labels"),
    ] {
        let error = PageError::new(kind, None);
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), kind.message());
    }
}
