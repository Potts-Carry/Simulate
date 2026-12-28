//! Where the map draws a place on the globe, for a view that is chosen before it is drawn.

use core::f64::consts::TAU;

use glam::DVec3;
use great_circle::LatLon;
use serde::{Deserialize, Serialize};

use super::{MAX_LATITUDE_DEG, MapView, TILE_POINTS};

/// Heights of the map from the eye to the place it looks at, which gives the renderer's field of
/// view.
const EYE_HEIGHTS: f64 = 1.5;

/// Where the map looks, and how it is turned and leans.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapPose {
    /// Latitude of the place the map looks at in degrees.
    pub latitude_deg: f64,
    /// East-positive longitude of that place in degrees.
    pub longitude_deg: f64,
    /// Zoom with 512-point tiles, at that latitude.
    pub zoom: f64,
    /// True bearing that points up on the screen, in degrees.
    pub bearing_deg: f64,
    /// Lean away from looking straight down, in degrees.
    pub pitch_deg: f64,
}

/// The renderer's eye over a globe of radius 1.
#[derive(Clone, Copy, Debug)]
pub(super) struct Eye {
    looks_at: DVec3,
    right: DVec3,
    up: DVec3,
    /// From the place it looks at to the eye.
    back: DVec3,
    /// Radius of the globe in points.
    radius: f64,
    /// From the eye to the place it looks at, in points.
    distance: f64,
}

impl Eye {
    /// The eye that shows `pose` on a map `height` points high.
    pub(super) fn of(pose: &MapPose, height: f64) -> Self {
        let level = Self::north_up(
            LatLon::new(pose.latitude_deg, pose.longitude_deg),
            globe_radius(pose.zoom, pose.latitude_deg),
            height,
        );
        let (sin, cos) = pose.bearing_deg.to_radians().sin_cos();
        let right = level.right * cos - level.up * sin;
        let ahead = level.up * cos + level.right * sin;
        let (sin, cos) = pose.pitch_deg.to_radians().sin_cos();
        Self {
            right,
            up: ahead * cos + level.looks_at * sin,
            back: level.looks_at * cos - ahead * sin,
            ..level
        }
    }

    /// The eye straight above a place, with north up, over a globe of `radius` points.
    pub(super) fn north_up(place: LatLon, radius: f64, height: f64) -> Self {
        let looks_at = place.unit_vector();
        let (sin, cos) = place.lon_deg.to_radians().sin_cos();
        let right = DVec3::new(-sin, cos, 0.0);
        Self {
            looks_at,
            right,
            up: looks_at.cross(right),
            back: looks_at,
            radius,
            distance: height * EYE_HEIGHTS,
        }
    }

    pub(super) fn radius(&self) -> f64 {
        self.radius
    }

    /// Points right of and above the place it looks at. `None` for a place behind the edge of the
    /// globe, or so close to it that the ground there is seen at an angle whose sine is less than
    /// `flattest`.
    pub(super) fn sees(&self, place: DVec3, flattest: f64) -> Option<[f64; 2]> {
        let eye = self.looks_at + self.back * (self.distance / self.radius);
        let to_eye = eye - place;
        let is_in_sight = to_eye.dot(place) >= to_eye.length() * flattest;
        if !is_in_sight {
            return None;
        }
        let from_middle = (place - self.looks_at) * self.radius;
        let depth = self.distance - from_middle.dot(self.back);
        let size = self.distance / depth;
        Some([
            from_middle.dot(self.right) * size,
            from_middle.dot(self.up) * size,
        ])
    }

    /// The place that it sees near its middle, `right` and `above` of it in points.
    pub(super) fn place_near_middle(&self, [right, above]: [f64; 2]) -> LatLon {
        LatLon::from_unit_vector(
            self.looks_at + (self.right * right + self.up * above) / self.radius,
        )
    }
}

/// Radius in points of a globe that is shown at `zoom` from above `latitude_deg`.
pub(super) fn globe_radius(zoom: f64, latitude_deg: f64) -> f64 {
    TILE_POINTS * zoom.exp2() / TAU / parallel(latitude_deg)
}

/// The view from above `place` of a globe of `radius` points.
pub(super) fn view_of_globe(place: LatLon, radius: f64) -> MapView {
    MapView {
        latitude_deg: place.lat_deg,
        longitude_deg: place.lon_deg,
        zoom: (radius * TAU * parallel(place.lat_deg) / TILE_POINTS).log2(),
    }
}

/// Size of a parallel against the equator. The zoom is that of the flat map, which ends before the
/// pole, and stays the same from there on.
fn parallel(latitude_deg: f64) -> f64 {
    latitude_deg
        .clamp(-MAX_LATITUDE_DEG, MAX_LATITUDE_DEG)
        .to_radians()
        .cos()
}
