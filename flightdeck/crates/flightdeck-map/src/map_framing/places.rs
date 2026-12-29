//! Shows several places at once.

use core::f64::consts::FRAC_PI_2;

use glam::DVec3;
use great_circle::{Arc, LatLon};
use serde::{Deserialize, Serialize};

use super::MapView;
use super::globe::{Eye, MapPose, globe_radius, view_of_globe};

/// Part of the free map that the places fill, which leaves room for their names.
const FILL: f64 = 0.7;
/// Closer than this a single airport fills the map and nothing around it is seen.
const CLOSEST: f64 = 11.0;
/// Part of the free map in which a place counts as in view. Beyond it the edge of the screen and
/// the controls there cover names.
const IN_VIEW: f64 = 0.9;
/// Zoomed out from the best view by more than this, the places are too small to read.
const READABLE_ZOOMS: f64 = 2.0;
/// Sine of the angle to the ground at which it is seen near the edge of the globe, at which one leg
/// can be made out. Flatter than this, it runs along the edge.
const SEEN: f64 = 0.05;
/// The same for several legs, whose places lie on top of each other near the edge.
const TOLD_APART: f64 = 0.15;
/// North is up on the map, and at a pole there is none.
const FARTHEST_NORTH_DEG: f64 = 89.999;
/// A leg is drawn along its great circle, which can leave the box around its ends. It is looked at
/// in steps of this many radians.
const LEG_STEP_RAD: f64 = 0.05;
/// Rounds in which the best view is found. The first few bring it to within a point.
const ROUNDS: usize = 60;
/// Rounds in which the middle of the places is found. What is left is made good afterwards.
const MIDDLE_ROUNDS: u32 = 100;

/// Places to show, and the map to show them on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacesFraming {
    /// The places as latitude and east-positive longitude in degrees, in the order they are flown.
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
    /// Points at the left of the map that a panel covers.
    #[serde(default)]
    pub covered_left_points: f64,
    /// Points at the right of the map that a panel covers.
    #[serde(default)]
    pub covered_right_points: f64,
    /// Where the map looks now. The view stays when it shows the places well enough.
    #[serde(default)]
    pub now: Option<MapPose>,
}

/// Places close enough together that the way between them is seen where they are.
struct Way {
    along: Vec<DVec3>,
    /// Sine of the flattest angle at which it may be seen.
    flattest: f64,
}

/// The free part of the map. The map looks at its place in the middle of it, so that the globe has
/// the same room on all sides.
#[derive(Clone, Copy, Debug)]
struct Free {
    half_width: f64,
    half_height: f64,
    map_height: f64,
}

impl Free {
    fn of(framing: &PlacesFraming) -> Option<Self> {
        let covered_height = framing.covered_top_points + framing.covered_bottom_points;
        let covered_width = framing.covered_left_points + framing.covered_right_points;
        let height = framing.height_points - covered_height;
        let width = framing.width_points - covered_width;
        let is_usable = width > 0.0 && height > 0.0;
        is_usable.then_some(Self {
            half_width: width / 2.0,
            half_height: height / 2.0,
            map_height: framing.height_points,
        })
    }

    /// How much of the free part `way` takes up: 1 when it reaches its edge. `None` when some of it
    /// is out of sight.
    fn taken(&self, eye: &Eye, way: &Way) -> Option<Taken> {
        let mut taken = Taken {
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            bottom: f64::INFINITY,
            top: f64::NEG_INFINITY,
        };
        for place in &way.along {
            let [right, above] = eye.sees(*place, way.flattest)?;
            let (x, y) = (right / self.half_width, above / self.half_height);
            taken.left = taken.left.min(x);
            taken.right = taken.right.max(x);
            taken.bottom = taken.bottom.min(y);
            taken.top = taken.top.max(y);
        }
        Some(taken)
    }

    /// The best view of `way` with north up, or `None` when it does not fit on one side of the
    /// globe.
    ///
    /// The whole globe fills the free part at least. A smaller one would show a little more of its
    /// edge, where nothing can be read.
    fn best_view(&self, way: &Way) -> Option<(MapView, f64)> {
        let middle = short_of_pole(LatLon::from_unit_vector(middle_of(&way.along)?));
        let whole_globe = self.half_width.min(self.half_height) * FILL;
        let mut place = middle;
        let mut radius = whole_globe;
        for _ in 0..ROUNDS {
            let eye = Eye::north_up(place, radius, self.map_height);
            let Some(taken) = self.taken(&eye, way) else {
                // From farther away, and from above its middle, more of the way is in sight.
                if radius <= whole_globe {
                    place = middle;
                }
                radius = (radius * 0.8).max(whole_globe);
                continue;
            };
            let off_middle = [
                f64::midpoint(taken.left, taken.right) * self.half_width,
                f64::midpoint(taken.bottom, taken.top) * self.half_height,
            ];
            place = short_of_pole(eye.place_near_middle(off_middle));
            radius = (radius * (FILL / taken.half()).clamp(0.25, 4.0))
                .max(whole_globe)
                .min(globe_radius(CLOSEST, place.lat_deg));
        }
        let eye = Eye::north_up(place, radius, self.map_height);
        let fits = self.taken(&eye, way)?.reaches() <= IN_VIEW;
        fits.then(|| (view_of_globe(place, radius), radius))
    }
}

