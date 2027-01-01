//! What a pilot has to look at before this flight, most serious first.

mod airspace;
mod conditions;
#[cfg(test)]
mod tests;
pub(crate) mod wording;

use serde::{Deserialize, Serialize};

use crate::advisories::{AdvisoryCoverage, HazardSpan};
use crate::airspace::AirspaceAlong;
use crate::cruising::FlightRules;
use crate::daylight::Daylight;
use crate::navlog::{FlightPhase, NavLog, TrackPoint, WindCoverage};
use crate::outlook::AirportOutlook;
use crate::profile::{GroundUnder, ProfileAirSample, ProfilePoint, TerrainSample, least_clearance};
pub use airspace::{SpotAirspace, spot_airspace};
pub(crate) use conditions::alternate_required;
use wording::{altitude_msl, duration, feet, gallons};

/// How much a finding matters. Ordered so that the most serious sorts first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// The flight as planned breaks a rule or runs out of margin.
    Stop,
    /// The pilot has to decide something.
    Caution,
    /// Worth knowing.
    Note,
    /// Checked and in order.
    Clear,
}

/// Subject of a finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Subject {
    /// Fuel on board against fuel required.
    Fuel,
    /// Weather at the departure airport.
    DepartureWeather,
    /// Weather at the destination.
    DestinationWeather,
    /// Whether an alternate is required.
    Alternate,
    /// Sunset and night.
    Daylight,
    /// Terrain clearance.
    Terrain,
    /// Airspace on the path.
    Airspace,
    /// SIGMETs and AIRMETs on the path.
    Advisory,
    /// Freezing level against the cruise altitude.
    Icing,
    /// Availability of the wind forecast.
    Winds,
    /// Cruising altitude rules.
    CruisingAltitude,
    /// Density altitude at the ends of the flight.
    DensityAltitude,
}

/// One thing to look at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Subject.
    pub subject: Subject,
    /// Seriousness.
    pub severity: Severity,
    /// The finding in a few words.
    pub title: String,
    /// The numbers behind it.
    pub detail: String,
}

/// Everything the findings are drawn from.
#[derive(Clone, Copy, Debug)]
pub struct Evidence<'a> {
    /// Rules the flight is planned under.
    pub rules: FlightRules,
    /// Nav log.
    pub log: &'a NavLog,
    /// Flown path.
    pub track: &'a [TrackPoint],
    /// Departure weather.
    pub departure: &'a AirportOutlook,
    /// Destination weather.
    pub destination: &'a AirportOutlook,
    /// True when the instrument rules require an alternate.
    pub alternate_required: Option<bool>,
    /// True when an alternate is planned.
    pub alternate_planned: bool,
    /// Sun at the destination on arrival.
    pub arrival_daylight: &'a Daylight,
    /// Elevation of both ends in feet.
    pub elevations_ft: (f64, f64),
    /// Terrain along the route, as far as it is loaded.
    pub terrain: &'a [TerrainSample],
    /// Whole width of the corridor in nautical miles.
    pub corridor_width_nm: f64,
    /// Airspace over and under the route.
    pub airspace: &'a AirspaceAlong,
    /// Weather advisories on the path.
    pub hazards: &'a [HazardSpan],
    /// Advisories received.
    pub advisory_coverage: AdvisoryCoverage,
    /// Freezing level along the route.
    pub freezing_level: &'a [ProfilePoint],
    /// Air samples along the route.
    pub air: &'a [ProfileAirSample],
}

