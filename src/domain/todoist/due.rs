use std::str::FromStr;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};

use super::check_non_empty;
use crate::domain::{DomainError, time};

/// The three forms of a Todoist due date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DueDate {
    /// A calendar date without a time.
    Date(NaiveDate),
    /// A local date and time without a time zone.
    Floating(NaiveDateTime),
    /// A UTC instant and the time zone name Todoist reported for it.
    Fixed { at: DateTime<Utc>, timezone: String },
}

/// A task due date. The absence of a due date is `Option<Due>::None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    date: DueDate,
    is_recurring: bool,
    string: String,
    lang: Option<String>,
}

impl Due {
    pub fn new(
        date: DueDate,
        is_recurring: bool,
        string: String,
        lang: Option<String>,
    ) -> Result<Self, DomainError> {
        match &date {
            DueDate::Date(date) => {
                time::check_date("due.date", *date)?;
            }
            DueDate::Floating(date) => {
                time::check_local("due.date", *date)?;
            }
            DueDate::Fixed { at, timezone } => {
                time::check_utc("due.date", *at)?;
                check_non_empty("due.timezone", timezone)?;
            }
        }
        Ok(Self {
            date,
            is_recurring,
            string,
            lang,
        })
    }

    pub fn date(&self) -> &DueDate {
        &self.date
    }

    pub fn is_recurring(&self) -> bool {
        self.is_recurring
    }

    pub fn string(&self) -> &str {
        &self.string
    }

    pub fn lang(&self) -> Option<&str> {
        self.lang.as_deref()
    }
}

/// A task deadline: a calendar date, independent of the due date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deadline {
    date: NaiveDate,
    lang: Option<String>,
}

impl Deadline {
    pub fn new(date: NaiveDate, lang: Option<String>) -> Result<Self, DomainError> {
        Ok(Self {
            date: time::check_date("deadline.date", date)?,
            lang,
        })
    }

    pub fn date(&self) -> NaiveDate {
        self.date
    }

    pub fn lang(&self) -> Option<&str> {
        self.lang.as_deref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurationUnit {
    Minute,
    Day,
}

impl DurationUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Minute => "minute",
            Self::Day => "day",
        }
    }
}

impl FromStr for DurationUnit {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "minute" => Ok(Self::Minute),
            "day" => Ok(Self::Day),
            _ => Err(DomainError::Unknown("duration unit")),
        }
    }
}

/// A task duration: a positive amount of minutes or days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duration {
    amount: i32,
    unit: DurationUnit,
}

impl Duration {
    pub fn new(amount: i32, unit: DurationUnit) -> Result<Self, DomainError> {
        if amount <= 0 {
            return Err(DomainError::DurationAmount);
        }
        Ok(Self { amount, unit })
    }

    pub fn amount(self) -> i32 {
        self.amount
    }

    pub fn unit(self) -> DurationUnit {
        self.unit
    }
}
