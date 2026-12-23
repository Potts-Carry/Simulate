//! Conversion between Unix time and calendar dates.

/// Converts a proleptic Gregorian UTC date and time to Unix seconds.
pub(crate) fn civil_to_unix(
    year: i64,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> Option<i64> {
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let era = shifted_year.div_euclid(400);
    let year_of_era = shifted_year.rem_euclid(400);
    let month_from_march = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second))
}

/// Calendar date in UTC of a Unix time.
pub(crate) fn unix_to_date(unix: i64) -> (i64, i64, i64) {
    let days = unix.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_convert_across_a_leap_day() {
        assert_eq!(civil_to_unix(1970, 1, 1, 0, 0, 0), Some(0));
        assert_eq!(civil_to_unix(2024, 2, 29, 12, 0, 0), Some(1_709_208_000));
        assert_eq!(civil_to_unix(2026, 13, 1, 0, 0, 0), None);
    }

    #[test]
    fn both_directions_agree_on_every_day_for_a_century() {
        let start = civil_to_unix(1999, 12, 31, 0, 0, 0).unwrap();
        for day in 0..36_600 {
            let unix = start + day * 86_400 + 43_210;
            let (year, month, date) = unix_to_date(unix);
            let back = civil_to_unix(year, month as u8, date as u8, 12, 0, 10);
            assert_eq!(back, Some(unix));
        }
    }
}
