//! Quantitative collective-motion order parameters and scaling benchmark harness.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[cfg(not(target_arch = "wasm32"))]
use crate::preset::FlockPreset;
use crate::world::FlockWorld;

/// Quantitative diagnostics computed for a [`FlockWorld`] snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlockMetrics {
    /// Alignment order parameter `P = ||sum(v_hat)|| / N` in `[0, 1]`.
    pub polarization: f64,
    /// Milling / angular-momentum order parameter `M = ||sum(r_hat x v_hat)|| / N` in `[0, 1]`.
    pub milling_rotation: f64,
    /// Mean Euclidean distance to nearest neighbor (m), sampled cleanly over the flock.
    pub mean_nearest_neighbor_m: f64,
    /// Mean agent speed (m/s).
    pub mean_speed_mps: f64,
    /// Standard deviation of roll bank angle (rad).
    pub bank_stddev_rad: f64,
    /// Axis-aligned bounding extent `[dx, dy, dz]` (m).
    pub bounding_extent_m: [f64; 3],
    /// Distance from active predator to closest prey agent (m), if a predator exists.
    pub predator_vacuole_radius_m: Option<f64>,
    /// Deterministic 64-bit FNV-1a hash of the full kinematic state.
    pub state_hash_u64: u64,
}

/// Measured CPU physics scaling sample at a specific agent count.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkSample {
    /// Number of simulated agents.
    pub agent_count: usize,
    /// Mean physics step duration (ms).
    pub mean_step_ms: f64,
    /// P95 physics step duration (ms).
    pub p95_step_ms: f64,
    /// Implied physics-only frames per second (`1000 / mean_step_ms`).
    pub physics_fps: f64,
    /// Exact determinism check hash after fixed step count.
    pub state_hash_u64: u64,
}

/// Computes order parameters, nearest-neighbor spacing, banking spread, vacuole radius,
/// and determinism hash for `world`.
#[must_use]
pub fn compute_metrics(world: &FlockWorld) -> FlockMetrics {
    let b = world.buffers();
    let n = b.len();
    if n == 0 {
        return FlockMetrics {
            polarization: 0.0,
            milling_rotation: 0.0,
            mean_nearest_neighbor_m: 0.0,
            mean_speed_mps: 0.0,
            bank_stddev_rad: 0.0,
            bounding_extent_m: [0.0; 3],
            predator_vacuole_radius_m: None,
            state_hash_u64: 0,
        };
    }

    let (min_p, max_p, centroid) = bounds_and_centroid(b);
    let (polarization, milling_rotation, mean_speed_mps) = order_parameters(b, centroid);
    let bank_stddev_rad = stddev_f32(&b.bank_rad);
    let mean_nearest_neighbor_m = estimate_mean_nnd(world);
    let predator_vacuole_radius_m = world.predator().map(|pred| min_dist_to_pred(b, pred.pos));

    FlockMetrics {
        polarization,
        milling_rotation,
        mean_nearest_neighbor_m,
        mean_speed_mps,
        bank_stddev_rad,
        bounding_extent_m: [
            f64::from(max_p.x - min_p.x),
            f64::from(max_p.y - min_p.y),
            f64::from(max_p.z - min_p.z),
        ],
        predator_vacuole_radius_m,
        state_hash_u64: b.state_hash_u64(),
    }
}

