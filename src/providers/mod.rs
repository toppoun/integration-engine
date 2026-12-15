//! Providers: the service-specific URLs, paging, DTOs, conversion to Domain values and errors
//! ([Phase 4 spec](../../docs/phase-4.md), chapter 6). Each provider is a concrete type; there
//! is no common trait, and no provider calls Storage.

pub(crate) mod todoist;
