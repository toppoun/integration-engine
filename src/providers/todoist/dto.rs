//! The private DTOs of the Todoist pages and how they are read
//! ([Phase 4 spec](../../../docs/phase-4.md), section 6.4).
//!
//! The DTOs check structure, JSON types and presence only. Every attribute is a [`Field`], so
//! conversion tells a missing attribute from `null` and names it without reading a serde
//! message. Integers are read as the stored type (`i32`, `i16` for the priority) and serde
//! rejects a value out of its range; no type is converted into another. Unknown attributes are
//! skipped with [`IgnoredAny`]. A repeated known attribute is a `duplicate_field` error.
//!
//! serde_json reads a derived struct from an array as well as from an object, and the derive
//! fills fields an array lacks with their defaults. Every object here is therefore read with
//! `deserialize_map`, so anything but an object is a type error: through [`Object`] for derived
//! DTOs, and directly by the seeds of the Tasks page and its tasks.
//!
//! Arrays are limited while they are read, so an oversized array builds no value past its
//! limit: `results` through [`BoundedVec`] (200 items per page), and the labels of a task
//! through [`LabelsSeed`] (1,024 per task and the fetch's [`LabelBudget`]). serde's derive
//! cannot pass state to a field, so the Tasks page, its tasks and their labels are read by
//! hand-written seeds that lend the budget down: page → `results` → task → `labels`.
//!
//! No DTO implements `Debug`: they hold user data.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{
        self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor,
        value::MapAccessDeserializer,
    },
};

use super::decode::{LabelBudget, LabelLimit};

/// The most items one page may hold.
pub(super) const MAX_PAGE_ITEMS: usize = 200;

/// The most labels one task may hold [N-1].
pub(super) const MAX_TASK_LABELS: usize = 1_024;

/// Every attribute name the DTOs read. An error position keeps a map key only when it is one
/// of these, and keeps this `&'static str`, never the input's text.
pub(super) const ATTRIBUTES: &[&str] = &[
    // Page
    "results",
    "next_cursor",
    // Project
    "id",
    "name",
    "description",
    "color",
    "parent_id",
    "workspace_id",
    "folder_id",
    "child_order",
    "default_order",
    "order_key",
    "default_order_key",
    "is_collapsed",
    "is_favorite",
    "is_shared",
    "inbox_project",
    "is_frozen",
    "view_style",
    "created_at",
    "updated_at",
    // Task, besides the names above
    "content",
    "priority",
    "labels",
    "project_id",
    "section_id",
    "day_order",
    "user_id",
    "added_by_uid",
    "assigned_by_uid",
    "responsible_uid",
    "added_at",
    "due",
    "deadline",
    "duration",
    // Due, deadline and duration
    "date",
    "timezone",
    "is_recurring",
    "string",
    "lang",
    "amount",
    "unit",
];

/// One attribute as the JSON had it: absent, `null`, or a value of the expected type. Whether
/// it may be absent or `null` is for conversion to decide, per the Phase 2 tables [Q-12].
pub(super) enum Field<T> {
    Missing,
    Null,
    Value(T),
}

impl<T> Field<T> {
    pub(super) fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }
}

/// An attribute the object does not have stays `Missing` (`#[serde(default)]`).
impl<T> Default for Field<T> {
    fn default() -> Self {
        Self::Missing
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        FieldSeed(PhantomData).deserialize(deserializer)
    }
}

/// Reads `null` as [`Field::Null`] and any other value with the inner seed, which rejects a
/// value of the wrong type. A present attribute never becomes `Missing`.
struct FieldSeed<S>(S);

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for FieldSeed<S> {
    type Value = Field<S::Value>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_option(self)
    }
}

impl<'de, S: DeserializeSeed<'de>> Visitor<'de> for FieldSeed<S> {
    type Value = Field<S::Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a value or null")
    }

    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(Field::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        self.0.deserialize(deserializer).map(Field::Value)
    }
}

/// A derived DTO read only from a JSON object: an array, number, string or other value is a
/// type error, where serde_json's `deserialize_struct` would accept an array.
pub(super) struct Object<T>(pub(super) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

struct ObjectVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
    type Value = Object<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        // The derived DTO asks for a struct, and `MapAccessDeserializer` answers any request
        // with this map.
        T::deserialize(MapAccessDeserializer::new(map)).map(Object)
    }
}

/// A JSON array of at most `N` elements, limited while it is read.
///
/// [`BoundedSeed`] reads up to `N` elements, then only checks with [`IgnoredAny`] whether
/// another follows and fails if so: element `N + 1` is never built. The vector reserves nothing
/// from `size_hint` and grows to at most `N` slots ([`push_within`]).
pub(super) struct BoundedVec<T, const N: usize>(Vec<T>);

