//! Levels as a controller says them and as a message prints them.

use crate::icao::{CruisingLevel, CruisingSpeed, RouteToken};

/// Reads the level that `words` start with, and returns it with the words after it.
pub(super) fn level<'w, 't>(words: &'w [&'t str]) -> Option<(CruisingLevel, &'w [&'t str])> {
    let (level, mut rest) = match words {
        ["FLIGHT", "LEVEL", number, rest @ ..] | ["FL", number, rest @ ..] => {
            (level_alone(&format!("FL{number}"))?, rest)
        }
        [written, rest @ ..] => (stated_level(written)?, rest),
        [] => return None,
    };
    while let ["FT" | "FEET" | "MSL", after @ ..] = rest {
        rest = after;
    }
    Some((level, rest))
}

/// A level on its own: `FL085`, `F330`, `A070`, or `S1130`.
///
/// `M` and four digits is left alone, because a clearance does not say whether `M0840` is a level.
pub(super) fn level_alone(word: &str) -> Option<CruisingLevel> {
    let icao = match word.strip_prefix("FL") {
        Some(number) => format!("F{number}"),
        None if word.starts_with(['A', 'F', 'S']) => word.to_owned(),
        None => return None,
    };
    CruisingLevel::parse(&icao).ok()
}

/// Airways have such names, too, but none with a zero in front: `A301` between two points is one.
pub(super) fn could_be_an_airway(word: &str) -> bool {
    word.starts_with('A') && !word.starts_with("A0")
}

/// The level as it is spoken: `FL240`, or `3,000 ft`.
pub(super) fn level_text(level: CruisingLevel) -> String {
    match level {
        CruisingLevel::AltitudeHundredsFt(hundreds) => {
            crate::clearance::feet_text(u32::from(hundreds).saturating_mul(100))
        }
        CruisingLevel::FlightLevel(hundreds) => format!("FL{hundreds:03}"),
        other => other.to_icao(),
    }
}

/// The first group of Item 15, `N0120A060`: its speed and its level.
pub(super) fn speed_and_level(word: &str) -> Option<(CruisingSpeed, CruisingLevel)> {
    // The group is written the same way behind a point.
    match RouteToken::parse(&format!("AAA/{word}")) {
        Ok(RouteToken::SpeedLevelChange { speed, level, .. }) => Some((speed, level)),
        _ => None,
    }
}

/// A level after a word such as `MAINTAIN`, where a bare number is feet: `7,000`.
fn stated_level(written: &str) -> Option<CruisingLevel> {
    let bare: String = written
        .strip_suffix("FT")
        .unwrap_or(written)
        .chars()
        .filter(|c| !matches!(c, ',' | '.'))
        .collect();
    if let Some(level) = level_alone(&bare) {
        return Some(level);
    }
    let is_number = !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit());
    let feet: i32 = is_number.then(|| bare.parse().ok()).flatten()?;
    ((100..=99_900).contains(&feet) && feet % 100 == 0).then(|| CruisingLevel::from_feet(feet))
}
