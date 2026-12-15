//! Decoding a page body into the DTOs, the classification of a failed decode with a safe error
//! position, and the label budget of one fetch
//! ([Phase 4 spec](../../../docs/phase-4.md), section 6.4).
//!
//! serde_path_to_error reports where a decode failed as segments; serde_json classifies the
//! error. The classification uses only these two and the label budget. The serde_json error,
//! its message and the path's keys are dropped once read: no [`PageError`] keeps them, so
//! neither `Display`, `Debug` nor the source chain can show input.

use std::{cell::Cell, fmt, marker::PhantomData};

use serde::de::DeserializeSeed;
use serde_json::error::Category;
use serde_path_to_error::{Path, Segment, Track};
use thiserror::Error;

use super::dto::{ATTRIBUTES, Object, PageDto, ProjectDto, TaskDto, TasksPageSeed};
use crate::domain::DomainError;

/// Decodes a Projects page body.
pub(super) fn projects(body: &[u8]) -> Result<PageDto<Object<ProjectDto>>, PageError> {
    let page = PhantomData::<Object<PageDto<Object<ProjectDto>>>>;
    decode(body, page, None).map(|Object(page)| page)
}

/// Decodes a Tasks page body. The labels it accepts are taken from `labels`, which the caller
/// keeps for the whole fetch and lends to the decode of every page [N-3].
pub(super) fn tasks(body: &[u8], labels: &LabelBudget) -> Result<PageDto<TaskDto>, PageError> {
    decode(body, TasksPageSeed { budget: labels }, Some(labels))
}

fn decode<'de, S: DeserializeSeed<'de>>(
    body: &'de [u8],
    seed: S,
    labels: Option<&LabelBudget>,
) -> Result<S::Value, PageError> {
    let mut json = serde_json::Deserializer::from_slice(body);
    let mut track = Track::new();
    let decoded = seed.deserialize(serde_path_to_error::Deserializer::new(
        &mut json, &mut track,
    ));
    let value = match decoded {
        Ok(value) => value,
        Err(error) => return Err(classify(error.classify(), &track.path(), labels)),
    };
    // Only white space may follow the page.
    json.end()
        .map_err(|_| PageError::new(PageErrorKind::InvalidJson, None))?;
    Ok(value)
}

/// Classifies a failed decode (spec 6.4). A label limit the decode stopped at comes first,
/// then the serde_json category, then, for a data error, where it happened. No error message
/// is read.
fn classify(category: Category, path: &Path, labels: Option<&LabelBudget>) -> PageError {
    let position = SafePath::from_path(path);
    let kind = match labels.and_then(LabelBudget::take_exceeded) {
        Some(LabelLimit::Total) => PageErrorKind::TooManyLabels,
        Some(LabelLimit::PerTask) => PageErrorKind::InvalidField,
        None => kind_of(category, &position),
    };
    PageError::new(
        kind,
        Some(position).filter(|position| !position.0.is_empty()),
    )
}

/// The table of spec 6.4, row by row.
fn kind_of(category: Category, position: &SafePath) -> PageErrorKind {
    match category {
        Category::Syntax | Category::Eof | Category::Io => PageErrorKind::InvalidJson,
        Category::Data => match position.0.as_slice() {
            // The page is not an object, or `results` is not an array or has too many items.
            [] | [Step::Key("results")] => PageErrorKind::InvalidPage,
            [Step::Key("next_cursor")] => PageErrorKind::InvalidCursor,
            // An item is not an object or repeats an attribute, or an attribute below it is
            // invalid.
            [Step::Key("results"), Step::Index(_), ..] => PageErrorKind::InvalidField,
            _ => PageErrorKind::InvalidPage,
        },
    }
}

/// The labels one fetch of Tasks may still accept [N-3].
///
/// The caller owns one budget for the whole fetch and lends it to the decode of each page;
/// the seeds lend it on to every task's labels as a shared reference. `Cell` lets them count
/// through that reference, without `Mutex`, `Arc` or a global: a decode runs on one thread.
/// Only labels that were read are counted. Nothing is given back when a decode fails, since
/// the whole fetch fails with it.
///
/// Invariant: `remaining` is at most [`TOTAL`](Self::TOTAL) and never goes up. It starts at
/// `TOTAL` ([`new`](Self::new)), and the only change after that is [`accept`](Self::accept),
/// which takes exactly one and leaves it untouched at zero. No caller can set it [R1-N03].
pub(super) struct LabelBudget {
    remaining: Cell<u32>,
    /// The limit the failing decode stopped at, set by the labels visitor for [`classify`].
    exceeded: Cell<Option<LabelLimit>>,
}

/// The label limit a decode stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LabelLimit {
    /// 1,024 labels in one task [N-1].
    PerTask,
    /// 1,000,000 labels in one fetch [N-3].
    Total,
}

impl LabelBudget {
    /// The most labels one fetch accepts [N-3].
    pub(super) const TOTAL: u32 = 1_000_000;

    pub(super) fn new() -> Self {
        Self {
            remaining: Cell::new(Self::TOTAL),
            exceeded: Cell::new(None),
        }
    }

    /// A budget with `remaining` labels left, for tests only: production code always starts
    /// from [`new`](Self::new). `None` when `remaining` is over [`TOTAL`](Self::TOTAL), which
    /// would break the invariant.
    #[cfg(test)]
    pub(super) fn with_remaining(remaining: u32) -> Option<Self> {
        (remaining <= Self::TOTAL).then(|| Self {
            remaining: Cell::new(remaining),
            exceeded: Cell::new(None),
        })
    }