impl Finding {
    fn new(
        subject: Subject,
        severity: Severity,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            subject,
            severity,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// Every finding, most serious first and in the order of a preflight within a severity.
#[must_use]
pub fn assess(evidence: &Evidence<'_>) -> Vec<Finding> {
    let mut findings = vec![fuel(evidence)];
    findings.extend(conditions::weather(evidence));
    findings.extend(conditions::advisories(evidence.hazards, evidence.rules));
    findings.extend(conditions::advisory_gap(evidence.advisory_coverage));
    findings.push(terrain(evidence));
    findings.extend(terrain_beside(evidence));
    findings.extend(airspace::findings(evidence));
    findings.extend(daylight(evidence));
    findings.extend(conditions::icing(evidence));
    findings.extend(cruising_altitude(evidence));
    findings.extend(conditions::density_altitude(evidence));
    findings.extend(winds(evidence.log));
    findings.sort_by_key(|finding| finding.severity);
    findings
}

fn fuel(evidence: &Evidence<'_>) -> Finding {
    let fuel = &evidence.log.fuel;
    let need = format!(
        "{} required, including the {:.0} min reserve of {}",
        gallons(fuel.required_gal),
        fuel.reserve_min,
        fuel.reserve_citation
    );
    let (Some(margin), Some(endurance)) = (fuel.margin_gal, fuel.landing_endurance_min) else {
        return Finding::new(
            Subject::Fuel,
            Severity::Caution,
            "Fuel on board not entered",
            need,
        );
    };
    if margin < 0.0 {
        return Finding::new(
            Subject::Fuel,
            Severity::Stop,
            format!("{} short of legal fuel", gallons(-margin)),
            need,
        );
    }
    let title = format!("Lands with {}", duration(endurance * 60.0));
    // An hour at landing is the common personal minimum above the legal one.
    let severity = if endurance < 60.0 {
        Severity::Caution
    } else {
        Severity::Clear
    };
    Finding::new(Subject::Fuel, severity, title, need)
}

fn terrain(evidence: &Evidence<'_>) -> Finding {
    let total = evidence.log.distance_nm;
    let covered = terrain_covers(evidence.terrain, total);
    let Some(lowest) = least_clearance(evidence.track, evidence.terrain, GroundUnder::Path) else {
        return Finding::new(
            Subject::Terrain,
            Severity::Caution,
            "Terrain not checked",
            "No elevation data is loaded along the route",
        );
    };
    let detail = format!(
        "Lowest over terrain at {}, {:.0} NM out{}",
        altitude_msl(lowest.elevation_ft),
        lowest.distance_nm,
        if covered {
            ""
        } else {
            ". Part of the route has no elevation data"
        }
    );
    let required = clearance_required_ft(lowest.elevation_ft);
    if lowest.clearance_ft <= 0.0 {
        return Finding::new(
            Subject::Terrain,
            Severity::Stop,
            "Path is below terrain",
            detail,
        );
    }
    let severity = if lowest.clearance_ft < required || !covered {
        Severity::Caution
    } else {
        Severity::Clear
    };
    Finding::new(
        Subject::Terrain,
        severity,
        format!("Clears terrain by {}", feet(lowest.clearance_ft)),
        detail,
    )
}

/// Height kept over ground: 1,000 ft, and 2,000 ft in the mountains.
fn clearance_required_ft(elevation_ft: f64) -> f64 {
    if elevation_ft >= 5_000.0 {
        2_000.0
    } else {
        1_000.0
    }
}

/// Ground that is not under the path but would be met by leaving it.
fn terrain_beside(evidence: &Evidence<'_>) -> Option<Finding> {
    let lowest = least_clearance(evidence.track, evidence.terrain, GroundUnder::Corridor)?;
    let under = least_clearance(evidence.track, evidence.terrain, GroundUnder::Path)?;
    let required = clearance_required_ft(lowest.elevation_ft);
    // Ground under the path itself is reported by its own finding.
    if lowest.clearance_ft >= required || under.clearance_ft < required {
        return None;
    }
    let (severity, rule) = match evidence.rules {
        FlightRules::Ifr => (
            Severity::Caution,
            format!(
                ". Off airways, stay {} above the highest obstacle within 4 NM (14 CFR 91.177)",
                feet(required)
            ),
        ),
        FlightRules::Vfr => (Severity::Note, String::new()),
    };
    let relation = if lowest.clearance_ft < 0.0 {
        format!("{} above the path", feet(-lowest.clearance_ft))
    } else {
        format!("{} below the path", feet(lowest.clearance_ft))
    };
    Some(Finding::new(
        Subject::Terrain,
        severity,
        "High ground beside the path",
        format!(
            "Terrain at {}, {relation}, within {:.0} NM of it at {:.0} NM out{rule}",
            altitude_msl(lowest.elevation_ft),
            (evidence.corridor_width_nm / 2.0).max(1.0),
            lowest.distance_nm,
        ),
    ))
}

fn terrain_covers(terrain: &[TerrainSample], total_nm: f64) -> bool {
    let allowed_gap = (total_nm / 10.0).max(2.0);
    let mut last = 0.0;
    for sample in terrain {
        if sample.distance_nm - last > allowed_gap {
            return false;
        }
        last = sample.distance_nm;
    }
    !terrain.is_empty() && total_nm - last <= allowed_gap
}

fn daylight(evidence: &Evidence<'_>) -> Option<Finding> {
    let arrival = evidence.log.arrival_unix;
    let sun = evidence.arrival_daylight;
    let (sunset, dusk) = (sun.sunset_unix?, sun.civil_dusk_unix?);
    let before_sunset = (sunset - arrival) as f64;
    if sun.is_night {
        let severity = match evidence.rules {
            FlightRules::Vfr => Severity::Caution,
            FlightRules::Ifr => Severity::Note,
        };
        return Some(Finding::new(
            Subject::Daylight,
            severity,
            "Lands at night",
            if arrival >= dusk {
                format!(
                    "{} after the end of civil twilight",
                    duration((arrival - dusk) as f64)
                )
            } else {
                "Before the start of civil twilight".to_owned()
            },
        ));
    }
    if before_sunset < 0.0 {
        return Some(Finding::new(
            Subject::Daylight,
            Severity::Note,
            "Lands after sunset",
            format!(
                "{} after sunset, in civil twilight",
                duration(-before_sunset)
            ),
        ));
    }
    let severity = if before_sunset < 3_600.0 {
        Severity::Note
    } else {
        Severity::Clear
    };
    Some(Finding::new(
        Subject::Daylight,
        severity,
        "Lands in daylight",
        format!("{} before sunset", duration(before_sunset)),
    ))
}

fn cruising_altitude(evidence: &Evidence<'_>) -> Option<Finding> {
    let top = evidence.log.top_altitude_ft;
    let surface = evidence
        .terrain
        .iter()
        .map(|sample| sample.elevation_ft)
        .fold(
            evidence.elevations_ft.0.max(evidence.elevations_ft.1),
            f64::max,
        );
    let mut leg_end_nm = 0.0;
    let leg = evidence.log.legs.iter().find(|leg| {
        let leg_start_nm = leg_end_nm;
        leg_end_nm += leg.distance_nm;
        let flown_level = evidence.track.iter().any(|point| {
            point.phase == FlightPhase::Cruise
                && (leg_start_nm..leg_end_nm).contains(&point.distance_nm)
        });
        flown_level
            && !evidence
                .rules
                .permits(top, leg.course_magnetic_deg, surface)
    })?;
    let course = leg.course_magnetic_deg;
    let (rule, wanted) = match evidence.rules {
        FlightRules::Vfr => ("14 CFR 91.159", "thousands plus 500 ft"),
        FlightRules::Ifr => ("14 CFR 91.179", "thousands"),
    };
    let parity = if course.rem_euclid(360.0) < 180.0 {
        "odd"
    } else {
        "even"
    };
    Some(Finding::new(
        Subject::CruisingAltitude,
        Severity::Caution,
        format!("{} is off the cruising rule", feet(top)),
        format!(
            "{} to {}, course {course:03.0}°: {parity} {wanted} ({rule})",
            leg.from, leg.to
        ),
    ))
}

fn winds(log: &NavLog) -> Option<Finding> {
    let (title, detail) = match log.wind_coverage {
        WindCoverage::Full => return None,
        WindCoverage::Partial => (
            "Winds missing on part of the route",
            "Legs without a forecast are computed in still air",
        ),
        WindCoverage::None => ("No winds aloft", "Times and fuel are computed in still air"),
    };
    Some(Finding::new(
        Subject::Winds,
        Severity::Caution,
        title,
        detail,
    ))
}
