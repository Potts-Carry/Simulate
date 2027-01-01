//! How far an area reaches, and whether a published box or a map tile lies within it.

use great_circle::{Arc, LatLon, METRES_PER_NM, Sphere};
use serde::{Deserialize, Serialize};

use super::{ROUTE_AIRPORT_NM, ROUTE_SIDE_NM};

/// Distance between the discs that stand for the corridor of a route, nautical miles.
const STEP_NM: f64 = 5.0;

/// A rectangle of longitude and latitude, degrees. Its west edge lies east of its east edge when
/// it crosses the antimeridian.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 4]", into = "[f64; 4]")]
pub struct AreaBox {
    /// Western edge.
    pub west: f64,
    /// Southern edge.
    pub south: f64,
    /// Eastern edge.
    pub east: f64,
    /// Northern edge.
    pub north: f64,
}

impl From<[f64; 4]> for AreaBox {
    fn from([west, south, east, north]: [f64; 4]) -> Self {
        Self {
            west,
            south,
            east,
            north,
        }
    }
}

impl From<AreaBox> for [f64; 4] {
    fn from(area: AreaBox) -> Self {
        [area.west, area.south, area.east, area.north]
    }
}

impl AreaBox {
    /// Whether the corners say where something is: finite, and south of its own north.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        self.west.is_finite()
            && self.east.is_finite()
            && self.south < self.north
            && self.west != self.east
    }

    /// Whether the two boxes share more than an edge.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.south < other.north
            && other.south < self.north
            && ((other.west - self.west).rem_euclid(360.0) < self.width()
                || (self.west - other.west).rem_euclid(360.0) < other.width())
    }

    fn width(&self) -> f64 {
        let width = (self.east - self.west).rem_euclid(360.0);
        if width == 0.0 { 360.0 } else { width }
    }

    /// Angle between the centre of the earth and the nearest place of the box, radians.
    fn angle_to(&self, place: LatLon) -> f64 {
        if (place.lon_deg - self.west).rem_euclid(360.0) <= self.width() {
            let outside = (self.south - place.lat_deg).max(place.lat_deg - self.north);
            return outside.max(0.0).to_radians();
        }
        // Seen from beside the box the nearest place lies on one of its meridians.
        [self.west, self.east]
            .map(|lon| {
                Arc::between(LatLon::new(self.south, lon), LatLon::new(self.north, lon))
                    .nearest(place)
                    .away_rad
            })
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    }
}

#[derive(Clone, Copy, Debug)]
struct Disc {
    centre: LatLon,
    radius_rad: f64,
}

/// Everything an area covers, as discs and boxes.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    discs: Vec<Disc>,
    boxes: Vec<AreaBox>,
}

impl Reach {
    /// The boxes of a named area.
    #[must_use]
    pub fn of_boxes(boxes: &[AreaBox]) -> Self {
        Self {
            discs: Vec::new(),
            boxes: boxes.iter().copied().filter(AreaBox::is_usable).collect(),
        }
    }

    /// The surroundings of a place.
    #[must_use]
    pub fn around(centre: LatLon, radius_nm: f64) -> Self {
        let mut reach = Self::default();
        reach.add_disc(centre, radius_nm);
        reach
    }

    /// The corridor of a route flown over `places`, wider around each of `airports`.
    #[must_use]
    pub fn along(places: &[LatLon], airports: &[LatLon]) -> Self {
        let mut reach = Self::default();
        // The discs overlap; between two of them the edge falls back by less than this adds.
        let side_nm = ROUTE_SIDE_NM.hypot(STEP_NM / 2.0);
        for (from, to) in places.iter().zip(places.iter().skip(1)) {
            let leg = Arc::between(*from, *to);
            let steps = (Sphere::EARTH.nautical_miles(leg.length_rad()) / STEP_NM)
                .ceil()
                .clamp(1.0, 5_000.0);
            let step_rad = leg.length_rad() / steps;
            let mut along_rad = 0.0;
            for _ in
                std::iter::successors(Some(0.0), |step| (step + 1.0 < steps).then_some(step + 1.0))
            {
                reach.add_disc(leg.at(along_rad), side_nm);
                along_rad += step_rad;
            }
        }
        if let Some(last) = places.last() {
            reach.add_disc(*last, side_nm);
        }
        for airport in airports {
            reach.add_disc(*airport, ROUTE_AIRPORT_NM);
        }
        reach
    }

    /// Covers what `other` covers as well.
    pub fn join(&mut self, other: Self) {
        self.discs.extend(other.discs);
        self.boxes.extend(other.boxes);
    }

    /// Whether nothing is covered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.discs.is_empty() && self.boxes.is_empty()
    }

    /// Whether any place of `area` is covered.
    #[must_use]
    pub fn touches(&self, area: &AreaBox) -> bool {
        self.boxes.iter().any(|own| own.overlaps(area))
            || self
                .discs
                .iter()
                .any(|disc| area.angle_to(disc.centre) <= disc.radius_rad)
    }

    fn add_disc(&mut self, centre: LatLon, radius_nm: f64) {
        if centre.lat_deg.is_finite() && centre.lon_deg.is_finite() && radius_nm > 0.0 {
            self.discs.push(Disc {
                centre,
                radius_rad: Sphere::EARTH.angle_rad(radius_nm * METRES_PER_NM),
            });
        }
    }
}
