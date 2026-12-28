//! The vertical datums of a body. Its ellipsoid is `geodesy`'s and the geoid `Flightbag`'s.

/// Vertical height datum selector across planetary bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalDatumKind {
    /// Earth EGM96 mean sea level geoid.
    OrthometricMslEgm96,
    /// Geometric height above the declared reference ellipsoid.
    EllipsoidWgs84,
    /// Height above the IAU 1,737.4 km lunar reference sphere.
    LunarSphereIau,
}
