//! C-ABI entry points for [`great_circle`] and [`geodesy`], so that native code has no geometry
//! of its own.

use geodesy::{BodyEllipsoid, Geodetic};
use glam::DVec3;
use great_circle::{LatLon, METRES_PER_NM, Sphere, courses_meet};

/// Zero-allocation C-ABI spherical leg metrics returned by [`flightdeck_route_leg_metrics`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightDeckRouteLegMetrics {
    /// Great-circle surface distance in metres.
    pub distance_meters: f64,
    /// Initial true course in `[0, 360)` degrees.
    pub initial_bearing_true_deg: f64,
}

/// A surface point. Neither coordinate is a number when there is no such point.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightDeckLatLon {
    /// Latitude in degrees, north positive.
    pub latitude_deg: f64,
    /// Longitude in degrees, east positive.
    pub longitude_deg: f64,
}

impl From<LatLon> for FlightDeckLatLon {
    fn from(place: LatLon) -> Self {
        Self {
            latitude_deg: place.lat_deg,
            longitude_deg: place.lon_deg,
        }
    }
}

/// Great-circle distance and initial true course between two surface points.
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_route_leg_metrics(
    lat1_deg: f64,
    lon1_deg: f64,
    lat2_deg: f64,
    lon2_deg: f64,
    radius_meters: f64,
) -> FlightDeckRouteLegMetrics {
    let leg = Sphere::new(radius_meters).leg(
        LatLon::new(lat1_deg, lon1_deg),
        LatLon::new(lat2_deg, lon2_deg),
    );
    FlightDeckRouteLegMetrics {
        distance_meters: leg.distance_m,
        initial_bearing_true_deg: leg.initial_bearing_deg,
    }
}

/// Computes signed spherical cross-track error in NM (positive = right, negative = left).
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_compute_cross_track_nm(
    from_lat_deg: f64,
    from_lon_deg: f64,
    to_lat_deg: f64,
    to_lon_deg: f64,
    own_lat_deg: f64,
    own_lon_deg: f64,
    radius_meters: f64,
) -> f64 {
    Sphere::new(radius_meters).cross_track_m(
        LatLon::new(from_lat_deg, from_lon_deg),
        LatLon::new(to_lat_deg, to_lon_deg),
        LatLon::new(own_lat_deg, own_lon_deg),
    ) / METRES_PER_NM
}

/// The point reached from a place along a great circle.
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_great_circle_destination(
    from_lat_deg: f64,
    from_lon_deg: f64,
    initial_bearing_true_deg: f64,
    distance_meters: f64,
    radius_meters: f64,
) -> FlightDeckLatLon {
    Sphere::new(radius_meters)
        .destination(
            LatLon::new(from_lat_deg, from_lon_deg),
            initial_bearing_true_deg,
            distance_meters,
        )
        .into()
}

/// The point ahead of two places where the true courses flown from them meet, no further than
/// `within_deg` of arc from either.
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_courses_meet(
    lat1_deg: f64,
    lon1_deg: f64,
    bearing1_true_deg: f64,
    lat2_deg: f64,
    lon2_deg: f64,
    bearing2_true_deg: f64,
    within_deg: f64,
) -> FlightDeckLatLon {
    courses_meet(
        LatLon::new(lat1_deg, lon1_deg),
        bearing1_true_deg,
        LatLon::new(lat2_deg, lon2_deg),
        bearing2_true_deg,
        within_deg.to_radians(),
    )
    .unwrap_or(LatLon::new(f64::NAN, f64::NAN))
    .into()
}

/// The box of latitudes and longitudes around a circle on the surface, in degrees.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightDeckLatLonBounds {
    /// Lowest latitude.
    pub south_deg: f64,
    /// Western side in `-180..180`. Greater than the eastern side when the box crosses the
    /// 180° meridian.
    pub west_deg: f64,
    /// Highest latitude.
    pub north_deg: f64,
    /// Eastern side in `-180..=180`.
    pub east_deg: f64,
}

/// The smallest box that holds every place within `distance_meters` of a centre.
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_circle_bounds(
    lat_deg: f64,
    lon_deg: f64,
    distance_meters: f64,
    radius_meters: f64,
) -> FlightDeckLatLonBounds {
    let bounds =
        Sphere::new(radius_meters).bounds(LatLon::new(lat_deg, lon_deg), distance_meters);
    let (west_deg, east_deg) = bounds.wrapped_sides_deg();
    FlightDeckLatLonBounds {
        south_deg: bounds.south_deg,
        west_deg,
        north_deg: bounds.north_deg,
        east_deg,
    }
}

/// A point or a direction in the east-north-up frame of a place, metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightDeckEnu {
    /// Toward the east.
    pub east_m: f64,
    /// Toward the north.
    pub north_m: f64,
    /// Away from the ellipsoid.
    pub up_m: f64,
}

impl From<FlightDeckEnu> for DVec3 {
    fn from(enu: FlightDeckEnu) -> Self {
        Self::new(enu.east_m, enu.north_m, enu.up_m)
    }
}

/// The first point ahead where a ray meets the WGS84 ellipsoid. `origin` and `direction` are
/// in the frame of the anchor, and the direction can have any length but zero.
// SAFETY: Pure value function with no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn flightdeck_ray_meets_ground(
    anchor_lat_deg: f64,
    anchor_lon_deg: f64,
    anchor_height_m: f64,
    origin: FlightDeckEnu,
    direction: FlightDeckEnu,
) -> FlightDeckLatLon {
    let anchor = Geodetic::from_degrees(anchor_lat_deg, anchor_lon_deg, anchor_height_m);
    BodyEllipsoid::WGS84
        .first_hit_from_enu(&anchor, origin.into(), direction.into())
        .map_or(LatLon::new(f64::NAN, f64::NAN), |hit| {
            LatLon::new(hit.lat_deg(), hit.lon_deg())
        })
        .into()
}
