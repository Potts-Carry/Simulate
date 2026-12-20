//! Unified fixed-wing / UAV airspace soft air-wall barrier model (Zeroing Control Barrier
//! Function).
//!
//! The exact same barrier geometry, turn-radius envelope, and vertical braking distance drive:
//! 1. **Today**: smooth color/alpha highlighting of impending airspace faces on both iPad and
//!    Vision Pro (via MapLibre `global-state` uniforms and XR fallback rims).
//! 2. **Future**: non-emergency autopilot / UAV soft-damping envelope protection along
//!    [`AirspaceBarrierEval::grad_enu`] with pilot override.

use core::f64::consts::PI;

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

const GRAVITY_MPS2: f64 = 9.806_65;
const EARTH_EQUATORIAL_CIRCUMFERENCE_M: f64 = 40_075_016.685_578_49;

/// Physical envelope parameters governing horizontal turn-radius and vertical pull-up buffers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FixedWingBarrierParams {
    /// Maximum sustained bank angle (`deg`) for non-emergency avoidance turn radius.
    pub max_bank_deg: f64,
    /// Maximum comfortable vertical normal acceleration (`g`) for climb/level-off arrest.
    pub max_vertical_accel_g: f64,
    /// Reaction/actuator lead time (`s`) added to physical stopping distance.
    pub react_time_s: f64,
    /// Visual look-ahead warning time (`s`) outside the physical stopping distance.
    pub warn_time_s: f64,
    /// Minimum horizontal warning band width (`m`) at low speed or hover.
    pub min_warn_horiz_m: f64,
    /// Minimum vertical warning band height (`m`) at zero vertical speed.
    pub min_warn_vert_m: f64,
    /// Fixed vertical separation buffer (`m`, default `150 ft`).
    pub vertical_margin_m: f64,
    /// Soft-wall damping gain (`1/s`) for future flight-control barrier enforcement.
    pub damping_gain: f64,
}

impl Default for FixedWingBarrierParams {
    fn default() -> Self {
        Self {
            max_bank_deg: 30.0,
            max_vertical_accel_g: 0.25,
            react_time_s: 2.5,
            warn_time_s: 18.0,
            min_warn_horiz_m: 1_200.0,
            min_warn_vert_m: 180.0,
            vertical_margin_m: 45.72,
            damping_gain: 0.85,
        }
    }
}

/// Ownship kinematics fed into the unified airspace barrier evaluator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnshipBarrierState {
    /// Geodetic latitude (`deg`).
    pub lat_deg: f64,
    /// Geodetic longitude (`deg`).
    pub lon_deg: f64,
    /// Geometric or MSL altitude (`m`).
    pub alt_m: f64,
    /// East velocity component (`m/s`).
    pub vel_east_mps: f64,
    /// North velocity component (`m/s`).
    pub vel_north_mps: f64,
    /// Up velocity component (`m/s`).
    pub vel_up_mps: f64,
}

/// Dominant boundary face of a prism airspace relative to ownship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarrierFace {
    /// Vertical lateral boundary curtain.
    SideWall,
    /// Bottom shelf underside (`floor`).
    Floor,
    /// Top cap (`ceiling`).
    Ceiling,
}

/// Derived kinematic stopping and visual warning distances around ownship.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarrierEnvelope {
    /// Coordinated fixed-wing turn radius (`m`) at `max_bank_deg`.
    pub min_turn_radius_m: f64,
    /// Physical horizontal stopping/turn-away distance (`m`).
    pub stop_horiz_m: f64,
    /// Outer horizontal visual-warning distance (`m`, strictly `> stop_horiz_m`).
    pub warn_horiz_m: f64,
    /// Physical vertical pull-up/push-over stopping distance (`m`).
    pub stop_vert_m: f64,
    /// Outer vertical visual-warning distance (`m`, strictly `> stop_vert_m`).
    pub warn_vert_m: f64,
}

