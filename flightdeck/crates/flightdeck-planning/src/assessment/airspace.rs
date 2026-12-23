//! Airspace the planned path enters, as opposed to airspace above or below it.

use flightdeck_map::airspace::query::AirspaceCrossing;

use super::wording::feet;
use super::{Evidence, Finding, Severity, Subject, altitude_at};
use crate::cruising::FlightRules;

pub(super) fn findings(evidence: &Evidence<'_>) -> Vec<Finding> {
    let mut found: Vec<(Finding, &AirspaceCrossing, f64)> = Vec::new();
    for crossing in evidence.airspaces.iter().filter(|c| enters(evidence, c)) {
        let Some((severity, requirement)) = requirement(crossing, evidence.rules) else {
            continue;
        };
        // Sectors of one airspace are one item to act on.
        if let Some((_, _, end)) = found.iter_mut().find(|(_, first, _)| {
            first.class_code == crossing.class_code && base_name(first) == base_name(crossing)
        }) {
            *end = end.max(crossing.end_nm);
            continue;
        }
        found.push((
            Finding::new(
                Subject::Airspace,
                severity,
                base_name(crossing),
                requirement,
            ),
            crossing,
            crossing.end_nm,
        ));
    }
    found
        .into_iter()
        .map(|(mut finding, first, end_nm)| {
            finding.detail = format!(
                "{} From {:.0} to {:.0} NM, entered at {}",
                finding.detail,
                first.start_nm,
                end_nm,
                feet(altitude_at(evidence.track, first.start_nm).unwrap_or_default()),
            );
            finding
        })
        .collect()
}

/// True when the path is inside the vertical limits anywhere between entry and exit.
fn enters(evidence: &Evidence<'_>, crossing: &AirspaceCrossing) -> bool {
    let inside = |altitude: f64| {
        // A floor above ground is compared as if the ground were at sea level, which can only
        // report an airspace too many.
        altitude >= f64::from(crossing.floor_ft) && altitude <= f64::from(crossing.ceiling_ft)
    };
    evidence
        .track
        .iter()
        .filter(|p| p.distance_nm >= crossing.start_nm && p.distance_nm <= crossing.end_nm)
        .map(|p| p.altitude_ft)
        .chain(altitude_at(evidence.track, crossing.start_nm))
        .chain(altitude_at(evidence.track, crossing.end_nm))
        .any(inside)
}

fn requirement(
    crossing: &AirspaceCrossing,
    rules: FlightRules,
) -> Option<(Severity, &'static str)> {
    match (crossing.class_code.as_str(), rules) {
        ("P", _) => Some((Severity::Stop, "Flight is prohibited.")),
        ("TFR", _) if crossing.local_type == "ACTIVE" => {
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

fn base_name(crossing: &AirspaceCrossing) -> &str {
    crossing
        .name
        .split_once(" AREA ")
        .map_or(crossing.name.as_str(), |(base, _)| base)
}