impl<T, const N: usize> BoundedVec<T, N> {
    pub(super) fn into_vec(self) -> Vec<T> {
        self.0
    }

    #[cfg(test)]
    pub(super) fn as_vec(&self) -> &Vec<T> {
        &self.0
    }
}

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for BoundedVec<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        BoundedSeed(PhantomData).deserialize(deserializer)
    }
}

/// Reads a [`BoundedVec`], each element with a copy of the seed: `PhantomData` for a derived
/// DTO, [`TaskSeed`] to lend each task the label budget.
struct BoundedSeed<S, const N: usize>(S);

impl<'de, S: DeserializeSeed<'de> + Copy, const N: usize> DeserializeSeed<'de>
    for BoundedSeed<S, N>
{
    type Value = BoundedVec<S::Value, N>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, S: DeserializeSeed<'de> + Copy, const N: usize> Visitor<'de> for BoundedSeed<S, N> {
    type Value = BoundedVec<S::Value, N>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "an array of at most {N} elements")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::new();
        while items.len() < N {
            match seq.next_element_seed(self.0)? {
                Some(item) => push_within(&mut items, item, N),
                None => return Ok(BoundedVec(items)),
            }
        }
        // `N` elements are read. Whether one more follows is checked without building it.
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(de::Error::invalid_length(N + 1, &self));
        }
        Ok(BoundedVec(items))
    }
}

/// Pushes `item` onto a vector holding fewer than `limit` items. A full vector doubles its
/// capacity, from 4, but never past `limit`, so a vector filled to the limit has asked for
/// `limit` slots and no more: `Vec::push` alone would grow 200 slots to 256.
fn push_within<T>(items: &mut Vec<T>, item: T, limit: usize) {
    debug_assert!(items.len() < limit, "the caller checks the limit first");
    if items.len() == items.capacity() {
        let wanted = items.capacity().saturating_mul(2).max(4).min(limit);
        items.reserve_exact(wanted - items.len());
    }
    items.push(item);
    #[cfg(test)]
    PEAK_CAPACITY.with(|peak| peak.set(peak.get().max(items.capacity())));
}

#[cfg(test)]
thread_local! {
    /// The largest capacity [`push_within`] has left on this thread. A failed decode drops
    /// its vectors, so the tests of the limits read this instead.
    pub(super) static PEAK_CAPACITY: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A page of either list. Projects derive this; [`TasksPageSeed`] builds the Tasks page.
#[derive(Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub(super) struct PageDto<T> {
    #[serde(default)]
    pub(super) results: Field<BoundedVec<T, MAX_PAGE_ITEMS>>,
    #[serde(default)]
    pub(super) next_cursor: Field<String>,
}

/// A personal or workspace project: the attributes of both forms, told apart by conversion.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct ProjectDto {
    pub(super) id: Field<String>,
    pub(super) name: Field<String>,
    pub(super) description: Field<String>,
    pub(super) color: Field<String>,
    pub(super) parent_id: Field<String>,
    pub(super) workspace_id: Field<String>,
    pub(super) folder_id: Field<String>,
    pub(super) child_order: Field<i32>,
    pub(super) default_order: Field<i32>,
    pub(super) order_key: Field<String>,
    pub(super) default_order_key: Field<String>,
    pub(super) is_collapsed: Field<bool>,
    pub(super) is_favorite: Field<bool>,
    pub(super) is_shared: Field<bool>,
    pub(super) inbox_project: Field<bool>,
    pub(super) is_frozen: Field<bool>,
    pub(super) view_style: Field<String>,
    pub(super) created_at: Field<String>,
    pub(super) updated_at: Field<String>,
}