/// Output of evaluating ownship against a single extruded airspace prism.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirspaceBarrierEval {
    /// Zeroing Control Barrier Function value (`m`, positive = outside, negative = penetrated).
    pub barrier_h_m: f64,
    /// Normalized proximity intensity (`0.0` = far/clear, `1.0` = at or inside stopping envelope).
    pub proximity: f32,
    /// Outward unit gradient pointing away from the restricted prism (`[east, north, up]`).
    pub grad_enu: [f64; 3],
    /// Boundary face governing the smallest safety margin.
    pub dominant_face: BarrierFace,
    /// Estimated time to contact along the closing normal (`s`), if closing.
    pub ttc_s: Option<f64>,
}

/// Future soft-wall damping command derived directly from [`AirspaceBarrierEval`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftWallDamping {
    /// Whether the ownship is closing inside the damping zone.
    pub active: bool,
    /// Desired corrective velocity adjustment along `grad_enu` (`m/s`).
    pub correction_vel_enu_mps: [f64; 3],
    /// Normalized damping authority (`0.0..=1.0`).
    pub authority: f64,
}

/// Global-state uniform payload pushed into MapLibre `TranslucentPatternUniforms` on iPad and XR.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarrierShaderGlobalState {
    /// Normalized Web Mercator X (`[0, 1]`, East positive).
    pub merc_x: f64,
    /// Normalized Web Mercator Y (`[0, 1]`, South positive).
    pub merc_y: f64,
    /// Ownship altitude (`m`).
    pub alt_m: f64,
    /// Approximate local metres per normalized Web Mercator unit (`cos(lat) * C_eq`).
    pub meters_per_merc: f64,
    /// East velocity (`m/s`).
    pub vel_east_mps: f64,
    /// North velocity (`m/s`).
    pub vel_north_mps: f64,
    /// Up velocity (`m/s`).
    pub vel_up_mps: f64,
    /// Physical horizontal stopping distance (`m`).
    pub stop_horiz_m: f64,
    /// Outer horizontal visual warning distance (`m`).
    pub warn_horiz_m: f64,
    /// Physical vertical stopping distance (`m`).
    pub stop_vert_m: f64,
    /// Outer vertical visual warning distance (`m`).
    pub warn_vert_m: f64,
}

impl BarrierShaderGlobalState {
    /// Builds the MapLibre shader global-state payload from `state` and `params`.
    #[must_use]
    pub fn from_ownship(state: OwnshipBarrierState, params: FixedWingBarrierParams) -> Self {
        let env = compute_barrier_envelope(state, params);
        let lat_clamped = state.lat_deg.clamp(-85.051_129, 85.051_129);
        let lat_rad = lat_clamped.to_radians();
        let merc_x = (state.lon_deg + 180.0).rem_euclid(360.0) / 360.0;
        let sin_lat = lat_rad.sin().clamp(-0.999_999, 0.999_999);
        let merc_y = 0.5 - ((1.0 + sin_lat) / (1.0 - sin_lat)).ln() / (4.0 * PI);
        let meters_per_merc = (EARTH_EQUATORIAL_CIRCUMFERENCE_M * lat_rad.cos()).max(1_000.0);
        Self {
            merc_x,
            merc_y,
            alt_m: state.alt_m,
            meters_per_merc,
            vel_east_mps: state.vel_east_mps,
            vel_north_mps: state.vel_north_mps,
            vel_up_mps: state.vel_up_mps,
            stop_horiz_m: env.stop_horiz_m,
            warn_horiz_m: env.warn_horiz_m,
            stop_vert_m: env.stop_vert_m,
            warn_vert_m: env.warn_vert_m,
        }
    }
}