    /// The labels accepted so far. `remaining` is at most `TOTAL`, so the difference cannot
    /// underflow, and no running sum is kept that could overflow.
    pub(super) fn accepted(&self) -> u32 {
        Self::TOTAL - self.remaining.get()
    }

    /// Whether no label is left, checked before a label is read so that one past the limit is
    /// never built.
    pub(super) fn is_exhausted(&self) -> bool {
        self.remaining.get() == 0
    }

    /// Counts one label that was read: `remaining` goes down by exactly one. With none left it
    /// fails with the fetch's limit and changes nothing, so it can neither wrap around nor
    /// panic.
    pub(super) fn accept(&self) -> Result<(), LabelLimit> {
        let after = self
            .remaining
            .get()
            .checked_sub(1)
            .ok_or(LabelLimit::Total)?;
        self.remaining.set(after);
        Ok(())
    }

    pub(super) fn exceed(&self, limit: LabelLimit) {
        self.exceeded.set(Some(limit));
    }

    /// Takes the recorded limit, so a later decode with this budget starts without one.
    fn take_exceeded(&self) -> Option<LabelLimit> {
        self.exceeded.take()
    }
}

/// Where a decode or conversion failed, made only of attribute names from [`ATTRIBUTES`],
/// kept as those `&'static str`, and array indexes. Any other key, an enum variant and an
/// unknown step become `?`, so no fragment of the input is kept (R-4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SafePath(Vec<Step>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Index(usize),
    Key(&'static str),
    Unknown,
}

impl SafePath {
    pub(super) fn new(steps: Vec<Step>) -> Self {
        Self(steps)
    }

    /// Takes each segment on its own: an index is kept, a key only when it equals a known
    /// attribute name. The path's text is never formatted.
    fn from_path(path: &Path) -> Self {
        let steps = path.iter().map(|segment| match segment {
            Segment::Seq { index } => Step::Index(*index),
            Segment::Map { key } => ATTRIBUTES
                .iter()
                .find(|&&name| name == key.as_str())
                .map_or(Step::Unknown, |&name| Step::Key(name)),
            Segment::Enum { .. } | Segment::Unknown => Step::Unknown,
        });
        Self(steps.collect())
    }
}

/// `results[17].due.date`, `results[3].?`.
impl fmt::Display for SafePath {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        for (position, step) in self.0.iter().enumerate() {
            let name = match step {
                Step::Index(index) => {
                    write!(formatter, "[{index}]")?;
                    continue;
                }
                Step::Key(name) => name,
                Step::Unknown => "?",
            };
            if position > 0 {
                formatter.write_str(".")?;
            }
            formatter.write_str(name)?;
        }
        Ok(())
    }
}

/// Why a page body did not become Domain values (spec 7.4). Phase 4C maps it into the
/// provider's error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageErrorKind {
    /// Not JSON: a syntax error, not UTF-8, cut short, or followed by more. serde_json's limit
    /// of 128 levels cannot be reached: the values IE reads nest at most four levels, and
    /// unknown attributes are skipped without counting depth [B4-4].
    InvalidJson,
    /// The page is not an object, or `results` is missing, `null`, not an array or longer
    /// than 200 items.
    InvalidPage,
    /// `next_cursor` is missing or neither a string nor `null`.
    InvalidCursor,
    /// An item is not an object, or an attribute is missing, `null` where not allowed, of the
    /// wrong type, repeated, in a form or combination IE does not accept, or a task has more
    /// than 1,024 labels.
    InvalidField,
    /// A Domain check failed.
    InvalidValue,
    /// The fetch has more than 1,000,000 labels [N-3].
    TooManyLabels,
}

impl PageErrorKind {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::InvalidJson => "todoist.invalid_json",
            Self::InvalidPage => "todoist.invalid_page",
            Self::InvalidCursor => "todoist.invalid_cursor",
            Self::InvalidField => "todoist.invalid_field",
            Self::InvalidValue => "todoist.invalid_value",
            Self::TooManyLabels => "todoist.too_many_labels",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::InvalidJson => "the Todoist response is not valid JSON",
            Self::InvalidPage => "the Todoist response is not a valid page",
            Self::InvalidCursor => "the Todoist page has an invalid next_cursor",
            Self::InvalidField => "a Todoist item has a missing or invalid attribute",
            Self::InvalidValue => "a Todoist item has a value IE does not accept",
            Self::TooManyLabels => "the Todoist tasks have more labels than IE accepts",
        }
    }
}

/// A page body that did not become Domain values. It keeps the kind, the [`SafePath`] where
/// that is known and, when a Domain check failed, the [`DomainError`] as its source, which
/// names a field and no value. The message is fixed per kind.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{}", .kind.message())]
pub(super) struct PageError {
    kind: PageErrorKind,
    position: Option<SafePath>,
    #[source]
    domain: Option<DomainError>,
}

impl PageError {
    pub(super) fn new(kind: PageErrorKind, position: Option<SafePath>) -> Self {
        Self {
            kind,
            position,
            domain: None,
        }
    }

    /// A Domain constructor or parser rejected the value at `position`.
    pub(super) fn rejected(position: SafePath, error: DomainError) -> Self {
        Self {
            kind: PageErrorKind::InvalidValue,
            position: Some(position),
            domain: Some(error),
        }
    }

    pub(super) fn kind(&self) -> PageErrorKind {
        self.kind
    }

    pub(super) fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub(super) fn position(&self) -> Option<&SafePath> {
        self.position.as_ref()
    }
}

#[cfg(test)]
mod tests;
