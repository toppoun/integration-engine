//! The Todoist provider ([Phase 4 spec](../../../docs/phase-4.md), chapter 6).
//!
//! A page body becomes Domain values in two steps:
//!
//! 1. [`decode`] reads the body into the private DTOs of [`dto`]: structure, JSON types and
//!    presence, with the item and label limits applied while reading. A failure is classified
//!    with a position made only of known attribute names and indexes.
//! 2. [`convert`] checks presence and `null` against the Phase 2 tables and builds the Domain
//!    values through their constructors, which check the meaning of the values.
//!
//! Phase 4B implements these two steps. The client that fetches the pages, the paging and the
//! provider's error type are Phase 4C.

mod convert;
mod decode;
mod dto;
#[cfg(test)]
mod test_support;
