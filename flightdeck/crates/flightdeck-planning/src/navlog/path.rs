//! The route as short great-circle steps.

use flightdeck_map::flight_plan::great_circle_samples;

use super::{
    EARTH_RADIUS_M, FlightPhase, NavLogInput, RouteFix, TrackPoint, distance_and_course,
    solve_wind_triangle,
};
use crate::aloft::{AloftPoint, AloftSeries, SampleAltitude};
use crate::error::NavLogError;

/// Longest step in nautical miles. Climb and descent of a light aircraft change altitude by a few
/// hundred feet over it, well inside the spacing of the forecast levels.
const STEP_NM: f64 = 1.0;
/// Steps per leg, which caps the work on ocean-length legs.
const MAX_STEPS_PER_LEG: usize = 512;

/// One step before the wind is known.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) leg: usize,
    pub(super) start_nm: f64,
    pub(super) length_nm: f64,
    pub(super) lat_deg: f64,
    pub(super) lon_deg: f64,
    pub(super) course_true_deg: f64,
}

impl Step {
    pub(super) fn track_point(
        &self,
        distance_nm: f64,
        altitude_ft: f64,
        at_unix: i64,
        phase: FlightPhase,
    ) -> TrackPoint {
        TrackPoint {
            distance_nm,
            latitude_deg: self.lat_deg,
            longitude_deg: self.lon_deg,
            altitude_ft,
            course_true_deg: self.course_true_deg,
            at_unix,
            phase,
        }
    }

    pub(super) fn air(
        &self,
        winds: &AloftSeries,
        altitude_ft: f64,
        at_unix: i64,
    ) -> Option<AloftPoint> {
        winds.sample(
            self.lat_deg,
            self.lon_deg,
            SampleAltitude::as_flown(altitude_ft),
            at_unix,
        )
    }

    pub(super) fn speed(
        &self,
        input: &NavLogInput,
        tas: f64,
        air: Option<&AloftPoint>,
    ) -> Result<(f64, f64), NavLogError> {
        let Some(air) = air else {
            return Ok((tas, 0.0));
        };
        solve_wind_triangle(self.course_true_deg, tas, air.east_kt, air.north_kt)
            .map(|triangle| (triangle.groundspeed_kt, triangle.headwind_kt))
            .ok_or_else(|| NavLogError::NoHeadway {
                near: input
                    .fixes
                    .get(self.leg.saturating_add(1))
                    .map(|fix| fix.ident.clone())
                    .unwrap_or_default(),
                wind_kt: air.speed_kt(),
                tas_kt: tas,
            })
    }
}

/// Splits every leg into great-circle steps, sampled at the middle of each step.
pub(super) fn route_steps(fixes: &[RouteFix]) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut start_nm = 0.0;
    for (leg, pair) in fixes.windows(2).enumerate() {
        let [from, to] = pair else { continue };
        let points = great_circle_samples(
            from.latitude_deg,
            from.longitude_deg,
            to.latitude_deg,
            to.longitude_deg,
            EARTH_RADIUS_M,
            STEP_NM,
            1,
            MAX_STEPS_PER_LEG,
        );
        for ends in points.windows(2) {
            let [[lat0, lon0], [lat1, lon1]] = ends else {
                continue;
            };
            let a = coordinate(*lat0, *lon0);
            let b = coordinate(*lat1, *lon1);
            let (length_nm, course_true_deg) = distance_and_course(&a, &b);
            if length_nm <= 0.0 {
                continue;
            }
            let mid = midpoint(&a, &b);
            steps.push(Step {
                leg,
                start_nm,
                length_nm,
                lat_deg: mid.latitude_deg,
                lon_deg: mid.longitude_deg,
                course_true_deg,
            });
            start_nm += length_nm;
        }
    }
    steps
}

/// Distance at which `step` ends its leg, when it is the last one of it.
pub(super) fn steps_end_leg(steps: &[Step], step: &Step) -> Option<f64> {
    let last = steps.iter().rev().find(|other| other.leg == step.leg)?;
    (last.start_nm == step.start_nm).then_some(step.start_nm + step.length_nm)
}

const fn coordinate(latitude_deg: f64, longitude_deg: f64) -> RouteFix {
    RouteFix {
        ident: String::new(),
        latitude_deg,
        longitude_deg,
    }
}

pub(super) fn midpoint(from: &RouteFix, to: &RouteFix) -> RouteFix {
    let points = great_circle_samples(
        from.latitude_deg,
        from.longitude_deg,
        to.latitude_deg,
        to.longitude_deg,
        EARTH_RADIUS_M,
        f64::MAX,
        2,
        2,
    );
    points
        .get(1)
        .map_or_else(|| from.clone(), |[lat, lon]| coordinate(*lat, *lon))
}
