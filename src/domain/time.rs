//! Date and time values that PostgreSQL stores without loss.
//!
//! IE stores `DATE`, `TIMESTAMP(6)` and `TIMESTAMPTZ(6)`. A value is accepted only when the
//! column represents it exactly: no sub-microsecond part, no leap second, and not earlier than
//! the PostgreSQL minimum. SQLx truncates sub-microsecond parts silently when it encodes, so
//! these checks must run before a value reaches Storage.

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, SubsecRound, Timelike, Utc};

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

/// Accepts a UTC instant that passes [`check_utc`] and that RFC 3339 can show in UTC: its year
/// in UTC has four digits, 0000 to 9999. API key times are printed in this form. A time with an
/// offset can lie in range locally and outside it in UTC. Other values keep [`check_utc`].
pub fn check_rfc3339_utc(
    field: &'static str,
    value: DateTime<Utc>,
) -> Result<DateTime<Utc>, DomainError> {
    check_utc(field, value)?;
    if !(0..=9999).contains(&value.year()) {
        return Err(DomainError::Rfc3339Year(field));
    }
    Ok(value)
}

pub(crate) fn check_optional_rfc3339_utc(
    field: &'static str,
    value: Option<DateTime<Utc>>,
) -> Result<(), DomainError> {
    if let Some(value) = value {
        check_rfc3339_utc(field, value)?;
    }
    Ok(())
}

/// The most fractional second digits chrono reads. It ignores any further digits instead of
/// rejecting them, which would round the value silently.
const MAX_FRACTION_DIGITS: usize = 9;

/// Parses an RFC 3339 date and time from outside IE as a UTC instant that `TIMESTAMPTZ(6)`
/// stores exactly. A fraction of more than nine digits is rejected before chrono sees it, and
/// the result must pass [`check_utc`]: no sub-microsecond part and no leap second.
pub fn parse_rfc3339_utc(field: &'static str, text: &str) -> Result<DateTime<Utc>, DomainError> {
    // RFC 3339 has at most one '.', which starts the fraction of the seconds.
    if let Some((_, fraction)) = text.split_once('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits > MAX_FRACTION_DIGITS {
            return Err(DomainError::FractionDigits(field));
        }
    }
    let value = DateTime::parse_from_rfc3339(text)
        .map_err(|_| DomainError::Rfc3339(field))?
        .to_utc();
    check_utc(field, value)
}

/// Parses a calendar date from outside IE, written exactly as `YYYY-MM-DD`, that `DATE` stores.
///
/// The form is checked byte by byte before chrono sees the text, since chrono's `%Y` would
/// also read a sign or more than four digits. The result must pass [`check_date`].
pub fn parse_date(field: &'static str, text: &str) -> Result<NaiveDate, DomainError> {
    if !is_date(text.as_bytes()) {
        return Err(DomainError::Date(field));
    }
    let value =
        NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| DomainError::Date(field))?;
    check_date(field, value)
}

/// Parses a local date and time from outside IE that `TIMESTAMP(6)` stores exactly. The text
/// is `YYYY-MM-DDThh:mm:ss` with an upper-case `T`, then optionally `.` and one to nine
/// fraction digits, and nothing else: no offset and no `Z`.
///
/// The form is checked byte by byte before chrono sees the text, and a fraction of more than
/// nine digits is rejected there, since chrono would drop the extra digits. The result must
/// pass [`check_local`]: no sub-microsecond part and no leap second.
pub fn parse_local_datetime(field: &'static str, text: &str) -> Result<NaiveDateTime, DomainError> {
    let Some((head, fraction)) = text.as_bytes().split_at_checked(19) else {
        return Err(DomainError::LocalDateTime(field));
    };
    let (date, time) = head.split_at(10);
    if !is_date(date) || !is_time(time) {
        return Err(DomainError::LocalDateTime(field));
    }
    match fraction {
        [] => {}
        [b'.', digits @ ..] if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) => {
            if digits.len() > MAX_FRACTION_DIGITS {
                return Err(DomainError::FractionDigits(field));
            }
        }
        _ => return Err(DomainError::LocalDateTime(field)),
    }
    let value = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f")
        .map_err(|_| DomainError::LocalDateTime(field))?;
    check_local(field, value)
}

/// `YYYY-MM-DD`: four, two and two ASCII digits joined by `-`.
fn is_date(bytes: &[u8]) -> bool {
    match bytes {
        [y0, y1, y2, y3, b'-', m0, m1, b'-', d0, d1] => [y0, y1, y2, y3, m0, m1, d0, d1]
            .into_iter()
            .all(u8::is_ascii_digit),
        _ => false,
    }
}

/// `Thh:mm:ss`: the separator and three pairs of ASCII digits joined by `:`.
fn is_time(bytes: &[u8]) -> bool {
    match bytes {
        [b'T', h0, h1, b':', m0, m1, b':', s0, s1] => {
            [h0, h1, m0, m1, s0, s1].into_iter().all(u8::is_ascii_digit)
        }
        _ => false,
    }
}
