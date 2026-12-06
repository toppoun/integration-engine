//! Date and time values that PostgreSQL stores without loss.
//!
//! IE stores `DATE`, `TIMESTAMP(6)` and `TIMESTAMPTZ(6)`. A value is accepted only when the
//! column represents it exactly: no sub-microsecond part, no leap second, and not earlier than
//! the PostgreSQL minimum. SQLx truncates sub-microsecond parts silently when it encodes, so
//! these checks must run before a value reaches Storage.

use chrono::{DateTime, NaiveDate, NaiveDateTime, SubsecRound, Timelike, Utc};

use super::DomainError;

/// Julian day 0, 4714-11-24 BC in the proleptic Gregorian calendar (year -4713 in chrono).
///
/// PostgreSQL 18 accepts `DATE`, `TIMESTAMP` and `TIMESTAMPTZ` values from this date. Its upper
/// limits (years 5874897 and 294276) lie beyond chrono's maximum year 262142, so only the lower
/// bound needs a check.
const MIN_DATE: NaiveDate = NaiveDate::from_ymd_opt(-4713, 11, 24).expect("valid constant date");

const NANOS_PER_MICRO: u32 = 1_000;
const NANOS_PER_SECOND: u32 = 1_000_000_000;

/// The current UTC time, truncated to whole microseconds when generated.
pub fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(6)
}

/// Accepts a calendar date that PostgreSQL `DATE` can store.
pub fn check_date(field: &'static str, value: NaiveDate) -> Result<NaiveDate, DomainError> {
    if value < MIN_DATE {
        return Err(DomainError::OutOfRange(field));
    }
    Ok(value)
}

/// Accepts a local date and time that `TIMESTAMP(6)` stores exactly.
pub fn check_local(
    field: &'static str,
    value: NaiveDateTime,
) -> Result<NaiveDateTime, DomainError> {
    // chrono represents a leap second as a nanosecond value of one second or more.
    let nanos = value.nanosecond();
    if nanos >= NANOS_PER_SECOND {
        return Err(DomainError::LeapSecond(field));
    }
    if !nanos.is_multiple_of(NANOS_PER_MICRO) {
        return Err(DomainError::SubMicrosecond(field));
    }
    check_date(field, value.date())?;
    Ok(value)
}

/// Accepts a UTC instant that `TIMESTAMPTZ(6)` stores exactly.
pub fn check_utc(field: &'static str, value: DateTime<Utc>) -> Result<DateTime<Utc>, DomainError> {
    check_local(field, value.naive_utc())?;
    Ok(value)
}

pub(crate) fn check_optional_utc(
    field: &'static str,
    value: Option<DateTime<Utc>>,
) -> Result<(), DomainError> {
    if let Some(value) = value {
        check_utc(field, value)?;
    }
    Ok(())
}
