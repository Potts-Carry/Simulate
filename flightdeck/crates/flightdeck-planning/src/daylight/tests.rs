use super::*;

const NEWARK: (f64, f64) = (40.6925, -74.1687);
/// 2026-12-23 17:00Z, noon in New Jersey.
const DECEMBER_NOON: i64 = 1_798_045_200;

/// US Naval Observatory times for this position and date: civil twilight begins 06:47, sunrise
/// 07:18, sunset 16:34, civil twilight ends 17:05 EST.
#[test]
fn newark_in_december_matches_the_almanac() {
    let day = Daylight::at(NEWARK.0, NEWARK.1, DECEMBER_NOON);
    let est = |hour: i64, minute: i64| DECEMBER_NOON + ((hour - 12) * 60 + minute) * 60;
    for (event, expected) in [
        (day.civil_dawn_unix, est(6, 47)),
        (day.sunrise_unix, est(7, 18)),
        (day.sunset_unix, est(16, 34)),
        (day.civil_dusk_unix, est(17, 5)),
    ] {
        let error = (event.unwrap() - expected).abs();
        // The almanac rounds to the minute.
        assert!(error <= 60, "{error} s from the almanac");
    }
    assert!(!day.is_night);
}

#[test]
fn night_begins_at_the_end_of_civil_twilight_not_at_sunset() {
    let day = Daylight::at(NEWARK.0, NEWARK.1, DECEMBER_NOON);
    let (sunset, dusk) = (day.sunset_unix.unwrap(), day.civil_dusk_unix.unwrap());
    assert!(!Daylight::at(NEWARK.0, NEWARK.1, sunset + 60).is_night);
    assert!(Daylight::at(NEWARK.0, NEWARK.1, dusk + 60).is_night);
}

#[test]
fn an_evening_in_local_time_belongs_to_the_same_solar_day() {
    // 21:00 EST is already the next day in UTC.
    let evening = Daylight::at(NEWARK.0, NEWARK.1, DECEMBER_NOON + 9 * 3_600);
    let noon = Daylight::at(NEWARK.0, NEWARK.1, DECEMBER_NOON);
    let drift = (evening.sunset_unix.unwrap() - noon.sunset_unix.unwrap()).abs();
    assert!(drift < 60, "{drift}");
    assert!(evening.is_night);
}

#[test]
fn polar_night_has_no_sunrise() {
    let day = Daylight::at(78.0, 15.0, DECEMBER_NOON);
    assert_eq!((day.sunrise_unix, day.sunset_unix), (None, None));
    assert!(day.is_night);
}
