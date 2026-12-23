//! Findings from weather at the ends of the flight and along it.

use airmass_core::FlightCategory;

use super::wording::feet;
use super::{Evidence, Finding, Severity, Subject, altitude_at};
use crate::advisories::{AdvisoryCoverage, Hazard, HazardSpan};
use crate::cruising::FlightRules;
use crate::outlook::AirportOutlook;
use crate::terminal::Conditions;

pub(super) fn weather(evidence: &Evidence<'_>) -> Vec<Finding> {
    let mut findings = vec![
        airport(
            Subject::DepartureWeather,
            evidence.departure,
            evidence.rules,
        ),
        airport(
            Subject::DestinationWeather,
            evidence.destination,
            evidence.rules,
        ),
    ];
    findings.extend(alternate(evidence));
    findings
}

fn airport(subject: Subject, outlook: &AirportOutlook, rules: FlightRules) -> Finding {
    let Some(category) = outlook.planning_category() else {
        return Finding::new(
            subject,
            Severity::Caution,
            format!("{} weather unknown", outlook.ident),
            "No usable report or forecast nearby",
        );
    };
    let severity = match (rules, category) {
        (FlightRules::Vfr, FlightCategory::Ifr | FlightCategory::Lifr) => Severity::Stop,
        (FlightRules::Vfr, FlightCategory::Mvfr) | (FlightRules::Ifr, FlightCategory::Lifr) => {
            Severity::Caution
        }
        (FlightRules::Ifr, FlightCategory::Ifr) => Severity::Note,
        _ => Severity::Clear,
    };
    Finding::new(
        subject,
        severity,
        format!("{} {}", outlook.ident, label(category)),
        source_line(outlook),
    )
}

/// The conditions that set the category, and the station they come from.
fn source_line(outlook: &AirportOutlook) -> String {
    let nearby = |station: &str, distance_nm: f64| {
        if station == outlook.ident {
            String::new()
        } else {
            format!(", from {station} {distance_nm:.0} NM away")
        }
    };
    if let Some(forecast) = &outlook.forecast {
        let worst = forecast
            .expected
            .variations
            .iter()
            .filter(|v| v.category == forecast.expected.worst_category)
            .find(|_| forecast.expected.category != forecast.expected.worst_category);
        let chance = worst.map_or_else(String::new, |v| {
            v.probability_pct.map_or_else(
                || " at times".to_owned(),
                |percent| format!(" ({percent} % chance)"),
            )
        });
        let shown = worst.map_or(&forecast.expected.prevailing, |v| &v.conditions);
        return format!(
            "Forecast {}{chance}{}",
            summary(shown),
            nearby(&forecast.station, forecast.distance_nm)
        );
    }
    outlook.observed.as_ref().map_or_else(String::new, |o| {
        format!(
            "Reported {}{}. No forecast for the time",
            summary(&o.conditions),
            nearby(&o.station, o.distance_nm)
        )
    })
}

fn summary(conditions: &Conditions) -> String {
    let visibility = conditions.visibility_sm.map_or_else(
        || "visibility unknown".to_owned(),
        |miles| {
            let plus = if conditions.visibility_or_more {
                "+"
            } else {
                ""
            };
            format!("{miles}{plus} SM")
        },
    );
    let sky = conditions.ceiling_ft.map_or_else(
        || {
            if conditions.sky_reported {
                "no ceiling".to_owned()
            } else {
                "sky unknown".to_owned()
            }
        },
        |ceiling| format!("ceiling {}", feet(f64::from(ceiling))),
    );
    conditions.weather.as_ref().map_or_else(
        || format!("{sky}, {visibility}"),
        |weather| format!("{sky}, {visibility}, {weather}"),
    )
}

const fn label(category: FlightCategory) -> &'static str {
    match category {
        FlightCategory::Vfr => "VFR",
        FlightCategory::Mvfr => "marginal VFR",
        FlightCategory::Ifr => "IFR",
        FlightCategory::Lifr => "low IFR",
        _ => "unknown",
    }
}

fn alternate(evidence: &Evidence<'_>) -> Option<Finding> {
    if evidence.rules != FlightRules::Ifr || evidence.alternate_planned {
        return None;
    }
    match evidence.alternate_required {
        Some(false) => None,
        Some(true) => Some(Finding::new(
            Subject::Alternate,
            Severity::Stop,
            "Alternate required",
            "Forecast is below 2,000 ft and 3 SM within an hour of arrival (14 CFR 91.169)",
        )),
        None => Some(Finding::new(
            Subject::Alternate,
            Severity::Stop,
            "Alternate required",
            "No forecast shows 2,000 ft and 3 SM within an hour of arrival (14 CFR 91.169)",
        )),
    }
}

