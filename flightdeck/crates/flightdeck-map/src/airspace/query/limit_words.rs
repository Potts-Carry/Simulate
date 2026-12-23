//! Vertical limits of an airspace as a pilot would say them.

use flightbag_core::{AltitudeDatum, VerticalLimit};

use super::geom::format_commas;
use crate::airspace::pmtiles::{CeilingSource, TerrainLimits};

/// A floor and a ceiling in words, such as `Surface to 7,000 ft MSL`.
///
/// A limit that is not itself part of the airspace reads `above 500 ft MSL` or
/// `below 1,800 ft MSL`: another airspace owns that altitude.
#[must_use]
pub fn limits_in_words(lower: VerticalLimit, upper: VerticalLimit) -> String {
    charted_limits_in_words(
        lower,
        upper,
        TerrainLimits::default(),
        CeilingSource::Defined,
    )
}

/// [`limits_in_words`] with the terrain clearances and open tops that charts publish.
pub(in crate::airspace) fn charted_limits_in_words(
    lower: VerticalLimit,
    upper: VerticalLimit,
    terrain: TerrainLimits,
    ceiling_source: CeilingSource,
) -> String {
    let floor = limit_in_words(lower, terrain.lower_min_agl_ft, "above");
    let mut words = match ceiling_source {
        CeilingSource::AndAbove => format!("{floor} and above"),
        CeilingSource::Unspecified => format!("{floor}, ceiling not published"),
        CeilingSource::Defined => {
            let ceiling = limit_in_words(upper, terrain.upper_min_agl_ft, "below");
            format!("{floor} to {ceiling}")
        }
    };
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

fn limit_in_words(limit: VerticalLimit, terrain_ft: Option<i32>, outside: &str) -> String {
    let feet = limit.value_ft;
    let mut words = match limit.datum {
        AltitudeDatum::Surface => "surface".to_owned(),
        AltitudeDatum::Agl if feet == 0 => "surface".to_owned(),
        AltitudeDatum::Unlimited => return "unlimited".to_owned(),
        AltitudeDatum::FlightLevel => format!("FL{:03}", feet / 100),
        datum => format!(
            "{} ft {}",
            format_commas(feet),
            datum.tag().to_ascii_uppercase()
        ),
    };
    if let Some(clearance) = terrain_ft {
        let clearance = format_commas(clearance);
        words = format!("the higher of {words} and {clearance} ft AGL");
    }
    if limit.exclusive {
        words = format!("{outside} {words}");
    }
    words
}

/// Limits in the short form of a label on the map, such as `SFC - FL180`.
pub(in crate::airspace) fn limits_on_the_map(lower: VerticalLimit, upper: VerticalLimit) -> String {
    let short = |limit: VerticalLimit, outside: &str| {
        let feet = limit.value_ft;
        let text = match limit.datum {
            AltitudeDatum::Surface => "SFC".to_owned(),
            AltitudeDatum::Agl if feet == 0 => "SFC".to_owned(),
            AltitudeDatum::Unlimited => return "UNL".to_owned(),
            AltitudeDatum::FlightLevel => format!("FL{:03}", feet / 100),
            datum => {
                let datum = datum.tag().to_ascii_uppercase();
                format!("{}' {datum}", format_commas(feet))
            }
        };
        let outside = if limit.exclusive { outside } else { "" };
        format!("{outside}{text}")
    };
    format!("{} - {}", short(lower, ">"), short(upper, "<"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(value_ft: i32, datum: AltitudeDatum) -> VerticalLimit {
        VerticalLimit {
            value_ft,
            datum,
            exclusive: false,
        }
    }

    #[test]
    fn plain_limits() {
        let surface = limit(0, AltitudeDatum::Surface);
        let msl = |feet| limit(feet, AltitudeDatum::Msl);
        for (lower, upper, words) in [
            (surface, msl(7_000), "Surface to 7,000 ft MSL"),
            (msl(2_000), msl(10_000), "2,000 ft MSL to 10,000 ft MSL"),
            (
                surface,
                VerticalLimit::flight_level(180),
                "Surface to FL180",
            ),
            (
                limit(0, AltitudeDatum::Agl),
                limit(0, AltitudeDatum::Unlimited),
                "Surface to unlimited",
            ),
        ] {
            assert_eq!(limits_in_words(lower, upper), words);
        }
    }

    #[test]
    fn a_shared_altitude_belongs_to_the_other_airspace() {
        let mut lower = limit(500, AltitudeDatum::Msl);
        lower.exclusive = true;
        let mut upper = limit(1_800, AltitudeDatum::Msl);
        upper.exclusive = true;
        assert_eq!(
            limits_in_words(lower, upper),
            "Above 500 ft MSL to below 1,800 ft MSL"
        );
    }

    #[test]
    fn a_terrain_clearance_can_raise_a_limit() {
        let terrain = TerrainLimits {
            lower_min_agl_ft: Some(3_000),
            upper_min_agl_ft: None,
        };
        let words = charted_limits_in_words(
            limit(11_000, AltitudeDatum::Msl),
            VerticalLimit::flight_level(180),
            terrain,
            CeilingSource::Defined,
        );
        assert_eq!(
            words,
            "The higher of 11,000 ft MSL and 3,000 ft AGL to FL180"
        );
    }
}
