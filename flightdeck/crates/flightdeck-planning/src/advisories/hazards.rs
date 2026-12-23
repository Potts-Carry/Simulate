//! Advisories along the corridor, with the shape each has from the side.

use serde::{Deserialize, Serialize};

use super::limits::words;
use super::{Advisory, AdvisoryTop, Hazard, contains};
use crate::corridor::{Abeam, Lane};
use crate::navlog::TrackPoint;
use crate::profile::GroundUnder;
use crate::silhouette::{Ground, Silhouette, Slab, Stop};

/// Top drawn for an advisory that has no upper limit, in feet.
const OPEN_TOP_FT: f64 = 60_000.0;
/// Areas of one advisory closer together than this are one area.
const JOIN_NM: f64 = 5.0;

/// Stretch of the route where an advisory is over, under or beside it while it is valid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HazardSpan {
    /// Issued name.
    pub name: String,
    /// Hazard.
    pub hazard: Hazard,
    /// True for a SIGMET.
    pub is_sigmet: bool,
    /// Distance from departure at entry in nautical miles, of the whole corridor when the path
    /// does not cross it.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles, likewise.
    pub end_nm: f64,
    /// Base in feet MSL, zero for the surface; the freezing level is resolved along the route.
    pub floor_ft: f64,
    /// Top in feet MSL, when known.
    pub ceiling_ft: Option<f64>,
    /// Both limits in words, with the reference they are published in.
    pub limits: String,
    /// True when the planned altitude is inside the advisory somewhere on the stretch. A hazard at
    /// the surface is met by taking off or landing in it.
    pub on_path: bool,
    /// Where it lies when the path does not cross its boundary.
    pub abeam: Option<Abeam>,
    /// End of validity in Unix seconds.
    pub to_unix: i64,
    /// Reason or full text, as issued.
    pub text: Option<String>,
    /// Its shape, which is never below the ground and empty for a hazard at the surface.
    pub shape: Silhouette,
}

/// One lane inside one advisory.
struct Stretch<'a> {
    advisory: &'a Advisory,
    offset_nm: f64,
    is_met: bool,
    stops: Vec<Stop>,
}

/// Stretches of the corridor inside each advisory, in order of entry.
///
/// `freezing_ft` gives the freezing level at a point of the path, for advisories based on it.
#[must_use]
pub fn hazards_along(
    track: &[TrackPoint],
    lanes: &[Lane],
    advisories: &[Advisory],
    ground: &Ground<'_>,
    freezing_ft: impl Fn(&TrackPoint) -> Option<f64>,
) -> Vec<HazardSpan> {
    let freezing_ft: Vec<Option<f64>> = track.iter().map(freezing_ft).collect();
    let mut stretches: Vec<Stretch<'_>> = lanes
        .iter()
        .filter(|lane| !lane.is_restrictions_only)
        .flat_map(|lane| advisories.iter().map(move |advisory| (lane, advisory)))
        .flat_map(|(lane, advisory)| inside(track, lane, advisory, ground, &freezing_ft))
        .collect();
    stretches.sort_by(|a, b| a.start_nm().total_cmp(&b.start_nm()));
    let mut areas: Vec<Vec<Stretch<'_>>> = Vec::new();
    for stretch in stretches {
        match areas.iter_mut().find(|area| stretch.continues(area)) {
            Some(area) => area.push(stretch),
            None => areas.push(vec![stretch]),
        }
    }
    let mut spans: Vec<HazardSpan> = areas
        .iter()
        .filter_map(|area| HazardSpan::new(area, ground))
        .collect();
    spans.sort_by(|a, b| a.start_nm.total_cmp(&b.start_nm));
    spans
}

