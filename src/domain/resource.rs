use std::str::FromStr;

use chrono::{DateTime, Utc};

use super::{ConnectionId, DomainError, time};

/// A kind of data IE retrieves and stores for a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resource {
    Projects,
    Tasks,
}

impl Resource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Projects => "projects",
            Self::Tasks => "tasks",
        }
    }
}

impl FromStr for Resource {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "projects" => Ok(Self::Projects),
            "tasks" => Ok(Self::Tasks),
            _ => Err(DomainError::Unknown("resource")),
        }
    }
}

/// The retrieval state of one resource of a connection.
///
/// A resource has been retrieved successfully at least once when `last_success_at` is set.
/// Whether a refresh is running is kept in memory and is not part of this state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceState {
    connection_id: ConnectionId,
    resource: Resource,
    last_attempt_at: Option<DateTime<Utc>>,
    last_success_at: Option<DateTime<Utc>>,
    last_error_code: Option<String>,
    last_error_message: Option<String>,
}

impl ResourceState {
    pub fn restore(
        connection_id: ConnectionId,
        resource: Resource,
        last_attempt_at: Option<DateTime<Utc>>,
        last_success_at: Option<DateTime<Utc>>,
        last_error_code: Option<String>,
        last_error_message: Option<String>,
    ) -> Result<Self, DomainError> {
        time::check_optional_utc("last_attempt_at", last_attempt_at)?;
        time::check_optional_utc("last_success_at", last_success_at)?;
        Ok(Self {
            connection_id,
            resource,
            last_attempt_at,
            last_success_at,
            last_error_code,
            last_error_message,
        })
    }

    pub fn connection_id(&self) -> ConnectionId {
        self.connection_id
    }

    pub fn resource(&self) -> Resource {
        self.resource
    }

    pub fn last_attempt_at(&self) -> Option<DateTime<Utc>> {
        self.last_attempt_at
    }

    pub fn last_success_at(&self) -> Option<DateTime<Utc>> {
        self.last_success_at
    }

    pub fn last_error_code(&self) -> Option<&str> {
        self.last_error_code.as_deref()
    }

    pub fn last_error_message(&self) -> Option<&str> {
        self.last_error_message.as_deref()
    }
}
