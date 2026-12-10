//! Business data types and their invariants.
//!
//! This layer does not depend on SQLx, Axum or reqwest. Types with invariants keep their
//! fields private and are built through validating constructors, including when Storage
//! restores them from PostgreSQL.

pub mod api_key;
pub mod connection;
pub mod error;
pub mod resource;
pub mod time;
pub mod todoist;

pub use api_key::{
    AccessDenied, ApiKeyId, ApiKeyMetadata, ApiKeyName, ApiKeyStatus, ConnectionPermissions,
    Permission,
};
pub use connection::{Connection, ConnectionId, Provider};
pub use error::DomainError;
pub use resource::{Resource, ResourceState};

#[cfg(test)]
mod tests;
