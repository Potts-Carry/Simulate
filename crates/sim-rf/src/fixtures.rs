//! Places the tests stand at.

use sim_geo::{Geodetic, geodetic_to_ecef};

/// Where the test antennas hang.
pub(crate) fn home(height_m: f64) -> Geodetic {
    Geodetic::from_degrees(26.0, -76.0, height_m)
}

/// Metres over the ground from [`home`] to `position`: the straight line
/// between the two points at height zero, a few metres short at 100 km.
pub(crate) fn from_home_m(position: &Geodetic) -> f64 {
    let low = |p: &Geodetic| {
        geodetic_to_ecef(&Geodetic {
            height_m: 0.0,
            ..*p
        })
    };
    low(position).distance(low(&home(0.0)))
}