fn inside<'a>(
    track: &[TrackPoint],
    lane: &Lane,
    advisory: &'a Advisory,
    ground: &Ground<'_>,
    freezing_ft: &[Option<f64>],
) -> Vec<Stretch<'a>> {
    let mut found: Vec<Stretch<'a>> = Vec::new();
    let mut was_inside = false;
    let ends_nm = [track.first(), track.last()].map(|end| end.map(|point| point.distance_nm));
    for ((point, sample), freezing_ft) in track.iter().zip(&lane.samples).zip(freezing_ft) {
        let is_inside = (advisory.from_unix..advisory.to_unix).contains(&point.at_unix)
            && contains(&advisory.outline, sample.lat_deg, sample.lon_deg);
        if is_inside {
            if !was_inside {
                found.push(Stretch {
                    advisory,
                    offset_nm: lane.offset_nm,
                    is_met: false,
                    stops: Vec::new(),
                });
            }
            let stop = limits(advisory, point, ground, *freezing_ft);
            if let Some(stretch) = found.last_mut() {
                let is_reached = if advisory.hazard.layer_ft() == Some(0.0) {
                    ends_nm.contains(&Some(point.distance_nm))
                } else {
                    (stop.floor_ft..=stop.ceiling_ft).contains(&point.altitude_ft)
                };
                stretch.is_met |= lane.offset_nm == 0.0 && is_reached;
                stretch.stops.push(stop);
            }
        }
        was_inside = is_inside;
    }
    found
}

fn limits(
    advisory: &Advisory,
    point: &TrackPoint,
    ground: &Ground<'_>,
    freezing_ft: Option<f64>,
) -> Stop {
    let ceiling_ft = match (advisory.hazard.layer_ft(), advisory.top) {
        (Some(height_ft), _) => {
            ground.elevation_ft(point.distance_nm, GroundUnder::Path) + height_ft
        }
        (None, AdvisoryTop::Feet(feet)) => f64::from(feet),
        (None, AdvisoryTop::Above(_) | AdvisoryTop::Unpublished) => OPEN_TOP_FT,
    };
    Stop {
        distance_nm: point.distance_nm,
        floor_ft: advisory.base.resolved_ft(freezing_ft),
        ceiling_ft,
    }
}

impl Stretch<'_> {
    fn start_nm(&self) -> f64 {
        self.stops.first().map_or(0.0, |stop| stop.distance_nm)
    }

    fn end_nm(&self) -> f64 {
        self.stops.last().map_or(0.0, |stop| stop.distance_nm)
    }

    /// True when it belongs to an area found so far: the same lane neighbours, or the next
    /// three-hourly snapshot of the same G-AIRMET.
    fn continues(&self, area: &[Self]) -> bool {
        area.iter().any(|held| {
            held.advisory.name == self.advisory.name
                && held.advisory.hazard == self.advisory.hazard
                && self.start_nm() - held.end_nm() < JOIN_NM
        })
    }

    fn slab(&self, ground: &Ground<'_>) -> Slab {
        Slab::above_ground(self.stops.iter().copied(), ground)
    }
}

impl HazardSpan {
    fn new(area: &[Stretch<'_>], ground: &Ground<'_>) -> Option<Self> {
        let nearest = area
            .iter()
            .map(|stretch| stretch.offset_nm)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))?;
        let closest = || area.iter().filter(|s| s.offset_nm == nearest);
        let stops = || closest().flat_map(|stretch| &stretch.stops);
        // The nearest point of an area beside the path is no stretch of the route.
        let extent = || {
            area.iter()
                .filter(|s| nearest != 0.0 || s.offset_nm == nearest)
        };
        let advisory = closest().next()?.advisory;
        let top = closest()
            .map(|stretch| stretch.advisory.top)
            .max_by_key(|top| top.rank())?;
        let floor_ft = stops().map(|stop| stop.floor_ft).fold(f64::MAX, f64::min);
        let ceiling_ft = match advisory.hazard.layer_ft() {
            Some(_) => Some(stops().map(|stop| stop.ceiling_ft).fold(0.0, f64::max)),
            None => top.feet().map(f64::from),
        };
        let slabs: Vec<(f64, Slab)> = area
            .iter()
            .map(|stretch| (stretch.offset_nm, stretch.slab(ground)))
            .collect();
        Some(Self {
            name: advisory.name.clone(),
            hazard: advisory.hazard,
            is_sigmet: advisory.is_sigmet,
            start_nm: extent().map(Stretch::start_nm).fold(f64::MAX, f64::min),
            end_nm: extent().map(Stretch::end_nm).fold(0.0, f64::max),
            floor_ft,
            ceiling_ft,
            limits: words(advisory.hazard, advisory.base, floor_ft, top),
            on_path: area.iter().any(|stretch| stretch.is_met),
            abeam: Abeam::from_offset(nearest),
            to_unix: closest().map(|s| s.advisory.to_unix).max()?,
            text: advisory.text.clone(),
            shape: Silhouette::new(&slabs),
        })
    }
}