pub(super) fn advisories(
    hazards: &[HazardSpan],
    rules: FlightRules,
) -> impl Iterator<Item = Finding> + '_ {
    hazards
        .iter()
        .filter(|hazard| hazard.on_path)
        .map(move |hazard| {
            let floor = if hazard.floor_ft > 0.0 {
                feet(hazard.floor_ft)
            } else {
                "surface".to_owned()
            };
            let band = hazard
                .ceiling_ft
                .map_or_else(String::new, |top| format!(", {floor} to {}", feet(top)));
            let severity = match hazard.hazard {
                Hazard::Convection | Hazard::VolcanicAsh => Severity::Stop,
                Hazard::InstrumentConditions | Hazard::MountainObscuration
                    if rules == FlightRules::Ifr =>
                {
                    Severity::Note
                }
                _ => Severity::Caution,
            };
            Finding::new(
                Subject::Advisory,
                severity,
                hazard.hazard.label(),
                format!(
                    "{}, {:.0} to {:.0} NM{band}",
                    hazard.name, hazard.start_nm, hazard.end_nm
                ),
            )
        })
}

/// Says so when advisories are missing, because their absence must not read as good weather.
pub(super) fn advisory_gap(coverage: AdvisoryCoverage, arrival_unix: i64) -> Option<Finding> {
    let (severity, title, detail) = match coverage.gairmets_until_unix {
        _ if !coverage.sigmets => (
            Severity::Caution,
            "No SIGMETs received",
            "Hazardous weather on the route is unknown",
        ),
        None => (
            Severity::Caution,
            "No AIRMETs received",
            "Icing, turbulence and IFR areas on the route are unknown",
        ),
        Some(until) if arrival_unix > until => (
            Severity::Note,
            "AIRMETs not issued for this time yet",
            "Check again within 12 hours of departure",
        ),
        Some(_) => return None,
    };
    Some(Finding::new(Subject::Advisory, severity, title, detail))
}

/// Icing needs liquid water below freezing. The model offers temperature and humidity, so this
/// says where both are met and leaves the judgement to the pilot.
pub(super) fn icing(evidence: &Evidence<'_>) -> Option<Finding> {
    const MOIST_PCT: f64 = 80.0;
    let lowest_freezing = evidence
        .freezing_level
        .iter()
        .map(|point| point.altitude_ft)
        .reduce(f64::min)?;
    let top = evidence.log.top_altitude_ft;
    if top <= lowest_freezing {
        return Some(Finding::new(
            Subject::Icing,
            Severity::Clear,
            "Below the freezing level",
            format!("Freezing level {}", feet(lowest_freezing)),
        ));
    }
    let moist = evidence.air.iter().any(|sample| {
        let near_path = altitude_at(evidence.track, sample.distance_nm)
            .is_some_and(|altitude| (altitude - sample.altitude_ft).abs() <= 1_000.0);
        near_path
            && (-20.0..=0.0).contains(&sample.temperature_c)
            && sample
                .relative_humidity_pct
                .is_some_and(|rh| rh >= MOIST_PCT)
    });
    let (severity, title) = if moist {
        (Severity::Caution, "Icing possible")
    } else {
        (Severity::Note, "Above the freezing level")
    };
    let moisture = if moist { "in moist air" } else { "in dry air" };
    Some(Finding::new(
        Subject::Icing,
        severity,
        title,
        format!(
            "Cruise is {} above the {} freezing level {moisture}",
            feet(top - lowest_freezing),
            feet(lowest_freezing)
        ),
    ))
}

pub(super) fn density_altitude(evidence: &Evidence<'_>) -> Vec<Finding> {
    const NOTABLE_FT: f64 = 2_000.0;
    let ends = [
        (evidence.departure, evidence.elevations_ft.0),
        (evidence.destination, evidence.elevations_ft.1),
    ];
    ends.into_iter()
        .filter_map(|(outlook, elevation)| {
            let density = outlook.density_altitude_ft?;
            (density - elevation >= NOTABLE_FT).then(|| {
                Finding::new(
                    Subject::DensityAltitude,
                    Severity::Caution,
                    format!("{} density altitude {}", outlook.ident, feet(density)),
                    format!(
                        "Field elevation {}. Check take-off and landing distance",
                        feet(elevation)
                    ),
                )
            })
        })
        .collect()
}

/// Whether 14 CFR 91.169 requires an alternate: any forecast within an hour of the arrival below
/// a 2,000 ft ceiling or 3 SM. `None` when no forecast covers the whole window.
pub(crate) fn alternate_required(window: &[AirportOutlook]) -> Option<bool> {
    let mut required = false;
    for outlook in window {
        let expected = &outlook.forecast.as_ref()?.expected;
        let conditions = std::iter::once(&expected.prevailing)
            .chain(expected.variations.iter().map(|v| &v.conditions));
        for state in conditions {
            let visibility = state.visibility_sm?;
            if !state.sky_reported {
                return None;
            }
            required |= visibility < 3.0 || state.ceiling_ft.is_some_and(|feet| feet < 2_000);
        }
    }
    Some(required)
}
