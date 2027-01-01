//! RFC 3339 timestamps, read into and written from Unix seconds.

use time::{Date, Month};

/// Parses an RFC-3339 UTC/offset timestamp string into Unix UTC seconds.
#[must_use]
pub fn parse_rfc3339_unix_s(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 20 {
        return None;
    }
    let date_part = s.get(0..10)?;
    if s.get(10..11) != Some("T") && s.get(10..11) != Some("t") {
        return None;
    }
    let time_and_tz = s.get(11..)?;
    let (time_part, tz_offset_s) = split_tz_suffix(time_and_tz)?;
    let hms_main = time_part.split('.').next()?;
    let mut df = date_part.split('-');
    let year: i32 = df.next()?.parse().ok()?;
    let month: u8 = df.next()?.parse().ok()?;
    let day: u8 = df.next()?.parse().ok()?;
    let mut tf = hms_main.split(':');
    let hour: u8 = tf.next()?.parse().ok()?;
    let minute: u8 = tf.next()?.parse().ok()?;
    let second: u8 = tf.next()?.parse().ok()?;
    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    let naive_unix = date
        .with_hms(hour, minute, second)
        .ok()?
        .assume_utc()
        .unix_timestamp();
    Some(naive_unix.saturating_sub(tz_offset_s))
}

fn split_tz_suffix(s: &str) -> Option<(&str, i64)> {
    if let Some(prefix) = s.strip_suffix('Z').or_else(|| s.strip_suffix('z')) {
        return Some((prefix, 0));
    }
    let plus_pos = s.rfind('+');
    let minus_pos = s.rfind('-');
    let pos = plus_pos.max(minus_pos)?;
    let (head, tz) = s.split_at_checked(pos)?;
    let sign: i64 = if tz.starts_with('-') { -1 } else { 1 };
    let digits = tz.get(1..)?;
    let (hh, mm) = digits.split_once(':')?;
    let h: i64 = hh.parse().ok()?;
    let m: i64 = mm.parse().ok()?;
    Some((
        head,
        sign.saturating_mul(h.saturating_mul(3_600).saturating_add(m.saturating_mul(60))),
    ))
}

/// Formats UTC Unix seconds as an RFC-3339 `"YYYY-MM-DDTHH:MM:SSZ"` string.
#[must_use]
pub fn format_unix_rfc3339(unix_s: i64) -> Option<String> {
    let dt = time::OffsetDateTime::from_unix_timestamp(unix_s).ok()?;
    let month_u8: u8 = dt.month().into();
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        dt.year(),
        month_u8,
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    ))
}
