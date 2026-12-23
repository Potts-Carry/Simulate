//! SIGMETs, G-AIRMETs and pilot reports, placed along a planned path.

mod wire;

#[cfg(test)]
mod tests;

use flightdeck_map::flight_plan::compute_leg_metrics;
use serde::{Deserialize, Serialize};

use crate::error::TerminalError;
use crate::navlog::{EARTH_RADIUS_M, TrackPoint};

/// Height above the airports below which a surface-layer hazard is met.
const SURFACE_LAYER_FT: f64 = 2_000.0;
/// Distance from the path within which a pilot report is offered.
const PIREP_RANGE_NM: f64 = 50.0;
/// Pilot reports offered, nearest first.
const MAX_PIREPS: usize = 12;
/// A G-AIRMET is a snapshot every three hours; each stands for the time nearest to it.
pub(crate) const SNAPSHOT_HALF_S: i64 = 90 * 60;

/// Hazard an advisory warns of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Hazard {
    /// Thunderstorms.
    Convection,
    /// Airframe icing.
    Icing,
    /// Turbulence.
    Turbulence,
    /// Ceiling below 1,000 ft or visibility below 3 SM.
    InstrumentConditions,
    /// Mountains obscured.
    MountainObscuration,
    /// Wind shear below 2,000 ft.
    LowLevelWindShear,
    /// Sustained surface wind above 30 kt.
    StrongSurfaceWind,
    /// Volcanic ash.
    VolcanicAsh,
    /// Anything the reader does not know by name.
    Other,
}

impl Hazard {
    /// Name shown to the pilot.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Convection => "Thunderstorms",
            Self::Icing => "Icing",
            Self::Turbulence => "Turbulence",
            Self::InstrumentConditions => "IFR conditions",
            Self::MountainObscuration => "Mountain obscuration",
            Self::LowLevelWindShear => "Low-level wind shear",
            Self::StrongSurfaceWind => "Strong surface wind",
            Self::VolcanicAsh => "Volcanic ash",
            Self::Other => "Advisory",
        }
    }

    /// True for hazards met only near the ground.
    const fn is_surface_layer(self) -> bool {
        matches!(self, Self::LowLevelWindShear | Self::StrongSurfaceWind)
    }
}

/// Base of an advisory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvisoryBase {
    /// The surface, or not published.
    Surface,
    /// The freezing level.
    FreezingLevel,
    /// Feet MSL.
    Feet(i32),
}

/// One advisory area.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Advisory {
    /// Issued name, such as `Convective SIGMET 14E` or `G-AIRMET Tango 3W`.
    pub name: String,
    /// Hazard.
    pub hazard: Hazard,
    /// True for a SIGMET, which is significant to every aircraft.
    pub is_sigmet: bool,
    /// Start of validity in Unix seconds.
    pub from_unix: i64,
    /// End of validity in Unix seconds.
    pub to_unix: i64,
    /// Base.
    pub base: AdvisoryBase,
    /// Top in feet MSL, when published.
    pub top_ft: Option<i32>,
    /// Reason or full text, as issued.
    pub text: Option<String>,
    /// Outline as latitude and longitude in degrees.
    pub outline: Vec<(f64, f64)>,
}

/// Stretch of the route inside an advisory's outline while it is valid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HazardSpan {
    /// Issued name.
    pub name: String,
    /// Hazard.
    pub hazard: Hazard,
    /// True for a SIGMET.
    pub is_sigmet: bool,
    /// Distance from departure at entry in nautical miles.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles.
    pub end_nm: f64,
    /// Base in feet MSL; the freezing level is resolved along the route.
    pub floor_ft: f64,
    /// Top in feet MSL, when published.
    pub ceiling_ft: Option<f64>,
    /// True when the planned altitude is inside the advisory somewhere on the stretch.
    pub on_path: bool,
    /// End of validity in Unix seconds.
    pub to_unix: i64,
    /// Reason or full text, as issued.
    pub text: Option<String>,
}

/// A pilot report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilotReport {
    /// Report time in Unix seconds.
    pub observed_unix: i64,
    /// Latitude in degrees.
    pub latitude_deg: f64,
    /// Longitude in degrees.
    pub longitude_deg: f64,
    /// Altitude in feet, when reported.
    pub altitude_ft: Option<f64>,
    /// Aircraft type.
    pub aircraft: String,
    /// Reported turbulence in words, such as "light to moderate".
    pub turbulence: Option<String>,
    /// Reported icing in words.
    pub icing: Option<String>,
    /// Report text.
    pub raw: String,
}

/// A pilot report near the planned path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NearbyPilotReport {
    /// The report.
    pub report: PilotReport,
    /// Distance from the path in nautical miles.
    pub offset_nm: f64,
    /// Distance from departure of the nearest point of the path in nautical miles.
    pub along_nm: f64,
}

/// Reads SIGMETs from an AWC `airsigmet` response.
///
/// # Errors
///
/// Returns [`TerminalError`] when the bytes are not the expected JSON.
pub fn parse_sigmets(bytes: &[u8]) -> Result<Vec<Advisory>, TerminalError> {
    wire::sigmets(bytes)
}

/// One or more G-AIRMET snapshots.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GairmetSnapshots {
    /// Times the snapshots are valid at in Unix seconds, also those without a hazard.
    pub valid_unix: Vec<i64>,
    /// Hazard areas. Freezing-level contours are not hazards and are left out.
    pub advisories: Vec<Advisory>,
}