/// An active task. [`TaskSeed`] reads it, to lend the label budget to `labels`.
#[derive(Default)]
pub(super) struct TaskDto {
    pub(super) id: Field<String>,
    pub(super) content: Field<String>,
    pub(super) description: Field<String>,
    pub(super) priority: Field<i16>,
    pub(super) labels: Field<Vec<String>>,
    pub(super) project_id: Field<String>,
    pub(super) section_id: Field<String>,
    pub(super) parent_id: Field<String>,
    pub(super) child_order: Field<i32>,
    pub(super) day_order: Field<i32>,
    pub(super) order_key: Field<String>,
    pub(super) is_collapsed: Field<bool>,
    pub(super) user_id: Field<String>,
    pub(super) added_by_uid: Field<String>,
    pub(super) assigned_by_uid: Field<String>,
    pub(super) responsible_uid: Field<String>,
    pub(super) added_at: Field<String>,
    pub(super) updated_at: Field<String>,
    pub(super) due: Field<Object<DueDto>>,
    pub(super) deadline: Field<Object<DeadlineDto>>,
    pub(super) duration: Field<Object<DurationDto>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct DueDto {
    pub(super) date: Field<String>,
    pub(super) timezone: Field<String>,
    pub(super) is_recurring: Field<bool>,
    pub(super) string: Field<String>,
    pub(super) lang: Field<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct DeadlineDto {
    pub(super) date: Field<String>,
    pub(super) lang: Field<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct DurationDto {
    pub(super) amount: Field<i32>,
    pub(super) unit: Field<String>,
}

/// Reads a Tasks page object, lending the fetch's label budget to every task.
#[derive(Clone, Copy)]
pub(super) struct TasksPageSeed<'b> {
    pub(super) budget: &'b LabelBudget,
}

impl<'de> DeserializeSeed<'de> for TasksPageSeed<'_> {
    type Value = PageDto<TaskDto>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for TasksPageSeed<'_> {
    type Value = PageDto<TaskDto>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a Todoist page object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut page = PageDto {
            results: Field::Missing,
            next_cursor: Field::Missing,
        };
        while let Some(key) = map.next_key_seed(KeySeed(PageKey::from_name))? {
            match key {
                Some(PageKey::Results) => {
                    let tasks = BoundedSeed(TaskSeed {
                        budget: self.budget,
                    });
                    read_seed(&mut map, &mut page.results, "results", tasks)?;
                }
                Some(PageKey::NextCursor) => {
                    read(&mut map, &mut page.next_cursor, "next_cursor")?;
                }
                None => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(page)
    }
}

#[derive(Clone, Copy)]
enum PageKey {
    Results,
    NextCursor,
}

impl PageKey {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "results" => Some(Self::Results),
            "next_cursor" => Some(Self::NextCursor),
            _ => None,
        }
    }
}

/// Reads one task object, lending the label budget to its `labels`.
#[derive(Clone, Copy)]
struct TaskSeed<'b> {
    budget: &'b LabelBudget,
}

impl<'de> DeserializeSeed<'de> for TaskSeed<'_> {
    type Value = TaskDto;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for TaskSeed<'_> {
    type Value = TaskDto;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a Todoist task object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut task = TaskDto::default();
        while let Some(key) = map.next_key_seed(KeySeed(TaskKey::from_name))? {
            let map = &mut map;
            match key {
                Some(TaskKey::Id) => read(map, &mut task.id, "id")?,
                Some(TaskKey::Content) => read(map, &mut task.content, "content")?,
                Some(TaskKey::Description) => read(map, &mut task.description, "description")?,
                Some(TaskKey::Priority) => read(map, &mut task.priority, "priority")?,
                Some(TaskKey::Labels) => {
                    let labels = LabelsSeed {
                        budget: self.budget,
                    };
                    read_seed(map, &mut task.labels, "labels", labels)?;
                }
                Some(TaskKey::ProjectId) => read(map, &mut task.project_id, "project_id")?,
                Some(TaskKey::SectionId) => read(map, &mut task.section_id, "section_id")?,
                Some(TaskKey::ParentId) => read(map, &mut task.parent_id, "parent_id")?,
                Some(TaskKey::ChildOrder) => read(map, &mut task.child_order, "child_order")?,
                Some(TaskKey::DayOrder) => read(map, &mut task.day_order, "day_order")?,
                Some(TaskKey::OrderKey) => read(map, &mut task.order_key, "order_key")?,
                Some(TaskKey::IsCollapsed) => read(map, &mut task.is_collapsed, "is_collapsed")?,
                Some(TaskKey::UserId) => read(map, &mut task.user_id, "user_id")?,
                Some(TaskKey::AddedByUid) => read(map, &mut task.added_by_uid, "added_by_uid")?,
                Some(TaskKey::AssignedByUid) => {
                    read(map, &mut task.assigned_by_uid, "assigned_by_uid")?;
                }
                Some(TaskKey::ResponsibleUid) => {
                    read(map, &mut task.responsible_uid, "responsible_uid")?;
                }
                Some(TaskKey::AddedAt) => read(map, &mut task.added_at, "added_at")?,
                Some(TaskKey::UpdatedAt) => read(map, &mut task.updated_at, "updated_at")?,
                Some(TaskKey::Due) => read(map, &mut task.due, "due")?,
                Some(TaskKey::Deadline) => read(map, &mut task.deadline, "deadline")?,
                Some(TaskKey::Duration) => read(map, &mut task.duration, "duration")?,
                None => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(task)
    }
}