/// Computes fixed-wing horizontal turn-radius and vertical braking envelopes for `state`.
#[must_use]
pub fn compute_barrier_envelope(
    state: OwnshipBarrierState,
    params: FixedWingBarrierParams,
) -> BarrierEnvelope {
    let v_h = libm::hypot(state.vel_east_mps, state.vel_north_mps);
    let v_z = state.vel_up_mps.abs();
    let bank_rad = params.max_bank_deg.clamp(5.0, 65.0).to_radians();
    let tan_bank = libm::tan(bank_rad).max(0.05);
    let raw_radius = (v_h * v_h) / (GRAVITY_MPS2 * tan_bank);
    let min_turn_radius_m = raw_radius.clamp(150.0, 4_000.0);
    let stop_horiz_m = min_turn_radius_m + v_h * params.react_time_s.max(0.0);
    let warn_horiz_m =
        stop_horiz_m + (v_h * params.warn_time_s.max(0.0)).max(params.min_warn_horiz_m.max(100.0));
    let a_z = (params.max_vertical_accel_g.max(0.05) * GRAVITY_MPS2).max(0.5);
    let stop_vert_m = (v_z * v_z) / (2.0 * a_z)
        + v_z * params.react_time_s.max(0.0)
        + params.vertical_margin_m.max(0.0);
    let warn_vert_m =
        stop_vert_m + (v_z * params.warn_time_s.max(0.0)).max(params.min_warn_vert_m.max(30.0));
    BarrierEnvelope {
        min_turn_radius_m,
        stop_horiz_m,
        warn_horiz_m,
        stop_vert_m,
        warn_vert_m,
    }
}

/// Evaluates the unified ZCBF barrier and normalized visual proximity (`0..=1`) against an
/// extruded airspace prism defined in ownship-centered ENU metres (`ownship = (0, 0, 0)`).
#[must_use]
pub fn evaluate_prism_barrier(
    state: OwnshipBarrierState,
    ring_en_m: &[(f64, f64)],
    base_rel_m: f64,
    top_rel_m: f64,
    params: FixedWingBarrierParams,
) -> AirspaceBarrierEval {
    let env = compute_barrier_envelope(state, params);
    if ring_en_m.len() < 3 {
        return AirspaceBarrierEval {
            barrier_h_m: f64::INFINITY,
            proximity: 0.0,
            grad_enu: [0.0, 0.0, 1.0],
            dominant_face: BarrierFace::SideWall,
            ttc_s: None,
        };
    }
    let (h_dist, h_out_en) = signed_ring_distance_and_grad(ring_en_m);
    let inside_v = base_rel_m <= 0.0 && top_rel_m >= 0.0;
    let (v_dist, v_sign, v_face) = if base_rel_m > 0.0 {
        (base_rel_m, -1.0, BarrierFace::Floor)
    } else if top_rel_m < 0.0 {
        (-top_rel_m, 1.0, BarrierFace::Ceiling)
    } else {
        let to_floor = -base_rel_m;
        let to_ceil = top_rel_m;
        if to_floor <= to_ceil {
            (-to_floor, -1.0, BarrierFace::Floor)
        } else {
            (-to_ceil, 1.0, BarrierFace::Ceiling)
        }
    };
    let (dominant_face, barrier_h_m, grad_enu, raw_u) =
        select_dominant_face(h_dist, h_out_en, v_dist, v_sign, v_face, inside_v, env);
    let closing = -(state.vel_east_mps * grad_enu[0]
        + state.vel_north_mps * grad_enu[1]
        + state.vel_up_mps * grad_enu[2]);
    let closing_factor = if barrier_h_m <= 0.0 || closing > 0.5 {
        1.0
    } else {
        0.45
    };
    let ttc_s = (barrier_h_m > 0.0 && closing > 0.5).then_some(barrier_h_m / closing);
    AirspaceBarrierEval {
        barrier_h_m,
        proximity: (raw_u * closing_factor).clamp(0.0, 1.0) as f32,
        grad_enu,
        dominant_face,
        ttc_s,
    }
}

