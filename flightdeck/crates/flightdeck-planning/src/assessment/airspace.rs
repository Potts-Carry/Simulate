//! Airspace the planned path enters, and areas to stay out of that it comes near.

#[cfg(test)]
mod tests;

use flightdeck_map::airspace::query::InspectedAirspaceHit;
use serde::Serialize;

use super::wording::{altitude_msl, feet};
use super::{Evidence, Finding, Severity, Subject};
use crate::airspace::AirspaceArea;
use crate::cruising::FlightRules;

/// The airspace a route through one place has to reckon with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotAirspace {
    /// Display name.
    pub name: String,
    /// Published vertical limits in words.
    pub altitude_summary: String,
    /// How much it would matter to a flight that enters it.
    pub severity: Severity,
}

/// The most serious airspace over one place, or `None` where there is nothing to act on.
///
/// It is graded as the assessment of a plan grades it, so a leg on its way to a place and the plan
/// that then goes through it cannot disagree. Class A is left to the plan: it lies over every place,
/// and only the altitude of the flight tells whether that matters.
#[must_use]
pub fn spot_airspace(hits: &[InspectedAirspaceHit], rules: FlightRules) -> Option<SpotAirspace> {
    hits.iter()
        .filter(|hit| hit.class_code != "A")
        .filter_map(|hit| {
            let (severity, _) = requirement(&hit.class_code, &hit.local_type, rules)?;
            Some((severity, hit))
        })
        .min_by_key(|(severity, _)| *severity)
        .map(|(severity, hit)| SpotAirspace {
            name: hit.name.clone(),
            altitude_summary: hit.altitude_summary.clone(),
            severity,
        })
}

pub(super) fn findings(evidence: &Evidence<'_>) -> Vec<Finding> {
    let mut found: Vec<Finding> = evidence
        .airspace
        .airspaces
        .iter()
        .filter_map(|area| entering(area, evidence.rules).or_else(|| near(area)))
        .collect();
    found.extend(summary(evidence, found.is_empty()));
    found
}

fn entering(area: &AirspaceArea, rules: FlightRules) -> Option<Finding> {
    let entered = area.entered?;
    let (severity, requirement) = requirement(&area.class_code, &area.local_type, rules)?;
    Some(Finding::new(
        Subject::Airspace,
        severity,
        area.name.as_str(),
        format!(
            "{requirement} From {:.0} to {:.0} NM, entered at {}",
            entered.start_nm,
            entered.end_nm,
            altitude_msl(entered.altitude_ft),
        ),
    ))
}

/// A prohibited area or flight restriction that is passed beside, over or under.
fn near(area: &AirspaceArea) -> Option<Finding> {
    if !area.is_restriction() {
        return None;
    }
    let limits = area
        .shelves
        .first()
        .map_or("", |shelf| shelf.altitude_summary.as_str());
    let place = match (area.abeam, area.passes_by_ft) {
        (Some(abeam), _) => format!("{}, {:.0} NM out", abeam.words(), area.start_nm),
        (None, Some(gap)) if gap >= 0.0 => format!("The path is {} above it", feet(gap)),
        (None, Some(gap)) => format!("The path is {} below it", feet(-gap)),
        (None, None) => return None,
    };
    // An altimeter error or a mile of drift is no margin around an area that is closed.
    let is_close = area.abeam.map_or(
        area.passes_by_ft.is_some_and(|gap| gap.abs() < 500.0),
        |a| a.distance_nm <= 2.0,
    );
    Some(Finding::new(
        Subject::Airspace,
        if is_close {
            Severity::Caution
        } else {
            Severity::Note
        },
        area.name.as_str(),
        if limits.is_empty() {
            format!("{place}. Stay outside.")
        } else {
            format!("{place}. {limits}. Stay outside.")
        },
    ))
}

/// Says that airspace was not checked, or that the check found nothing to act on.
fn summary(evidence: &Evidence<'_>, nothing_found: bool) -> Option<Finding> {
    if !evidence.airspace.airspace_charted {
        return Some(Finding::new(
            Subject::Airspace,
            Severity::Caution,
            "Airspace not checked",
            "No airspace data is installed. Class B, C and D and special use airspace are not shown.",
        ));
    }
    nothing_found.then(|| {
        Finding::new(
            Subject::Airspace,
            Severity::Clear,
            "No airspace to act on",
            "Checked against the installed airspace data",
        )
    })
}

fn requirement(
    class_code: &str,
    local_type: &str,
    rules: FlightRules,
) -> Option<(Severity, &'static str)> {
    match (class_code, rules) {
        ("P", _) => Some((Severity::Stop, "Flight is prohibited.")),
        ("TFR", _) if local_type == "ACTIVE" => {
            Some((Severity::Stop, "Temporary flight restriction in effect."))
        }
        ("TFR", _) => Some((
            Severity::Caution,
            "Temporary flight restriction, check times.",
        )),
        ("R", _) => Some((
            Severity::Caution,
            "Restricted when active. Permission required.",
        )),
        ("MOA", _) => Some((Severity::Note, "Military activity when active.")),
        ("W" | "ALERT", _) => Some((Severity::Note, "Hazardous activity possible.")),
        ("B", FlightRules::Vfr) => Some((Severity::Note, "Clearance required before entry.")),
        ("C" | "D", FlightRules::Vfr) => {
            Some((Severity::Note, "Two-way radio contact before entry."))
        }
        ("A", FlightRules::Vfr) => Some((Severity::Stop, "VFR is not permitted.")),
        _ => None,
    }
}