/// Runs a deterministic CPU physics scaling benchmark across
/// `[1_000, 4_000, 8_000, 12_000, 16_000, 32_000]` agents.
///
/// Returns an empty list on `wasm32-unknown-unknown` where monotonic `std::time::Instant`
/// is unavailable.
#[must_use]
pub fn run_scaling_benchmark() -> Vec<BenchmarkSample> {
    #[cfg(target_arch = "wasm32")]
    {
        Vec::new()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        run_scaling_benchmark_native()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_scaling_benchmark_native() -> Vec<BenchmarkSample> {
    let sizes = [1_000usize, 4_000, 8_000, 12_000, 16_000, 32_000];
    let mut results = Vec::with_capacity(sizes.len());

    for &count in &sizes {
        let Ok(mut world) = FlockWorld::with_params(
            FlockPreset::StarlingMurmurationRibbon,
            FlockPreset::StarlingMurmurationRibbon.default_params(),
            count,
            42,
        ) else {
            continue;
        };
        for _ in 0..8 {
            world.step(1.0 / 60.0);
        }
        let measured_steps = if count >= 16_000 { 16usize } else { 30usize };
        let mut times_ms = Vec::with_capacity(measured_steps);
        for _ in 0..measured_steps {
            let t0 = Instant::now();
            world.step(1.0 / 60.0);
            times_ms.push(t0.elapsed().as_secs_f64() * 1_000.0);
        }
        times_ms.sort_by(f64::total_cmp);
        let mean_step_ms = times_ms.iter().sum::<f64>() / (times_ms.len().max(1) as f64);
        let p95_idx = ((times_ms.len().saturating_sub(1)) as f64 * 0.95).round() as usize;
        let p95_step_ms = times_ms.get(p95_idx).copied().unwrap_or(mean_step_ms);
        let physics_fps = if mean_step_ms > 1e-6 {
            1_000.0 / mean_step_ms
        } else {
            0.0
        };
        results.push(BenchmarkSample {
            agent_count: count,
            mean_step_ms,
            p95_step_ms,
            physics_fps,
            state_hash_u64: world.buffers().state_hash_u64(),
        });
    }
    results
}

fn bounds_and_centroid(b: &crate::soa::AgentBuffers) -> (Vec3, Vec3, Vec3) {
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    let mut sx = 0.0_f64;
    let mut sy = 0.0_f64;
    let mut sz = 0.0_f64;
    for ((&px, &py), &pz) in b.pos_x.iter().zip(b.pos_y.iter()).zip(b.pos_z.iter()) {
        let p = Vec3::new(px, py, pz);
        min_p = min_p.min(p);
        max_p = max_p.max(p);
        sx += f64::from(px);
        sy += f64::from(py);
        sz += f64::from(pz);
    }
    let inv = 1.0 / (b.len().max(1) as f64);
    (
        min_p,
        max_p,
        Vec3::new((sx * inv) as f32, (sy * inv) as f32, (sz * inv) as f32),
    )
}

fn order_parameters(b: &crate::soa::AgentBuffers, centroid: Vec3) -> (f64, f64, f64) {
    let mut vsum_x = 0.0_f64;
    let mut vsum_y = 0.0_f64;
    let mut vsum_z = 0.0_f64;
    let mut lsum_x = 0.0_f64;
    let mut lsum_y = 0.0_f64;
    let mut lsum_z = 0.0_f64;
    let mut speed_sum = 0.0_f64;

    let it = b
        .pos_x
        .iter()
        .zip(b.pos_y.iter())
        .zip(b.pos_z.iter())
        .zip(b.vel_x.iter().zip(b.vel_y.iter()).zip(b.vel_z.iter()));
    for (((&px, &py), &pz), ((&vx, &vy), &vz)) in it {
        let v = Vec3::new(vx, vy, vz);
        let spd = v.length();
        speed_sum += f64::from(spd);
        let vhat = if spd > 1e-5 { v / spd } else { Vec3::ZERO };
        vsum_x += f64::from(vhat.x);
        vsum_y += f64::from(vhat.y);
        vsum_z += f64::from(vhat.z);

        let r = Vec3::new(px - centroid.x, py - centroid.y, pz - centroid.z);
        let rhat = r.normalize_or(Vec3::ZERO);
        let cross = rhat.cross(vhat);
        lsum_x += f64::from(cross.x);
        lsum_y += f64::from(cross.y);
        lsum_z += f64::from(cross.z);
    }
    let inv = 1.0 / (b.len().max(1) as f64);
    let pol = ((vsum_x * vsum_x + vsum_y * vsum_y + vsum_z * vsum_z).sqrt() * inv).clamp(0.0, 1.0);
    let mill = ((lsum_x * lsum_x + lsum_y * lsum_y + lsum_z * lsum_z).sqrt() * inv).clamp(0.0, 1.0);
    (pol, mill, speed_sum * inv)
}

fn stddev_f32(values: &[f32]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let inv = 1.0 / (values.len() as f64);
    let mean = values.iter().map(|&v| f64::from(v)).sum::<f64>() * inv;
    let var = values
        .iter()
        .map(|&v| {
            let d = f64::from(v) - mean;
            d * d
        })
        .sum::<f64>()
        * inv;
    var.sqrt()
}

fn estimate_mean_nnd(world: &FlockWorld) -> f64 {
    let b = world.buffers();
    let n = b.len();
    if n < 2 {
        return 0.0;
    }
    let stride = (n / 256).max(1);
    let mut sum = 0.0_f64;
    let mut samples = 0usize;
    let mut grid = world.spatial_grid().clone();
    grid.rebuild(&b.pos_x, &b.pos_y, &b.pos_z, world.params().cell_size_m);
    let mut nbr_idx = [u32::MAX; 7];
    let mut nbr_d2 = [f32::INFINITY; 7];

    for i in (0..n).step_by(stride) {
        let (Some(&qx), Some(&qy), Some(&qz)) = (b.pos_x.get(i), b.pos_y.get(i), b.pos_z.get(i))
        else {
            continue;
        };
        let found = grid.find_k_nearest(
            i,
            [qx, qy, qz],
            (&b.pos_x, &b.pos_y, &b.pos_z),
            &mut nbr_idx,
            &mut nbr_d2,
        );
        let min_d2 = nbr_d2
            .iter()
            .take(found)
            .copied()
            .fold(f32::INFINITY, f32::min);
        if min_d2.is_finite() {
            sum += f64::from(min_d2.sqrt());
            samples = samples.saturating_add(1);
        }
    }
    if samples == 0 {
        0.0
    } else {
        sum / (samples as f64)
    }
}

fn min_dist_to_pred(b: &crate::soa::AgentBuffers, pred_pos: Vec3) -> f64 {
    let mut best_d2 = f32::INFINITY;
    for ((&px, &py), &pz) in b.pos_x.iter().zip(b.pos_y.iter()).zip(b.pos_z.iter()) {
        let d2 = (Vec3::new(px, py, pz) - pred_pos).length_squared();
        if d2 < best_d2 {
            best_d2 = d2;
        }
    }
    if best_d2.is_finite() {
        f64::from(best_d2.sqrt())
    } else {
        0.0
    }
}
