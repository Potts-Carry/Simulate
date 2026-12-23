//! Pure integer UTC/local calendar math for Item 13 departure times and `DOF/YYMMDD` (B-06).

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};

const SECONDS_PER_DAY: i64 = 86_400;
/// 22.5 hours in seconds (`22 * 3600 + 1800 = 81_000`) per Item 18 `DOF/` rule.
pub const DOF_LEAD_THRESHOLD_SECS: i64 = 81_000;

/// Broken-down calendar date and clock time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CivilDateTime {
    /// Full year (e.g. `2026`).
    pub year: i32,
    /// Month (`1..=12`).
    pub month: u8,
    /// Day of month (`1..=31`).
    pub day: u8,
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
    /// Second (`0..=59`).
    pub second: u8,
}

impl CivilDateTime {
    /// Formats `MM/DD/YYYY`.
    #[must_use]
    pub fn format_mm_dd_yyyy(self) -> String {
        format!("{:02}/{:02}/{:04}", self.month, self.day, self.year)
    }

    /// Formats `HHMM`.
    #[must_use]
    pub fn format_hhmm(self) -> String {
        format!("{:02}{:02}", self.hour, self.minute)
    }

    /// Formats `YYMMDD` for Field 18 `DOF/`.
    #[must_use]
    pub fn format_yymmdd(self) -> String {
        let yy = self.year.rem_euclid(100);
        format!("{yy:02}{:02}{:02}", self.month, self.day)
    }

    /// Formats RFC 3339 / ISO-8601 UTC string (`YYYY-MM-DDTHH:MM:SSZ`).
    #[must_use]
    pub fn format_iso_utc(self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// Converts UTC UNIX epoch seconds to a [`CivilDateTime`] shifted by `offset_minutes`.
#[must_use]
pub fn unix_to_civil(unix_secs: i64, offset_minutes: i32) -> CivilDateTime {
    let shifted = unix_secs.saturating_add(i64::from(offset_minutes) * 60);
    let days = shifted.div_euclid(SECONDS_PER_DAY);
    let rem = shifted.rem_euclid(SECONDS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    let hour = (rem / 3600) as u8;
    let minute = ((rem % 3600) / 60) as u8;
    let second = (rem % 60) as u8;
    CivilDateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

/// Converts a [`CivilDateTime`] in `offset_minutes` back to UTC UNIX epoch seconds.
#[must_use]
pub fn civil_to_unix(dt: CivilDateTime, offset_minutes: i32) -> Option<i64> {
    if !(1..=12).contains(&dt.month)
        || !(1..=31).contains(&dt.day)
        || dt.hour > 23
        || dt.minute > 59
        || dt.second > 59
    {
        return None;
    }
    let max_day = days_in_month(dt.year, dt.month);
    if dt.day > max_day {
        return None;
    }
    let days = days_from_civil(dt.year, dt.month, dt.day);
    let local_secs = days
        .saturating_mul(SECONDS_PER_DAY)
        .saturating_add(i64::from(dt.hour) * 3600)
        .saturating_add(i64::from(dt.minute) * 60)
        .saturating_add(i64::from(dt.second));
    Some(local_secs.saturating_sub(i64::from(offset_minutes) * 60))
}

/// Parses `MM/DD/YYYY` + `HHMM` in `offset_minutes` into UTC UNIX epoch seconds (audit B-06).
///
/// # Errors
///
/// Returns an actionable [`ValidationIssue`] if date or time is invalid.
pub fn parse_local_mmddyyyy_hhmm(
    date_str: &str,
    hhmm_str: &str,
    offset_minutes: i32,
) -> Result<i64, ValidationIssue> {
    let parts: Vec<&str> = date_str.trim().split('/').collect();
    if parts.len() != 3 {
        return Err(ValidationIssue::error(
            ValidationField::DepartureTime,
            "invalid_departure_date",
            "Write the departure date as month, day and year, such as 12/23/2026.",
        ));
    }
    let month = parts
        .first()
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    let day = parts.get(1).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
    let year = parts
        .get(2)
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);
    let hhmm = hhmm_str.trim();
    if hhmm.len() != 4 || !hhmm.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ValidationIssue::error(
            ValidationField::DepartureTime,
            "invalid_departure_time",
            "Write the departure time as 4 digits, such as 1430.",
        ));
    }
    let hour = hhmm
        .get(0..2)
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(99);
    let minute = hhmm
        .get(2..4)
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(99);
    let dt = CivilDateTime {
        year,
        month,
        day,
        hour,
        minute,
        second: 0,
    };
    civil_to_unix(dt, offset_minutes).ok_or_else(|| {
        ValidationIssue::error(
            ValidationField::DepartureTime,
            "invalid_departure_calendar",
            "The departure date or time does not exist.",
        )
    })
}

/// Howard Hinnant `days_from_civil` (Euclidean calendar arithmetic).
const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let m = month as i64;
    let d = day as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Howard Hinnant `civil_from_days`.
const fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u8, d as u8)
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}
