//! Collective-motion metrics limited to what one faction may know about itself.

use glam::Vec3;

use crate::c2::engine::C2Engine;
use crate::c2::types::{ExternalActorView, Faction, Perspective};
use crate::metrics::FlockMetrics;
use crate::soa::AgentBuffers;
use crate::world::FlockWorld;

/// Collective metrics over the observer's own agents only, or over everyone for ground truth.
pub(super) fn compute_scoped_metrics(
    world: &FlockWorld,
    engine: &C2Engine,
    perspective: Perspective,
    visible_actors: &[ExternalActorView],
) -> FlockMetrics {
    let observer = match perspective {
        Perspective::GroundTruth => return world.compute_metrics(),
        Perspective::Blue => Faction::Blue,
        Perspective::Red => Faction::Red,
    };
    let b = world.buffers();
    let mut indices = Vec::new();
    for (i, &cid) in b.cohort_id.iter().enumerate() {
        if engine.cohort(cid).is_some_and(|c| c.faction == observer) {
            indices.push(i);
        }
    }
    if indices.is_empty() {
        return FlockMetrics {
            polarization: 0.0,
            milling_rotation: 0.0,
            mean_nearest_neighbor_m: 0.0,
            mean_speed_mps: 0.0,
            bank_stddev_rad: 0.0,
            bounding_extent_m: [0.0; 3],
            predator_vacuole_radius_m: None,
            state_hash_u64: b.state_hash_u64(),
        };
    }

    let (min_p, max_p, centroid) = scoped_bounds_centroid(b, &indices);
    let (pol, mill, speed, bank_std) = scoped_order_and_bank(b, &indices, centroid);
    let vacuole = visible_actors
        .iter()
        .find(|a| a.active && a.role == crate::c2::types::ActorRole::Predator)
        .map(|pred| scoped_min_dist(b, &indices, Vec3::from_array(pred.pos)));

    FlockMetrics {
        polarization: pol,
        milling_rotation: mill,
        mean_nearest_neighbor_m: scoped_mean_spacing(b, &indices),
        mean_speed_mps: speed,
        bank_stddev_rad: bank_std,
        bounding_extent_m: [
            f64::from(max_p.x - min_p.x),
            f64::from(max_p.y - min_p.y),
            f64::from(max_p.z - min_p.z),
        ],
        predator_vacuole_radius_m: vacuole,
        state_hash_u64: b.state_hash_u64(),
    }
}

fn scoped_bounds_centroid(b: &AgentBuffers, indices: &[usize]) -> (Vec3, Vec3, Vec3) {
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    let mut sum = [0.0_f64; 3];
    for &i in indices {
        if let (Some(&px), Some(&py), Some(&pz)) = (b.pos_x.get(i), b.pos_y.get(i), b.pos_z.get(i))
        {
            let p = Vec3::new(px, py, pz);
            min_p = min_p.min(p);
            max_p = max_p.max(p);
            sum[0] += f64::from(px);
            sum[1] += f64::from(py);
            sum[2] += f64::from(pz);
        }
    }
    let inv = 1.0 / (indices.len().max(1) as f64);
    let centroid = Vec3::new(
        (sum[0] * inv) as f32,
        (sum[1] * inv) as f32,
        (sum[2] * inv) as f32,
    );
    (min_p, max_p, centroid)
}

fn scoped_order_and_bank(
    b: &AgentBuffers,
    indices: &[usize],
    centroid: Vec3,
) -> (f64, f64, f64, f64) {
    let mut vsum = [0.0_f64; 3];
    let mut lsum = [0.0_f64; 3];
    let mut speed_sum = 0.0_f64;
    let mut bank_sum = 0.0_f64;
    for &i in indices {
        let (Some(&px), Some(&py), Some(&pz), Some(&vx), Some(&vy), Some(&vz), Some(&bk)) = (
            b.pos_x.get(i),
            b.pos_y.get(i),
            b.pos_z.get(i),
            b.vel_x.get(i),
            b.vel_y.get(i),
            b.vel_z.get(i),
            b.bank_rad.get(i),
        ) else {
            continue;
        };
        let v = Vec3::new(vx, vy, vz);
        let spd = v.length();
        speed_sum += f64::from(spd);
        bank_sum += f64::from(bk);
        let vhat = if spd > 1e-5 { v / spd } else { Vec3::ZERO };
        vsum[0] += f64::from(vhat.x);
        vsum[1] += f64::from(vhat.y);
        vsum[2] += f64::from(vhat.z);
        let rhat =
            Vec3::new(px - centroid.x, py - centroid.y, pz - centroid.z).normalize_or(Vec3::ZERO);
        let cross = rhat.cross(vhat);
        lsum[0] += f64::from(cross.x);
        lsum[1] += f64::from(cross.y);
        lsum[2] += f64::from(cross.z);
    }
    let inv = 1.0 / (indices.len().max(1) as f64);
    let mean_bank = bank_sum * inv;
    let mut var_bank = 0.0_f64;
    for &i in indices {
        if let Some(&bk) = b.bank_rad.get(i) {
            let d = f64::from(bk) - mean_bank;
            var_bank += d * d;
        }
    }
    let pol =
        ((vsum[0] * vsum[0] + vsum[1] * vsum[1] + vsum[2] * vsum[2]).sqrt() * inv).clamp(0.0, 1.0);
    let mill =
        ((lsum[0] * lsum[0] + lsum[1] * lsum[1] + lsum[2] * lsum[2]).sqrt() * inv).clamp(0.0, 1.0);
    (pol, mill, speed_sum * inv, (var_bank * inv).sqrt())
}

/// Mean distance from a sample of the faction's own agents to their nearest own neighbour.
fn scoped_mean_spacing(b: &AgentBuffers, indices: &[usize]) -> f64 {
    const SAMPLES: usize = 96;
    let at = |i: usize| {
        let (x, y, z) = (b.pos_x.get(i)?, b.pos_y.get(i)?, b.pos_z.get(i)?);
        Some(Vec3::new(*x, *y, *z))
    };
    let own: Vec<Vec3> = indices.iter().filter_map(|&i| at(i)).collect();
    let stride = own.len().div_ceil(SAMPLES).max(1);
    let (mut sum, mut samples) = (0.0_f64, 0_u32);
    for (i, &p) in own.iter().enumerate().step_by(stride) {
        let nearest_sq = own
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .map(|(_, &q)| p.distance_squared(q))
            .fold(f32::INFINITY, f32::min);
        if nearest_sq.is_finite() {
            sum += f64::from(nearest_sq.sqrt());
            samples = samples.saturating_add(1);
        }
    }
    sum / f64::from(samples.max(1))
}

fn scoped_min_dist(b: &AgentBuffers, indices: &[usize], pred_pos: Vec3) -> f64 {
    let mut best_d2 = f32::INFINITY;
    for &i in indices {
        if let (Some(&px), Some(&py), Some(&pz)) = (b.pos_x.get(i), b.pos_y.get(i), b.pos_z.get(i))
        {
            let d2 = (Vec3::new(px, py, pz) - pred_pos).length_squared();
            if d2 < best_d2 {
                best_d2 = d2;
            }
        }
    }
    if best_d2.is_finite() {
        f64::from(best_d2.sqrt())
    } else {
        0.0
    }
}
