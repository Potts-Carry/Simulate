//! Branch-safe vector math, boundary confinement, banking, and deterministic noise helpers.

use glam::Vec3;

/// Computes a smooth elliptic soft-wall restoring acceleration.
#[must_use]
pub fn elliptic_boundary_force(pos: Vec3, center: Vec3, half_extents: Vec3, weight: f32) -> Vec3 {
    let rel = pos - center;
    let hx = half_extents.x.max(1.0);
    let hy = half_extents.y.max(1.0);
    let hz = half_extents.z.max(1.0);
    let nx = rel.x / hx;
    let ny = rel.y / hy;
    let nz = rel.z / hz;
    let r = (nx * nx + ny * ny + nz * nz).sqrt();
    if r <= 0.72 {
        return Vec3::ZERO;
    }
    let excess = (r - 0.72).max(0.0);
    let push = weight * (1.0 + excess * excess * 4.5);
    let grad = Vec3::new(nx / hx, ny / hy, nz / hz);
    -grad.normalize_or(Vec3::ZERO) * push * (excess * 4.0)
}

/// Computes toroidal containment force keeping a milling school hollow-centered and layered.
#[must_use]
pub fn torus_containment_force(
    pos: Vec3,
    center: Vec3,
    major_radius: f32,
    band_half_height: f32,
    swirl_weight: f32,
    weight: f32,
) -> Vec3 {
    let rel = pos - center;
    let radial = Vec3::new(rel.x, 0.0, rel.z);
    let rho = radial.length();
    let rad_dir = if rho > 1e-4 { radial / rho } else { Vec3::X };

    // Keep school strictly inside a crisp toroidal tube around `major_radius`.
    let rho_err = rho - major_radius;
    let mut force = Vec3::ZERO;
    if rho_err.abs() > 1.8 {
        let sign = rho_err.signum();
        let excess = rho_err.abs() - 1.8;
        force += -rad_dir * (sign * weight * (0.45 + excess * 0.55));
    } else if rho < 5.5 {
        // Strong hollow-core exclusion so the bait-ball eye stays unmistakably clear.
        force += rad_dir * (weight * (5.5 - rho) * 1.4);
    }

    // Mild pelagic vertical layer compression.
    let y_err = rel.y;
    let band = band_half_height.max(1.0);
    if y_err.abs() > band * 0.65 {
        let excess = (y_err.abs() - band * 0.65) / band;
        force.y += -y_err.signum() * weight * (0.5 + excess * 2.2);
    }

    // Gentle tangential pelagic swirl sustaining coherent torus rotation.
    if swirl_weight > 0.0 {
        let tangent = Vec3::new(-rad_dir.z, 0.0, rad_dir.x);
        force += tangent * swirl_weight;
    }
    force
}

/// Rotates unit direction `cur` toward `target` by at most `max_angle` radians.
#[must_use]
pub fn rotate_toward_bounded(cur: Vec3, target: Vec3, max_angle: f32) -> Vec3 {
    let c = cur.normalize_or(Vec3::X);
    let t = target.normalize_or(c);
    let dot = c.dot(t).clamp(-1.0, 1.0);
    let angle = dot.acos();
    if angle <= 1e-5 || angle <= max_angle {
        return t;
    }
    let axis = c.cross(t);
    let axis_len = axis.length();
    if axis_len <= 1e-5 {
        // Nearly anti-parallel: pick any stable orthogonal axis.
        let ortho = if c.y.abs() < 0.9 {
            c.cross(Vec3::Y).normalize_or(Vec3::X)
        } else {
            c.cross(Vec3::Z).normalize_or(Vec3::X)
        };
        let (s, cs) = max_angle.sin_cos();
        return (c * cs + ortho * s).normalize_or(c);
    }
    let k = axis / axis_len;
    let (s, cs) = max_angle.sin_cos();
    (c * cs + k.cross(c) * s + k * (k.dot(c) * (1.0 - cs))).normalize_or(c)
}

/// Clamps vector magnitude to `max_len`.
#[must_use]
pub fn clamp_vec_len(v: Vec3, max_len: f32) -> Vec3 {
    let l2 = v.length_squared();
    if l2 > max_len * max_len && l2 > 1e-12 {
        v * (max_len / l2.sqrt())
    } else {
        v
    }
}

/// Updates roll bank angle and rolled unit `up` vector from lateral acceleration.
#[must_use]
pub fn compute_banking_up(
    forward: Vec3,
    accel: Vec3,
    prev_bank: f32,
    bank_gain: f32,
    bank_response: f32,
    dt_s: f32,
) -> (f32, Vec3) {
    let fwd = forward.normalize_or(Vec3::X);
    let ref_up = if fwd.y.abs() < 0.94 { Vec3::Y } else { Vec3::Z };
    let right = fwd.cross(ref_up).normalize_or(Vec3::Z);
    let level_up = right.cross(fwd).normalize_or(Vec3::Y);
    let lat_accel = accel.dot(right);
    let target_bank = (lat_accel * (bank_gain / 0.22))
        .atan2(9.81)
        .clamp(-1.2217, 1.2217);
    let blend = (bank_response * dt_s).clamp(0.0, 1.0);
    let bank = prev_bank + (target_bank - prev_bank) * blend;
    let (sb, cb) = bank.sin_cos();
    let rolled_up = (level_up * cb + right * sb).normalize_or(Vec3::Y);
    (bank, rolled_up)
}

/// Deterministic zero-mean pseudo-random unit-ish vector from `(agent_idx, step_index)`.
#[must_use]
pub fn deterministic_noise_vec(agent_idx: usize, step_index: u64) -> Vec3 {
    let seed = (agent_idx as u64)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(step_index.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    let rx = hash_unit_signed(seed ^ 0x94d0_49bb_1331_11eb);
    let ry = hash_unit_signed(seed ^ 0x517c_c1b7_2722_0a95);
    let rz = hash_unit_signed(seed ^ 0x2545_f491_4f6c_dd1d);
    Vec3::new(rx, ry, rz)
}

#[inline]
fn hash_unit_signed(mut x: u64) -> f32 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let u = ((x >> 40) as u32) as f32 / ((1u32 << 24) as f32);
    u * 2.0 - 1.0
}