/// Which advisories were received for a flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryCoverage {
    /// True when SIGMETs were received.
    pub sigmets: bool,
    /// End of the last G-AIRMET snapshot received in Unix seconds.
    pub gairmets_until_unix: Option<i64>,
}

/// Reads an AWC `gairmet` response.
///
/// # Errors
///
/// Returns [`TerminalError`] when the bytes are not the expected JSON.
pub fn parse_gairmets(bytes: &[u8]) -> Result<GairmetSnapshots, TerminalError> {
    wire::gairmets(bytes)
}

/// Reads pilot reports from an AWC `pirep` response.
///
/// # Errors
///
/// Returns [`TerminalError`] when the bytes are not the expected JSON.
pub fn parse_pilot_reports(bytes: &[u8]) -> Result<Vec<PilotReport>, TerminalError> {
    wire::pilot_reports(bytes)
}

/// Stretches of the path inside each advisory, in order of entry.
///
/// `freezing_ft` gives the freezing level at a point of the path, for advisories based on it. A
/// base that cannot be resolved counts as the surface, which can only warn too much.
#[must_use]
pub fn hazards_along(
    track: &[TrackPoint],
    advisories: &[Advisory],
    freezing_ft: impl Fn(&TrackPoint) -> Option<f64>,
) -> Vec<HazardSpan> {
    let ends_ft = track
        .first()
        .map_or(0.0, |p| p.altitude_ft)
        .max(track.last().map_or(0.0, |p| p.altitude_ft) - 1_000.0);
    let mut spans: Vec<HazardSpan> = Vec::new();
    for advisory in advisories {
        let mut open: Option<HazardSpan> = None;
        for point in track {
            let inside = (advisory.from_unix..advisory.to_unix).contains(&point.at_unix)
                && contains(&advisory.outline, point.latitude_deg, point.longitude_deg);
            if !inside {
                spans.extend(open.take());
                continue;
            }
            let floor_ft = match advisory.base {
                AdvisoryBase::Surface => 0.0,
                AdvisoryBase::Feet(feet) => f64::from(feet),
                AdvisoryBase::FreezingLevel => freezing_ft(point).unwrap_or(0.0),
            };
            let ceiling_ft = if advisory.hazard.is_surface_layer() {
                Some(ends_ft + SURFACE_LAYER_FT)
            } else {
                advisory.top_ft.map(f64::from)
            };
            let met = point.altitude_ft >= floor_ft
                && ceiling_ft.is_none_or(|top| point.altitude_ft <= top);
            let span = open.get_or_insert_with(|| HazardSpan {
                name: advisory.name.clone(),
                hazard: advisory.hazard,
                is_sigmet: advisory.is_sigmet,
                start_nm: point.distance_nm,
                end_nm: point.distance_nm,
                floor_ft,
                ceiling_ft,
                on_path: false,
                to_unix: advisory.to_unix,
                text: advisory.text.clone(),
            });
            span.end_nm = point.distance_nm;
            span.floor_ft = span.floor_ft.min(floor_ft);
            span.on_path |= met;
        }
        spans.extend(open.take());
    }
    merge_snapshots(spans)
}

/// Pilot reports near the path, nearest first.
#[must_use]
pub fn reports_near(track: &[TrackPoint], reports: &[PilotReport]) -> Vec<NearbyPilotReport> {
    let mut near: Vec<NearbyPilotReport> = reports
        .iter()
        .filter_map(|report| {
            let (offset_nm, along_nm) = track
                .iter()
                .map(|point| {
                    let metrics = compute_leg_metrics(
                        report.latitude_deg,
                        report.longitude_deg,
                        point.latitude_deg,
                        point.longitude_deg,
                        EARTH_RADIUS_M,
                    );
                    (metrics.distance_nautical_miles(), point.distance_nm)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            (offset_nm <= PIREP_RANGE_NM).then(|| NearbyPilotReport {
                report: report.clone(),
                offset_nm,
                along_nm,
            })
        })
        .collect();
    near.sort_by(|a, b| a.offset_nm.total_cmp(&b.offset_nm));
    near.truncate(MAX_PIREPS);
    near
}

/// Joins the three-hourly snapshots of one G-AIRMET that follow each other along the route.
fn merge_snapshots(mut spans: Vec<HazardSpan>) -> Vec<HazardSpan> {
    spans.sort_by(|a, b| a.start_nm.total_cmp(&b.start_nm));
    let mut merged: Vec<HazardSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        let previous = merged.iter_mut().find(|held| {
            held.name == span.name
                && held.hazard == span.hazard
                && span.start_nm - held.end_nm < 5.0
        });
        match previous {
            Some(held) => {
                held.end_nm = held.end_nm.max(span.end_nm);
                held.floor_ft = held.floor_ft.min(span.floor_ft);
                held.ceiling_ft = held.ceiling_ft.zip(span.ceiling_ft).map(|(a, b)| a.max(b));
                held.on_path |= span.on_path;
                held.to_unix = held.to_unix.max(span.to_unix);
            }
            None => merged.push(span),
        }
    }
    merged
}

/// Ray casting in latitude and longitude. Advisory outlines never reach the antimeridian.
fn contains(outline: &[(f64, f64)], lat_deg: f64, lon_deg: f64) -> bool {
    let Some(mut previous) = outline.last() else {
        return false;
    };
    let mut inside = false;
    for current in outline {
        let ((lat_a, lon_a), (lat_b, lon_b)) = (*current, *previous);
        if (lon_a > lon_deg) != (lon_b > lon_deg)
            && lat_deg < (lat_b - lat_a) * (lon_deg - lon_a) / (lon_b - lon_a) + lat_a
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}
