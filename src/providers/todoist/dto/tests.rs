//! The DTO readers (spec 6.4, 10.2: DTO, the `labels` limit N-1 and the label total N-3):
//! only objects are read, arrays are limited while they are read and build nothing past their
//! limit, and one label budget counts the labels of every page of a fetch.

use std::cell::Cell;

use serde::{
    Deserialize, Deserializer,
    de::{DeserializeSeed, IgnoredAny, value::SeqDeserializer},
};
use serde_json::{Value, json};

use super::{BoundedVec, Field, LabelsSeed, MAX_PAGE_ITEMS, MAX_TASK_LABELS, PEAK_CAPACITY};
use crate::providers::todoist::{
    convert,
    decode::{self, LabelBudget, PageErrorKind},
    test_support::{
        assert_fails, one, page, personal_project, success, task, tasks_with_labels, with, without,
    },
};

fn reset_peak() {
    PEAK_CAPACITY.with(|peak| peak.set(0));
}

fn peak() -> usize {
    PEAK_CAPACITY.with(Cell::get)
}

fn tasks_page(body: &[u8], budget: &LabelBudget) -> super::PageDto<super::TaskDto> {
    success(decode::tasks(body, budget))
}

fn results<T>(page: super::PageDto<T>) -> Vec<T> {
    match page.results {
        Field::Value(results) => results.into_vec(),
        Field::Missing | Field::Null => panic!("results was decoded"),
    }
}

thread_local! {
    static BUILT: Cell<usize> = const { Cell::new(0) };
}

/// An array element that counts how many were built.
struct Counted;

impl<'de> Deserialize<'de> for Counted {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        IgnoredAny::deserialize(deserializer)?;
        BUILT.with(|built| built.set(built.get() + 1));
        Ok(Counted)
    }
}

/// A page with one task whose `labels` is the given JSON text, which may be malformed after
/// the elements that matter.
fn task_with_raw_labels(labels: &str) -> Vec<u8> {
    let text = String::from_utf8(one(with(task(), "labels", json!("@RAW@")))).unwrap();
    text.replace("\"@RAW@\"", labels).into_bytes()
}

fn empty_labels(count: usize) -> String {
    vec!["\"\""; count].join(",")
}

/// serde_json reads a derived struct from an array too. Pages, items and the `due`,
/// `deadline` and `duration` objects are read only from objects.
#[test]
fn only_objects_are_read_as_pages_items_and_nested_objects() {
    for value in [
        json!([]),
        json!([1, 2]),
        json!(1),
        json!("x"),
        json!(true),
        Value::Null,
    ] {
        let body = serde_json::to_vec(&value).unwrap();
        assert_fails(decode::projects(&body), PageErrorKind::InvalidPage, "");
        let budget = LabelBudget::new();
        assert_fails(
            decode::tasks(&body, &budget),
            PageErrorKind::InvalidPage,
            "",
        );
        assert_fails(
            decode::projects(&one(value.clone())),
            PageErrorKind::InvalidField,
            "results[0]",
        );
        assert_fails(
            decode::tasks(&one(value.clone()), &budget),
            PageErrorKind::InvalidField,
            "results[0]",
        );
        if value.is_null() {
            // `null` is the absence of a due date, deadline or duration.
            continue;
        }
        for name in ["due", "deadline", "duration"] {
            assert_fails(
                decode::tasks(&one(with(task(), name, value.clone())), &budget),
                PageErrorKind::InvalidField,
                &format!("results[0].{name}"),
            );
        }
    }
}