/// Computes a future non-emergency soft-wall velocity damping adjustment using the exact same
/// [`AirspaceBarrierEval`] as the visual proximity glow.
#[must_use]
pub fn compute_soft_wall_damping(
    eval: AirspaceBarrierEval,
    vel_enu_mps: [f64; 3],
    params: FixedWingBarrierParams,
) -> SoftWallDamping {
    let closing = -(vel_enu_mps[0] * eval.grad_enu[0]
        + vel_enu_mps[1] * eval.grad_enu[1]
        + vel_enu_mps[2] * eval.grad_enu[2]);
    let authority = f64::from(eval.proximity.clamp(0.0, 1.0));
    if authority <= 0.001 || (eval.barrier_h_m > 0.0 && closing <= 0.1) {
        return SoftWallDamping {
            active: false,
            correction_vel_enu_mps: [0.0, 0.0, 0.0],
            authority: 0.0,
        };
    }
    let push_speed = if eval.barrier_h_m < 0.0 {
        (-eval.barrier_h_m * params.damping_gain.max(0.0)) + closing.max(0.0)
    } else {
        closing.max(0.0) * authority
    };
    SoftWallDamping {
        active: true,
        correction_vel_enu_mps: [
            eval.grad_enu[0] * push_speed,
            eval.grad_enu[1] * push_speed,
            eval.grad_enu[2] * push_speed,
        ],
        authority,
    }
}

fn select_dominant_face(
    h_dist: f64,
    h_out_en: [f64; 2],
    v_dist: f64,
    v_sign: f64,
    v_face: BarrierFace,
    inside_v: bool,
    env: BarrierEnvelope,
) -> (BarrierFace, f64, [f64; 3], f64) {
    let h_band = (env.warn_horiz_m - env.stop_horiz_m).max(1.0);
    let v_band = (env.warn_vert_m - env.stop_vert_m).max(1.0);
    let h_raw = 1.0 - smoothstep01((h_dist - env.stop_horiz_m) / h_band);
    let v_raw = 1.0 - smoothstep01((v_dist - env.stop_vert_m) / v_band);
    let h_margin = h_dist - env.stop_horiz_m;
    let v_margin = v_dist - env.stop_vert_m;
    let combined_u = if h_dist <= 0.0 && inside_v {
        1.0
    } else if h_dist <= 0.0 {
        v_raw
    } else if inside_v {
        h_raw
    } else {
        h_raw * v_raw
    };
    if h_dist > 0.0 && (inside_v || h_margin >= v_margin) {
        (
            BarrierFace::SideWall,
            h_margin,
            [h_out_en[0], h_out_en[1], 0.0],
            combined_u,
        )
    } else if !inside_v {
        (v_face, v_margin, [0.0, 0.0, v_sign], combined_u)
    } else if h_margin >= v_margin {
        (
            BarrierFace::SideWall,
            h_margin,
            [h_out_en[0], h_out_en[1], 0.0],
            combined_u,
        )
    } else {
        (v_face, v_margin, [0.0, 0.0, v_sign], combined_u)
    }
}

fn signed_ring_distance_and_grad(ring_en: &[(f64, f64)]) -> (f64, [f64; 2]) {
    let n = ring_en.len();
    let mut best_sq = f64::INFINITY;
    let mut best_vec = (0.0_f64, 1.0_f64);
    let mut inside = false;
    for idx in 0..n {
        let next = if idx.wrapping_add(1) == n {
            0
        } else {
            idx.wrapping_add(1)
        };
        let (Some(&(ax, ay)), Some(&(bx, by))) = (ring_en.get(idx), ring_en.get(next)) else {
            continue;
        };
        if (ay > 0.0) != (by > 0.0) {
            let x_cross = ax + ((0.0 - ay) * (bx - ax)) / (by - ay);
            if x_cross > 0.0 {
                inside = !inside;
            }
        }
        let abx = bx - ax;
        let aby = by - ay;
        let ab_sq = abx * abx + aby * aby;
        let t = if ab_sq > 1e-12 {
            (-(ax * abx + ay * aby) / ab_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let px = ax + abx * t;
        let py = ay + aby * t;
        let d_sq = px * px + py * py;
        if d_sq < best_sq {
            best_sq = d_sq;
            best_vec = (-px, -py);
        }
    }
    let dist = best_sq.sqrt();
    let (gx, gy) = if dist > 1e-6 {
        (best_vec.0 / dist, best_vec.1 / dist)
    } else {
        (0.0, 1.0)
    };
    if inside {
        (-dist, [-gx, -gy])
    } else {
        (dist, [gx, gy])
    }
}

fn smoothstep01(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