/// The box around some places, in half sizes of the free part from its middle.
#[derive(Clone, Copy, Debug)]
struct Taken {
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
}

impl Taken {
    /// The larger half size of the box. Never zero, so that one place alone has a zoom.
    fn half(&self) -> f64 {
        (self.right - self.left)
            .max(self.top - self.bottom)
            .max(1e-9)
            / 2.0
    }

    /// How far from the middle of the free part the box reaches.
    fn reaches(&self) -> f64 {
        [-self.left, self.right, -self.bottom, self.top]
            .into_iter()
            .fold(0.0, f64::max)
    }
}

/// The view that shows the places in the free part of the map, flat and with north up, or `None`
/// when the map can stay as it is, there is nothing to show, or no free map to show it on.
///
/// Places that are not all on one side of the globe cannot be shown together. Then the last of them
/// are, as many as fit, because a route grows at its end. Of a last leg that is too long itself, its
/// end is shown.
#[must_use]
pub fn frame_places(framing: &PlacesFraming) -> Option<MapView> {
    let free = Free::of(framing)?;
    let is_place = |[lat, lon]: &[f64; 2]| lat.is_finite() && lon.is_finite();
    if framing.places.is_empty() || !framing.places.iter().all(is_place) {
        return None;
    }
    let places: Vec<LatLon> = framing
        .places
        .iter()
        .map(|&[lat, lon]| LatLon::new(lat, lon))
        .collect();
    let legs = (0..places.len().saturating_sub(1))
        .filter_map(|first| places.get(first..))
        .map(along_legs);
    let (shown, (best, radius)) = legs.chain([end_of_route(&places)]).find_map(|shown| {
        let view = free.best_view(&shown)?;
        Some((shown, view))
    })?;
    if let Some(now) = &framing.now {
        let eye = Eye::of(now, free.map_height);
        let is_readable = eye.radius() * READABLE_ZOOMS.exp2() >= radius;
        let taken = free.taken(&eye, &shown);
        if is_readable && taken.is_some_and(|taken| taken.reaches() <= IN_VIEW) {
            return None;
        }
    }
    Some(best)
}

/// The places and the legs between them.
fn along_legs(places: &[LatLon]) -> Way {
    let mut along: Vec<DVec3> = places.iter().map(|place| place.unit_vector()).collect();
    for (from, to) in places.iter().zip(places.iter().skip(1)) {
        along.extend(along_leg(Arc::between(*from, *to), 0.0));
    }
    let flattest = if places.len() > 2 { TOLD_APART } else { SEEN };
    Way { along, flattest }
}

/// The last place and the way to it, as far back as a quarter of the way around the globe.
fn end_of_route(places: &[LatLon]) -> Way {
    let mut last = places.iter().rev();
    let end = last.next();
    let mut along: Vec<DVec3> = end.iter().map(|end| end.unit_vector()).collect();
    if let (Some(from), Some(end)) = (last.next(), end) {
        let leg = Arc::between(*from, *end);
        along.extend(along_leg(leg, leg.length_rad() - FRAC_PI_2));
    }
    Way {
        along,
        flattest: SEEN,
    }
}

/// The way along a leg from `start` radians after its beginning.
fn along_leg(leg: Arc, start: f64) -> impl Iterator<Item = DVec3> {
    core::iter::successors(Some(start.max(0.0) + LEG_STEP_RAD), |at| {
        Some(at + LEG_STEP_RAD)
    })
    .take_while(move |at| *at < leg.length_rad())
    .map(move |at| leg.at(at).unit_vector())
}

/// The middle of the smallest ball around the places, which lies under the middle of the part of the
/// globe that they take up. `None` when they take up all of it.
fn middle_of(places: &[DVec3]) -> Option<DVec3> {
    let mut middle = *places.first()?;
    for round in 1..=MIDDLE_ROUNDS {
        let farthest = places.iter().max_by(|a, b| {
            middle
                .distance_squared(**a)
                .total_cmp(&middle.distance_squared(**b))
        })?;
        middle += (*farthest - middle) / f64::from(round.saturating_add(1));
    }
    middle.try_normalize()
}

fn short_of_pole(place: LatLon) -> LatLon {
    LatLon::new(
        place.lat_deg.clamp(-FARTHEST_NORTH_DEG, FARTHEST_NORTH_DEG),
        place.lon_deg,
    )
}

#[cfg(test)]
mod tests;