/// serde_json reads a derived struct from an array, in the order of its fields, and the derive
/// fills the fields the array lacks with their defaults: a plain derived DTO accepts `[]`.
/// Read as [`super::Object`] or by the seeds, such arrays are not objects.
#[test]
fn arrays_in_the_order_of_the_fields_are_not_objects() {
    assert!(serde_json::from_str::<super::ProjectDto>("[]").is_ok());
    assert!(serde_json::from_str::<super::DurationDto>(r#"[30, "minute"]"#).is_ok());
    assert!(serde_json::from_str::<super::Object<super::ProjectDto>>("[]").is_err());
    assert!(
        serde_json::from_str::<super::Object<super::DurationDto>>(r#"[30, "minute"]"#).is_err()
    );

    let budget = LabelBudget::new();
    let project = json!([
        "2203306141",
        "Inbox",
        "",
        "charcoal",
        null,
        null,
        null,
        0,
        0,
        null,
        null,
        false,
        false,
        false,
        true,
        false,
        "list",
        null,
        null
    ]);
    assert_fails(
        decode::projects(&one(project)),
        PageErrorKind::InvalidField,
        "results[0]",
    );
    let task_fields = json!([
        "6X7rM8997g3RQmvh",
        "Buy milk",
        "",
        1,
        [],
        "2203306141",
        null,
        null,
        1,
        -1,
        null,
        false,
        "2671355",
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null
    ]);
    assert_fails(
        decode::tasks(&one(task_fields), &budget),
        PageErrorKind::InvalidField,
        "results[0]",
    );
    for (name, value) in [
        ("duration", json!([30, "minute"])),
        ("deadline", json!(["2026-12-20", "en"])),
        ("due", json!(["2026-12-15", null, false, "Dec 15", "en"])),
    ] {
        assert_fails(
            decode::tasks(&one(with(task(), name, value)), &budget),
            PageErrorKind::InvalidField,
            &format!("results[0].{name}"),
        );
    }
    let body = serde_json::to_vec(&json!([[personal_project()], null])).unwrap();
    assert_fails(decode::projects(&body), PageErrorKind::InvalidPage, "");
    let body = serde_json::to_vec(&json!([[task()], null])).unwrap();
    assert_fails(
        decode::tasks(&body, &budget),
        PageErrorKind::InvalidPage,
        "",
    );
}

/// 0, 1, 199 and 200 items are read; the vector never asks for more than 200 slots.
#[test]
fn a_page_holds_up_to_200_items() {
    for count in [0, 1, 199, 200] {
        reset_peak();
        let body = page(vec![personal_project(); count], Value::Null);
        let decoded = success(decode::projects(&body));
        let Field::Value(items) = &decoded.results else {
            panic!("results was decoded");
        };
        assert_eq!(items.as_vec().len(), count);
        assert!(items.as_vec().capacity() <= MAX_PAGE_ITEMS, "{count}");
        assert!(peak() <= MAX_PAGE_ITEMS, "{count}");
        assert_eq!(success(convert::projects(decoded)).items.len(), count);

        let body = page(vec![task(); count], Value::Null);
        let budget = LabelBudget::new();
        assert_eq!(results(tasks_page(&body, &budget)).len(), count);
    }
    // A full page fills exactly the 200 slots it may have: `Vec::push` alone would make 256.
    reset_peak();
    let body = page(vec![personal_project(); 200], Value::Null);
    let decoded = success(decode::projects(&body));
    let Field::Value(items) = &decoded.results else {
        panic!("results was decoded");
    };
    assert_eq!(items.as_vec().capacity(), MAX_PAGE_ITEMS);
    assert_eq!(peak(), MAX_PAGE_ITEMS);
}

/// The 201st item fails the page. It is only checked for: an element that counts its
/// construction is built 200 times, and an item that is not an object fails at `results`, not
/// at `results[200]` as reading it would. Nothing after it is parsed: the rest of the body is
/// not JSON, which would be `todoist.invalid_json` if it were read.
#[test]
fn the_201st_item_fails_the_page_without_being_built() {
    BUILT.with(|built| built.set(0));
    let array = format!("[{}]", vec!["{}"; 201].join(","));
    let read: Result<BoundedVec<Counted, MAX_PAGE_ITEMS>, _> = serde_json::from_str(&array);
    assert!(read.is_err());
    assert_eq!(BUILT.with(Cell::get), MAX_PAGE_ITEMS);

    reset_peak();
    let mut items = vec![personal_project(); 200];
    items.push(json!([]));
    assert_fails(
        decode::projects(&page(items, Value::Null)),
        PageErrorKind::InvalidPage,
        "results",
    );
    assert_eq!(peak(), MAX_PAGE_ITEMS);

    let budget = LabelBudget::new();
    let mut items = vec![task(); 200];
    items.push(json!([]));
    assert_fails(
        decode::tasks(&page(items, Value::Null), &budget),
        PageErrorKind::InvalidPage,
        "results",
    );

    let item = serde_json::to_string(&personal_project()).unwrap();
    let body = format!(
        r#"{{"results":[{}, {{}}, @@@ {}"#,
        vec![item; 200].join(","),
        "[".repeat(1_000)
    );
    assert_fails(
        decode::projects(body.as_bytes()),
        PageErrorKind::InvalidPage,
        "results",
    );
    let item = serde_json::to_string(&task()).unwrap();
    let body = format!(r#"{{"results":[{}, {{}}, @@@"#, vec![item; 200].join(","));
    assert_fails(
        decode::tasks(body.as_bytes(), &LabelBudget::new()),
        PageErrorKind::InvalidPage,
        "results",
    );
}

/// An iterator whose size hint claims a million elements it does not have.
struct Boastful<I>(I);

impl<I: Iterator> Iterator for Boastful<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (1_000_000, Some(1_000_000))
    }
}

/// The arrays reserve nothing from the size hint: serde_json gives none, so a sequence that
/// claims a million elements stands in for an input that could.
#[test]
fn no_capacity_is_taken_from_a_size_hint() {
    let elements =
        || SeqDeserializer::<_, serde::de::value::Error>::new(Boastful(["a", "b"].into_iter()));
    let items = BoundedVec::<String, MAX_PAGE_ITEMS>::deserialize(elements()).unwrap();
    assert_eq!(items.as_vec().len(), 2);
    assert!(items.as_vec().capacity() <= 4);

    let budget = LabelBudget::new();
    let labels = LabelsSeed { budget: &budget }
        .deserialize(elements())
        .unwrap();
    assert_eq!(labels, ["a", "b"]);
    assert!(labels.capacity() <= 4);
}

/// N-1: a task holds 0 to 1,024 labels; its vector never asks for more than 1,024 slots.
#[test]
fn a_task_holds_up_to_1024_labels() {
    for count in [0, 1, 1_023, 1_024] {
        reset_peak();
        let budget = LabelBudget::new();
        let decoded = tasks_page(&tasks_with_labels(&[count]), &budget);
        let tasks = success(convert::tasks(decoded));
        assert_eq!(tasks.items[0].fields().labels.len(), count);
        assert!(tasks.items[0].fields().labels.capacity() <= MAX_TASK_LABELS);
        assert!(peak() <= MAX_TASK_LABELS);
        assert_eq!(budget.accepted(), u32::try_from(count).unwrap());
    }
    let budget = LabelBudget::new();
    let decoded = tasks_page(&tasks_with_labels(&[1_024]), &budget);
    let tasks = success(convert::tasks(decoded));
    assert_eq!(tasks.items[0].fields().labels.capacity(), MAX_TASK_LABELS);
}

/// N-1: the 1,025th label fails the whole page as `todoist.invalid_field` at the labels. It is
/// only checked for: as an object it still fails at `labels`, where reading it as a `String`
/// would fail at `labels[1024]`, and the budget counts the 1,024 labels read. What follows it
/// is not parsed.
#[test]
fn the_1025th_label_fails_the_page_without_being_built() {
    reset_peak();
    let budget = LabelBudget::new();
    assert_fails(
        decode::tasks(&tasks_with_labels(&[1_025]), &budget),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );
    assert_eq!(budget.accepted(), 1_024);
    assert_eq!(peak(), MAX_TASK_LABELS);

    let budget = LabelBudget::new();
    let labels = format!("[{},{{}}]", empty_labels(1_024));
    assert_fails(
        decode::tasks(&task_with_raw_labels(&labels), &budget),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );
    assert_eq!(budget.accepted(), 1_024);

    let labels = format!("[{},\"\", @@@ {}", empty_labels(1_024), "[".repeat(1_000));
    assert_fails(
        decode::tasks(&task_with_raw_labels(&labels), &LabelBudget::new()),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );

    // Nothing is given back. The limit that stopped the decode is not left behind: the next
    // page decodes with what remains.
    let decoded = tasks_page(&tasks_with_labels(&[3]), &budget);
    assert!(matches!(&results(decoded)[0].labels, Field::Value(labels) if labels.len() == 3));
    assert_eq!(budget.accepted(), 1_027);
}

/// N-1: a million labels in one task, within the body size limit, stop at the 1,025th, and
/// the task's vector never has more than 1,024 slots.
#[test]
fn a_million_labels_in_one_task_stop_at_the_1025th() {
    reset_peak();
    let budget = LabelBudget::new();
    let body = tasks_with_labels(&[1_000_000]);
    assert!(body.len() < 32 * 1024 * 1024);
    assert_fails(
        decode::tasks(&body, &budget),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );
    assert_eq!(budget.accepted(), 1_024);
    assert_eq!(peak(), MAX_TASK_LABELS);
}

/// `labels` must be an array of strings: the array itself is at `labels`, an element at
/// `labels[j]`. Only the labels read before the error are counted.
#[test]
fn labels_must_be_an_array_of_strings() {
    for value in [json!("x"), json!(1), json!({}), json!(true)] {
        assert_fails(
            decode::tasks(&one(with(task(), "labels", value)), &LabelBudget::new()),
            PageErrorKind::InvalidField,
            "results[0].labels",
        );
    }
    for value in [json!(1), Value::Null, json!([]), json!({}), json!(false)] {
        let budget = LabelBudget::new();
        let labels = json!(["a", "b", value]);
        assert_fails(
            decode::tasks(&one(with(task(), "labels", labels)), &budget),
            PageErrorKind::InvalidField,
            "results[0].labels[2]",
        );
        assert_eq!(budget.accepted(), 2);
    }
    // `null` for the whole array is a `Field::Null`, rejected by conversion.
    let budget = LabelBudget::new();
    let decoded = tasks_page(&one(with(task(), "labels", Value::Null)), &budget);
    assert_fails(
        convert::tasks(decoded),
        PageErrorKind::InvalidField,
        "results[0].labels",
    );
}

/// A page of 200 tasks with 1,024 labels each is within both limits.
#[test]
fn a_page_of_200_tasks_with_1024_labels_each_is_accepted() {
    reset_peak();
    let budget = LabelBudget::new();
    let decoded = tasks_page(&tasks_with_labels(&[1_024; 200]), &budget);
    assert_eq!(budget.accepted(), 204_800);
    assert!(peak() <= MAX_TASK_LABELS);
    let tasks = success(convert::tasks(decoded));
    assert_eq!(tasks.items.len(), 200);
    assert!(
        tasks
            .items
            .iter()
            .all(|task| task.fields().labels.len() == 1_024)
    );
}

const FULL_PAGE: [usize; 200] = [1_024; 200];

/// N-3: one budget counts the labels of every page it is lent to. 999,999 and 1,000,000 are
/// accepted; with none left, tasks with empty or no labels still decode; the 1,000,001st label
/// fails as `todoist.too_many_labels` even in a task far below 1,024, and is never built.
#[test]
fn one_budget_accepts_a_million_labels_over_the_pages_of_a_fetch() {
    let budget = LabelBudget::new();
    for _ in 0..4 {
        tasks_page(&tasks_with_labels(&FULL_PAGE), &budget);
    }
    assert_eq!(budget.accepted(), 819_200);
    // 176 × 1,024 + 575 = 180,799.
    let mut fifth = vec![1_024; 176];
    fifth.push(575);
    tasks_page(&tasks_with_labels(&fifth), &budget);
    assert_eq!(budget.accepted(), 999_999);
    tasks_page(&tasks_with_labels(&[1]), &budget);
    assert_eq!(budget.accepted(), 1_000_000);

    let decoded = results(tasks_page(
        &page([task(), without(task(), "labels")], Value::Null),
        &budget,
    ));
    assert!(matches!(&decoded[0].labels, Field::Value(labels) if labels.is_empty()));
    assert!(decoded[1].labels.is_missing());
    assert_eq!(budget.accepted(), 1_000_000);

    reset_peak();
    // As an object, the label would fail at `labels[0]` if it were read as a `String`.
    for labels in [json!([{}]), json!(["a"]), json!(["a", "b", "c"])] {
        assert_fails(
            decode::tasks(&one(with(task(), "labels", labels)), &budget),
            PageErrorKind::TooManyLabels,
            "results[0].labels",
        );
        assert_eq!(budget.accepted(), 1_000_000);
    }
    assert_eq!(peak(), 0);
}

/// R1-N03: a label is counted only once it is read as a `String`. A label of another type
/// fails the page and spends nothing, even with few labels left. Over the pages of one fetch,
/// the budget counts every label read, and the label after the last one left is
/// `todoist.too_many_labels` without being counted.
#[test]
fn only_labels_that_were_read_are_counted() {
    let budget = LabelBudget::with_remaining(3).unwrap();
    for labels in [
        json!([1]),
        json!([null]),
        json!([[]]),
        json!([{}]),
        json!([true]),
    ] {
        assert_fails(
            decode::tasks(&one(with(task(), "labels", labels)), &budget),
            PageErrorKind::InvalidField,
            "results[0].labels[0]",
        );
        assert_eq!(budget.accepted(), LabelBudget::TOTAL - 3);
    }
    tasks_page(&tasks_with_labels(&[2]), &budget);
    assert_eq!(budget.accepted(), LabelBudget::TOTAL - 1);
    tasks_page(&tasks_with_labels(&[0, 1]), &budget);
    assert_eq!(budget.accepted(), LabelBudget::TOTAL);
    assert!(budget.is_exhausted());
    reset_peak();
    assert_fails(
        decode::tasks(&tasks_with_labels(&[1]), &budget),
        PageErrorKind::TooManyLabels,
        "results[0].labels",
    );
    assert_eq!(budget.accepted(), LabelBudget::TOTAL);
    assert_eq!(peak(), 0);
}

/// N-1 and N-3 apply on their own. Where both are reached at one label, the task's limit is
/// reported: with 998,976 labels before it, a task's 1,025th label is also the fetch's
/// 1,000,001st.
#[test]
fn the_task_limit_is_reported_when_both_limits_meet() {
    let budget = LabelBudget::new();
    for _ in 0..4 {
        tasks_page(&tasks_with_labels(&FULL_PAGE), &budget);
    }
    // 175 × 1,024 + 576 = 179,776, so 998,976 before the last task.
    let mut fifth = vec![1_024; 175];
    fifth.extend([576, 1_025]);
    assert_fails(
        decode::tasks(&tasks_with_labels(&fifth), &budget),
        PageErrorKind::InvalidField,
        "results[176].labels",
    );
    assert_eq!(budget.accepted(), 1_000_000);
}

/// Repeating a known attribute is an error at the object that repeats it, for derived and
/// hand-written readers alike; at the page itself it is a page error.
#[test]
fn a_repeated_attribute_is_rejected() {
    let workspace = crate::providers::todoist::test_support::workspace_project();
    let mut names = 0;
    for (fixture, name) in super::ATTRIBUTES.iter().filter_map(|&name| {
        [personal_project(), workspace.clone()]
            .into_iter()
            .find(|fixture| fixture.get(name).is_some())
            .map(|fixture| (fixture, name))
    }) {
        names += 1;
        assert_fails(
            decode::projects(&one_raw(&repeated(&fixture, name))),
            PageErrorKind::InvalidField,
            "results[0]",
        );
    }
    assert_eq!(names, 19);
    let task = task();
    let mut names = 0;
    for name in super::ATTRIBUTES
        .iter()
        .filter(|&&name| task.get(name).is_some())
    {
        names += 1;
        assert_fails(
            decode::tasks(&one_raw(&repeated(&task, name)), &LabelBudget::new()),
            PageErrorKind::InvalidField,
            "results[0]",
        );
    }
    assert_eq!(names, 21);
    let objects = [
        (
            "due",
            json!({"date": "2026-12-15", "timezone": null, "is_recurring": false, "string": "Dec 15", "lang": "en"}),
        ),
        ("deadline", json!({"date": "2026-12-20", "lang": "en"})),
        ("duration", json!({"amount": 30, "unit": "minute"})),
    ];
    for (object, value) in objects {
        let names: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
        for name in names {
            let text =
                serde_json::to_string(&with(task.clone(), object, json!("@OBJECT@"))).unwrap();
            let text = text.replace("\"@OBJECT@\"", &repeated(&value, &name));
            assert_fails(
                decode::tasks(&one_raw(&text), &LabelBudget::new()),
                PageErrorKind::InvalidField,
                &format!("results[0].{object}"),
            );
        }
    }
    for (name, value) in [("results", "[]"), ("next_cursor", "null")] {
        let body = format!(r#"{{"{name}":{value},"results":[],"next_cursor":null}}"#);
        assert_fails(
            decode::projects(body.as_bytes()),
            PageErrorKind::InvalidPage,
            "",
        );
        assert_fails(
            decode::tasks(body.as_bytes(), &LabelBudget::new()),
            PageErrorKind::InvalidPage,
            "",
        );
    }
}

/// The object's JSON text with `name` written once more, first.
fn repeated(object: &Value, name: &str) -> String {
    let text = serde_json::to_string(object).unwrap();
    let value = serde_json::to_string(&object[name]).unwrap();
    format!("{{\"{name}\":{value},{}", &text[1..])
}

/// A last page with one item given as JSON text.
fn one_raw(item: &str) -> Vec<u8> {
    format!(r#"{{"results":[{item}],"next_cursor":null}}"#).into_bytes()
}

/// Attributes IE does not know are skipped at every level, whatever their value, and may
/// repeat.
#[test]
fn unknown_attributes_are_skipped() {
    let unknown = json!({"x": [1, {"y": null}], "z": "text"});
    let mut project = personal_project();
    let mut item = task();
    for name in ["extra", "Name", "id ", "labels2"] {
        project = with(project, name, unknown.clone());
        item = with(item, name, unknown.clone());
    }
    let due = json!({"date": "2026-12-15", "is_recurring": false, "string": "Dec 15", "datetime": "2026-12-15T00:00:00Z", "extra": [[]]});
    item = with(item, "due", due);
    item = with(item, "deadline", json!({"date": "2026-12-20", "extra": 1}));
    item = with(
        item,
        "duration",
        json!({"amount": 1, "unit": "day", "extra": {}}),
    );
    let body =
        serde_json::to_vec(&json!({"results": [project], "next_cursor": null, "extra": unknown}))
            .unwrap();
    assert_eq!(
        success(crate::providers::todoist::test_support::projects(&body))
            .items
            .len(),
        1
    );
    let body =
        serde_json::to_vec(&json!({"results": [item], "next_cursor": null, "extra": unknown}))
            .unwrap();
    assert_eq!(
        success(crate::providers::todoist::test_support::tasks(&body))
            .items
            .len(),
        1
    );
    let repeated_unknown = br#"{"x":1,"x":2,"results":[],"next_cursor":null,"x":3}"#;
    success(decode::projects(repeated_unknown));
    success(decode::tasks(repeated_unknown, &LabelBudget::new()));
}
