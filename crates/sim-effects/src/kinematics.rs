//! Deterministic intercept geometry and miss-distance kinematics.

use serde::{Deserialize, Serialize};
use sim_geo::{LocalFrame, geodetic_to_ecef};
use sim_spacetime::sqrt;

use crate::{EffectsError, EngagementRequest, GuidanceMode};

/// Kinematic snapshot computed for a single engagement request.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InterceptKinematics {
    /// Straight-line WGS84 slant range in metres.
    pub range_m: f64,
    /// Closing speed along the line-of-sight vector in m/s (positive = closing).
    pub closing_speed_mps: f64,
    /// Estimated time to intercept in seconds.
    pub time_to_intercept_s: f64,
    /// Deterministic baseline miss distance before stochastic outcome draw, metres.
    pub nominal_miss_distance_m: f64,
}

/// Computes deterministic intercept kinematics from WGS84 positions and NED velocities.
pub fn compute_intercept_kinematics(
    req: &EngagementRequest,
) -> Result<InterceptKinematics, EffectsError> {
    if !req.munition_speed_mps.is_finite() || req.munition_speed_mps <= 0.0 {
        return Err(EffectsError::InvalidParameter {
            parameter: "munition_speed_mps",
            detail: String::from("munition speed must be finite and positive"),
        });
    }
    if !req.pk_model.max_effective_range_m.is_finite() || req.pk_model.max_effective_range_m <= 0.0
    {
        return Err(EffectsError::InvalidParameter {
            parameter: "max_effective_range_m",
            detail: String::from("max_effective_range_m must be finite and positive"),
        });
    }

    let p_shooter = geodetic_to_ecef(&req.shooter_pos);
    let p_target = geodetic_to_ecef(&req.target_pos);
    let rel = p_target - p_shooter;
    let range_m = sqrt(rel.x * rel.x + rel.y * rel.y + rel.z * rel.z);

    let frame = LocalFrame::at(&req.shooter_pos);
    let los_ned = frame.ecef_to_ned_vector(rel);
    let los_len = sqrt(los_ned.x * los_ned.x + los_ned.y * los_ned.y + los_ned.z * los_ned.z);
    let closing_speed_mps = if los_len > 1.0e-6 {
        let ux = los_ned.x / los_len;
        let uy = los_ned.y / los_len;
        let uz = los_ned.z / los_len;
        let dvx = req.shooter_vel_ned_mps[0] - req.target_vel_ned_mps[0];
        let dvy = req.shooter_vel_ned_mps[1] - req.target_vel_ned_mps[1];
        let dvz = req.shooter_vel_ned_mps[2] - req.target_vel_ned_mps[2];
        dvx * ux + dvy * uy + dvz * uz + req.munition_speed_mps
    } else {
        req.munition_speed_mps
    };

    let eff_closing = closing_speed_mps.max(50.0);
    let time_to_intercept_s = range_m / eff_closing;
    let range_ratio = (range_m / req.pk_model.max_effective_range_m).clamp(0.0, 2.5);
    let guidance_cep = match req.guidance {
        GuidanceMode::ProportionalNavigation => 2.5,
        GuidanceMode::CommandLineOfSight => 6.0,
        GuidanceMode::Ballistic => 18.0,
    };
    let jam_scale = 1.0 + 2.5 * req.jamming_degradation.clamp(0.0, 1.0);
    let nominal_miss_distance_m = guidance_cep * (1.0 + range_ratio) * jam_scale;

    Ok(InterceptKinematics {
        range_m,
        closing_speed_mps,
        time_to_intercept_s,
        nominal_miss_distance_m,
    })
}
