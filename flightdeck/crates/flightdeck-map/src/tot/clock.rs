//! Reads and writes the time of day of a time on target.

use thiserror::Error;

const DAY_S: i64 = 86_400;

/// Why an entry is not a time of day. The text is what the pilot reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TotEntryError {
    /// The entry is not hours, minutes and optional seconds.
    #[error("Enter a time as HH:MM:SS.")]
    Format,
    /// Hours, minutes or seconds are out of range.
    #[error("Enter a time from 00:00:00 to 23:59:59.")]
    Range,
}

/// Reads `HH:MM:SS`, `HH:MM`, `HHMMSS` or `HHMM` as the next such time at or after
/// `not_before_utc_s`, so an entry just past midnight means tomorrow.
///
/// Only the hour may be a single digit. `11:3` is `11:35` with a digit still to come, and it must
/// not be taken for 11:03.
///
/// `utc_offset_s` is the offset of the clock the entry was read from; zero reads Zulu. An entry that
/// ends in `Z` says itself that it is Zulu, and is read so on any clock.
///
/// # Errors
///
/// Returns why the entry is not a time of day.
pub fn parse_tot_entry(
    entry: &str,
    utc_offset_s: i32,
    not_before_utc_s: i64,
) -> Result<i64, TotEntryError> {
    let entry = entry.trim();
    let (entry, utc_offset_s) = match entry.strip_suffix(['z', 'Z']) {
        Some(zulu) => (zulu.trim_end(), 0),
        None => (entry, utc_offset_s),
    };
    let fields: Vec<&str> = if entry.contains(':') {
        entry.split(':').collect()
    } else if entry.is_ascii() && matches!(entry.len(), 4 | 6) {
        [entry.get(0..2), entry.get(2..4), entry.get(4..6)]
            .into_iter()
            .flatten()
            .collect()
    } else {
        return Err(TotEntryError::Format);
    };
    let mut values = [0_i64; 3];
    if !(2..=3).contains(&fields.len()) {
        return Err(TotEntryError::Format);
    }
    for (index, (slot, field)) in values.iter_mut().zip(&fields).enumerate() {
        let is_whole = field.len() == 2 || (index == 0 && field.len() == 1);
        let is_digits = is_whole && field.bytes().all(|b| b.is_ascii_digit());
        *slot = field
            .parse()
            .ok()
            .filter(|_| is_digits)
            .ok_or(TotEntryError::Format)?;
    }
    let [hours, minutes, seconds] = values;
    if hours > 23 || minutes > 59 || seconds > 59 {
        return Err(TotEntryError::Range);
    }
    let time_of_day = hours * 3_600 + minutes * 60 + seconds;
    let wait = (time_of_day - i64::from(utc_offset_s))
        .saturating_sub(not_before_utc_s)
        .rem_euclid(DAY_S);
    Ok(not_before_utc_s.saturating_add(wait))
}

/// Writes a time of day as `HH:MM:SS`, with `Z` when the clock is Zulu.
#[must_use]
pub fn format_clock(utc_s: i64, utc_offset_s: i32) -> String {
    let time = utc_s
        .saturating_add(i64::from(utc_offset_s))
        .rem_euclid(DAY_S);
    let zulu = if utc_offset_s == 0 { "Z" } else { "" };
    format!(
        "{:02}:{:02}:{:02}{zulu}",
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}
