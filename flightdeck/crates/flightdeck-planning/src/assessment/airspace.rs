//! Airspace the planned path enters, as opposed to airspace above or below it.

use flightdeck_map::airspace::query::AirspaceCrossing;
use serde::{Deserialize, Serialize};

use super::wording::feet;
use super::{Evidence, Finding, Severity, Subject, altitude_at};
use crate::cruising::FlightRules;

/// Airspace over and under a path, and whether there was anything to look it up in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirspaceAlong {
    /// False when no airspace data is installed. Then an empty list says nothing.
    pub airspace_charted: bool,
    /// Airspace and flight restrictions in the order they are met.
    pub airspaces: Vec<AirspaceCrossing>,
}

pub(super) fn findings(evidence: &Evidence<'_>) -> Vec<Finding> {
    let mut found: Vec<(Finding, &AirspaceCrossing, f64)> = Vec::new();
    for crossing in evidence
        .airspace
        .airspaces
        .iter()
        .filter(|c| enters(evidence, c))
    {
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
    let summary = summary(evidence, found.is_empty());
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
        .chain(summary)
        .collect()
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
