//! Parts of an airframe's moving state shared by every flight model: a
//! propeller shaft and the exterior lights.

/// Blade pitch of a propeller at rest, degrees.
pub(crate) const DEFAULT_BLADE_ANGLE_DEG: f64 = 22.0;

/// One propeller shaft's motion and pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropellerShaft {
    /// Shaft speed, rpm.
    pub rpm: f64,
    /// Rotation direction viewed from the rear (`+1.0` clockwise, `-1.0` counter-clockwise).
    pub sense: f64,
    /// Blade geometric pitch at the reference station, degrees.
    pub blade_angle_deg: f64,
    /// Deterministically integrated shaft angle in `[0, 2π)` radians.
    pub phase_rad: f64,
}

impl Default for PropellerShaft {
    fn default() -> Self {
        Self {
            rpm: 0.0,
            sense: 1.0,
            blade_angle_deg: DEFAULT_BLADE_ANGLE_DEG,
            phase_rad: 0.0,
        }
    }
}

/// The airframe's exterior lights.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AirframeLights {
    /// Anti-collision red fin beacon normalized intensity `[0, 1]`.
    pub beacon_flash_norm: f64,
    /// Integrated electrical/beacon phase in `[0, 2π)` radians.
    pub beacon_phase_rad: f64,
    /// Normalized landing light illumination `[0, 1]` (`1.0` extended and lit, `0.0` off/stowed).
    pub landing_light_norm: f64,
}