/// The attributes of a task. A `match` over this is exhaustive, so an attribute cannot be
/// named here and then skipped as unknown.
#[derive(Clone, Copy)]
enum TaskKey {
    Id,
    Content,
    Description,
    Priority,
    Labels,
    ProjectId,
    SectionId,
    ParentId,
    ChildOrder,
    DayOrder,
    OrderKey,
    IsCollapsed,
    UserId,
    AddedByUid,
    AssignedByUid,
    ResponsibleUid,
    AddedAt,
    UpdatedAt,
    Due,
    Deadline,
    Duration,
}

impl TaskKey {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "id" => Self::Id,
            "content" => Self::Content,
            "description" => Self::Description,
            "priority" => Self::Priority,
            "labels" => Self::Labels,
            "project_id" => Self::ProjectId,
            "section_id" => Self::SectionId,
            "parent_id" => Self::ParentId,
            "child_order" => Self::ChildOrder,
            "day_order" => Self::DayOrder,
            "order_key" => Self::OrderKey,
            "is_collapsed" => Self::IsCollapsed,
            "user_id" => Self::UserId,
            "added_by_uid" => Self::AddedByUid,
            "assigned_by_uid" => Self::AssignedByUid,
            "responsible_uid" => Self::ResponsibleUid,
            "added_at" => Self::AddedAt,
            "updated_at" => Self::UpdatedAt,
            "due" => Self::Due,
            "deadline" => Self::Deadline,
            "duration" => Self::Duration,
            _ => return None,
        })
    }
}

/// Reads a map key as a known attribute, or `None` for any other key. The key's text is
/// compared and dropped.
struct KeySeed<K>(fn(&str) -> Option<K>);

impl<'de, K> DeserializeSeed<'de> for KeySeed<K> {
    type Value = Option<K>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl<'de, K> Visitor<'de> for KeySeed<K> {
    type Value = Option<K>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an attribute name")
    }

    fn visit_str<E: de::Error>(self, name: &str) -> Result<Self::Value, E> {
        Ok((self.0)(name))
    }
}

/// Reads the value of an attribute into its slot, as derived DTOs do: a second occurrence of
/// the attribute is a `duplicate_field` error, raised before its value is read.
fn read<'de, A, T>(map: &mut A, slot: &mut Field<T>, name: &'static str) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
    T: Deserialize<'de>,
{
    read_seed(map, slot, name, PhantomData)
}

fn read_seed<'de, A, S>(
    map: &mut A,
    slot: &mut Field<S::Value>,
    name: &'static str,
    seed: S,
) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
    S: DeserializeSeed<'de>,
{
    if !slot.is_missing() {
        return Err(de::Error::duplicate_field(name));
    }
    *slot = map.next_value_seed(FieldSeed(seed))?;
    Ok(())
}

/// Reads the labels of one task within 1,024 for the task [N-1] and the fetch's remaining
/// [`LabelBudget`] [N-3].
///
/// Both limits are checked before each element, the task's first. Under both, the element is
/// read as a `String` and, only once read, counted with [`LabelBudget::accept`]. At either
/// limit, the next element is only checked for with [`IgnoredAny`]: if there is one, the limit
/// is recorded in the budget and the decode fails, so no `String` is built past a limit. When
/// both limits meet at one element, the task's own limit is the one recorded.
#[derive(Clone, Copy)]
struct LabelsSeed<'b> {
    budget: &'b LabelBudget,
}

impl LabelsSeed<'_> {
    /// Records the limit the decode stopped at, for the classification, and fails the decode
    /// at the label that would be the `read + 1`th.
    fn stop<E: de::Error>(&self, limit: LabelLimit, read: usize) -> E {
        self.budget.exceed(limit);
        E::invalid_length(read + 1, self)
    }
}

impl<'de> DeserializeSeed<'de> for LabelsSeed<'_> {
    type Value = Vec<String>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for LabelsSeed<'_> {
    type Value = Vec<String>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an array of label names")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut labels = Vec::new();
        loop {
            // The task's limit [N-1] first, then the fetch's [N-3].
            let limit = if labels.len() == MAX_TASK_LABELS {
                Some(LabelLimit::PerTask)
            } else if self.budget.is_exhausted() {
                Some(LabelLimit::Total)
            } else {
                None
            };
            if let Some(limit) = limit {
                // Only whether another label follows is read: it is never built.
                if seq.next_element::<IgnoredAny>()?.is_none() {
                    return Ok(labels);
                }
                return Err(self.stop(limit, labels.len()));
            }
            let Some(label) = seq.next_element::<String>()? else {
                return Ok(labels);
            };
            // Only a label that was read is counted. The check above left one and nothing
            // spends the budget during the read, so this does not fail; were it to, the decode
            // would stop at the fetch's limit like any other.
            if let Err(limit) = self.budget.accept() {
                return Err(self.stop(limit, labels.len()));
            }
            push_within(&mut labels, label, MAX_TASK_LABELS);
        }
    }
}

#[cfg(test)]
mod tests;
