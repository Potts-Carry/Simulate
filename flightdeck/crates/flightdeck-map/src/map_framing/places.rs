//! Shows several places at once.

use serde::{Deserialize, Serialize};

use super::{MapView, TILE_POINTS, looking_at, on_world};

/// Part of the free map that the places fill, which leaves room for their names.
const FILL: f64 = 0.7;
/// Closer than this a single airport fills the map and nothing around it is seen.
const CLOSEST: f64 = 11.0;
const FARTHEST: f64 = 1.5;
/// Part of the free map in which a place counts as in view. Beyond it the edge of the screen and
/// the controls there cover names.
const IN_VIEW: f64 = 0.9;
/// Zoomed out from the best view by more than this, the places are too small to read.
const READABLE_ZOOMS: f64 = 2.0;
/// Two places closer than this part of the world stand on one spot at every zoom.
const ONE_SPOT: f64 = 1e-9;

/// Places to show, and the map to show them on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacesFraming {
    /// The places as latitude and east-positive longitude in degrees.
    pub places: Vec<[f64; 2]>,
    /// Width of the map in points.
    pub width_points: f64,
    /// Height of the map in points.
    pub height_points: f64,
    /// Points at the top of the map that controls cover.
    #[serde(default)]
    pub covered_top_points: f64,
    /// Points at the bottom of the map that a sheet covers.
    #[serde(default)]
    pub covered_bottom_points: f64,
    /// True bearing that points up on the screen, in degrees.
    #[serde(default)]
    pub map_bearing_deg: f64,
    /// Where the map looks now. The view stays when it shows the places well enough.
    #[serde(default)]
    pub now: Option<MapView>,
}

impl PlacesFraming {
    /// Points from the middle of the map up to the middle of its free part.
    fn free_middle_above_middle(&self) -> f64 {
        (self.covered_bottom_points - self.covered_top_points) / 2.0
    }
}

/// The view that shows all the places in the free part of the map, or `None` when the map can stay
/// where it is, there is nothing to show, or no free map to show it on.
#[must_use]
pub fn frame_places(framing: &PlacesFraming) -> Option<MapView> {
    let free_height =
        framing.height_points - framing.covered_top_points - framing.covered_bottom_points;
    let is_usable = framing.width_points > 0.0
        && free_height > 0.0
        && framing.map_bearing_deg.is_finite()
        && framing
            .places
            .iter()
            .flatten()
            .all(|value| value.is_finite());
    if !is_usable {
        return None;
    }
    let turn = framing.map_bearing_deg.to_radians().sin_cos();
    let around = framing.places.first()?;
    let bounds = Bounds::of(&framing.places, around[1], turn)?;

    let scale = (framing.width_points * FILL / bounds.width().max(ONE_SPOT))
        .min(free_height * FILL / bounds.height().max(ONE_SPOT));
    let zoom = (scale / TILE_POINTS).log2().clamp(FARTHEST, CLOSEST);

    if let Some(now) = framing.now
        && now.zoom >= zoom - READABLE_ZOOMS
        && shows(framing, &now, free_height, turn)
    {
        return None;
    }
    let size = TILE_POINTS * zoom.exp2();
    let right = (bounds.left + bounds.right) / 2.0;
    let down = (bounds.top + bounds.bottom) / 2.0 + framing.free_middle_above_middle() / size;
    let (sin, cos) = turn;
    Some(looking_at(
        right * cos - down * sin,
        right * sin + down * cos,
        zoom,
    ))
}

/// Whether every place is in the free part of the map as it is now.
fn shows(framing: &PlacesFraming, now: &MapView, free_height: f64, turn: (f64, f64)) -> bool {
    let size = TILE_POINTS * now.zoom.exp2();
    let middle = [now.latitude_deg, now.longitude_deg];
    let (Some(places), Some(middle)) = (
        Bounds::of(&framing.places, now.longitude_deg, turn),
        Bounds::of(&[middle], now.longitude_deg, turn),
    ) else {
        return false;
    };
    let free_middle = middle.top - framing.free_middle_above_middle() / size;
    let half_width = framing.width_points * IN_VIEW / 2.0 / size;
    let half_height = free_height * IN_VIEW / 2.0 / size;
    places.left >= middle.left - half_width
        && places.right <= middle.left + half_width
        && places.top >= free_middle - half_height
        && places.bottom <= free_middle + half_height
}

/// The box around some places on the flat world, turned the way the screen is.
struct Bounds {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl Bounds {
    /// `None` without places. Longitudes run the short way from `around_deg`, so that places on both
    /// sides of 180° stay together.
    fn of(places: &[[f64; 2]], around_deg: f64, (sin, cos): (f64, f64)) -> Option<Self> {
        places
            .iter()
            .map(|&[latitude_deg, longitude_deg]| {
                let east = (longitude_deg - around_deg + 180.0).rem_euclid(360.0) - 180.0;
                let (x, y) = on_world(latitude_deg, around_deg + east);
                let (right, down) = (x * cos + y * sin, y * cos - x * sin);
                Self {
                    left: right,
                    right,
                    top: down,
                    bottom: down,
                }
            })
            .reduce(|a, b| Self {
                left: a.left.min(b.left),
                right: a.right.max(b.right),
                top: a.top.min(b.top),
                bottom: a.bottom.max(b.bottom),
            })
    }

    fn width(&self) -> f64 {
        self.right - self.left
    }

    fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

#[cfg(test)]
mod tests;
