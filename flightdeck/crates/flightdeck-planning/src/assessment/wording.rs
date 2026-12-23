//! Numbers as a pilot reads them.

/// First flight level of the United States in feet.
pub(crate) const FIRST_FLIGHT_LEVEL_FT: f64 = 18_000.0;

/// `7,000 ft MSL`, or `FL250` from 18,000 ft.
pub(crate) fn altitude_msl(value: f64) -> String {
    if value >= FIRST_FLIGHT_LEVEL_FT {
        format!("FL{:.0}", value / 100.0)
    } else {
        format!("{} MSL", feet(value))
    }
}

/// `7,000 ft`.
pub(crate) fn feet(value: f64) -> String {
    let rounded = (value / 100.0).round() as i64 * 100;
    let (thousands, rest) = (rounded.abs() / 1_000, rounded.abs() % 1_000);
    let sign = if rounded < 0 { "-" } else { "" };
    if thousands > 0 {
        format!("{sign}{thousands},{rest:03} ft")
    } else {
        format!("{sign}{rest} ft")
    }
}

/// `2.3 gal`.
pub(super) fn gallons(value: f64) -> String {
    format!("{value:.1} gal")
}

/// `1 h 40 min`, or `25 min` under an hour.
pub(super) fn duration(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as i64;
    let (hours, rest) = (minutes / 60, minutes % 60);
    if hours > 0 {
        format!("{hours} h {rest:02} min")
    } else {
        format!("{rest} min")
    }
}
