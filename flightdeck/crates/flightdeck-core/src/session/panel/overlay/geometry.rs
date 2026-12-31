//! WGS-84 surface samples for ground-clamped map tracks.
use flightdeck_ownship::RouteWaypoint;
use geographiclib_rs::{DirectGeodesic, Geodesic};
use navigate_contract::{CourseReference, HoldGeometry, HoldLegLength, TurnDirection};
use navigate_route::{HoldEntry, hold_entry};
use serde::Serialize;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Serialize)]
pub(super) struct Point {
    lat: f64,
    lon: f64,
}

impl Point {
    pub(super) fn at(fix: &RouteWaypoint) -> Self {
        Self {
            lat: fix.latitude_deg,
            lon: fix.longitude_deg,
        }
    }
    fn offset(self, g: &Geodesic, azimuth: f64, meters: f64) -> Self {
        let (lat, lon): (f64, f64) = g.direct(self.lat, self.lon, azimuth, meters);
        Self { lat, lon }
    }
}

#[derive(Serialize)]
pub(super) struct Course {
    inbound: Vec<Point>,
    outbound: Vec<Point>,
}

pub(super) fn course(origin: Point, azimuth: f64, extent_nm: f64) -> Course {
    let earth = Geodesic::wgs84();
    let ray = |bearing, nm: f64| {
        let count = (nm / 2.).ceil() as u32;
        (0..=count)
            .map(|i| {
                origin.offset(
                    &earth,
                    bearing,
                    1852. * nm * f64::from(i) / f64::from(count),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut inbound = ray(azimuth + 180., extent_nm);
    inbound.reverse();
    Course {
        inbound,
        outbound: ray(azimuth, 40.),
    }
}

pub(super) fn track(fix: Point, course: f64, tenths: u8, knots: f64) -> Vec<Point> {
    let hold = HoldGeometry::new(
        course.to_radians(),
        CourseReference::True,
        TurnDirection::Right,
        HoldLegLength::Time {
            seconds: f64::from(tenths) * 6.,
        },
    );
    let HoldLegLength::Time { seconds } = hold.leg else {
        return Vec::new();
    };
    let speed = knots * 1852. / 3600.;
    let leg = speed * seconds;
    let radius = speed / (3_f64.to_radians());
    let earth = Geodesic::wgs84();
    // Local along/right offsets. Two standard-rate half circles joined by
    // equal timed straights. Wind and bank limits are unknown.
    let sample = |along: f64, right: f64| {
        fix.offset(
            &earth,
            course + right.atan2(along).to_degrees(),
            along.hypot(right),
        )
    };
    let mut points = vec![fix];
    for i in 1..=24 {
        let (sin, cos) = (PI * f64::from(i) / 24.).sin_cos();
        points.push(sample(radius * sin, radius * (1. - cos)));
    }
    for i in 0..=24 {
        let (sin, cos) = (PI * f64::from(i) / 24.).sin_cos();
        points.push(sample(-leg - radius * sin, radius * (1. + cos)));
    }
    points.push(fix);
    points
}

/// Evaluate both sides in stable clockwise order. Once paired, require
/// one extra degree of clearance before reverting to a single suggestion.
#[derive(Default)]
pub(super) struct Entry {
    paired: bool,
    last: Option<(f64, Option<f64>, f64, &'static str)>,
    #[cfg(test)]
    pub(super) evaluations: u32,
}

impl Entry {
    pub(super) fn update(
        &mut self,
        inbound: f64,
        alternate: Option<f64>,
        track: f64,
    ) -> &'static str {
        if let Some((old, other, heading, label)) = self.last
            && (old, other, heading) == (inbound, alternate, track)
        {
            return label;
        }
        #[cfg(test)]
        {
            self.evaluations = self.evaluations.wrapping_add(1);
        }
        let margin = if self.paired { 6.000_001 } else { 5.000_001 };
        let sector = |course: f64, az: f64| match hold_entry(
            course.to_radians(),
            TurnDirection::Right,
            az.rem_euclid(360.).to_radians(),
        ) {
            HoldEntry::Direct => 1_u8,
            HoldEntry::Teardrop => 2,
            HoldEntry::Parallel => 4,
        };
        let mut entries = 0_u8;
        self.paired = false;
        for course in [Some(inbound), alternate].into_iter().flatten() {
            let a = sector(course, track - margin);
            let b = sector(course, track + margin);
            self.paired |= a != b;
            entries |= a | b;
        }
        let label = match entries {
            1 => "Direct",
            2 => "Teardrop",
            4 => "Parallel",
            3 => "Direct / Teardrop",
            5 => "Parallel / Direct",
            6 => "Teardrop / Parallel",
            _ => "Direct / Teardrop / Parallel",
        };
        self.last = Some((inbound, alternate, track, label));
        label
    }
}
