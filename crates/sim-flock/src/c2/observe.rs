//! Honest perspective-filtered partial-information observer for [`crate::FlockWorld`].

mod metrics;

use glam::Vec3;

use crate::c2::engine::C2Engine;
use crate::c2::tracks::{collect_faction_sensors, deterministic_sensor_jitter};
use crate::c2::types::{CohortConfig, CohortRole, ExternalActorView, Faction, Perspective};
use crate::c2::wire::{CohortTelemetry, FactionObservationSnapshot};
use crate::soa::AgentBuffers;
use crate::world::FlockWorld;
use metrics::compute_scoped_metrics;

/// Builds an honest [`FactionObservationSnapshot`] for `perspective` with zero ground-truth leaks.
#[must_use]
pub fn observe_world(world: &FlockWorld, perspective: Perspective) -> FactionObservationSnapshot {
    let Some(engine) = world.c2() else {
        return FactionObservationSnapshot {
            step_index: world.step_index(),
            time_s: world.time_s(),
            perspective,
            state_hash_u64: world.buffers().state_hash_u64(),
            macro_metrics: world.compute_metrics(),
            cohorts: Vec::new(),
            sensed_contacts: Vec::new(),
            actors: Vec::new(),
            fields: Vec::new(),
            recent_events: Vec::new(),
            rotation_policy: None,
            turn_waves: Vec::new(),
        };
    };

    let b = world.buffers();
    let cohorts = collect_visible_cohorts(engine, b, perspective);
    let sensed_contacts = match perspective {
        Perspective::GroundTruth => Vec::new(),
        Perspective::Blue => engine.tracks_for(Faction::Blue).to_vec(),
        Perspective::Red => engine.tracks_for(Faction::Red).to_vec(),
    };
    let actors = collect_visible_actors(engine, b, perspective, world.step_index());
    let fields = collect_visible_fields(engine, perspective);
    let recent_events = collect_visible_events(engine, perspective);
    let rotation_policy = visible_rotation_policy(engine, perspective);
    let turn_waves = collect_visible_turn_waves(engine, perspective);
    let macro_metrics = compute_scoped_metrics(world, engine, perspective, &actors);

    FactionObservationSnapshot {
        step_index: world.step_index(),
        time_s: world.time_s(),
        perspective,
        state_hash_u64: b.state_hash_u64(),
        macro_metrics,
        cohorts,
        sensed_contacts,
        actors,
        fields,
        recent_events,
        rotation_policy,
        turn_waves,
    }
}

fn collect_visible_cohorts(
    engine: &C2Engine,
    b: &AgentBuffers,
    perspective: Perspective,
) -> Vec<CohortTelemetry> {
    let mut out = Vec::new();
    for cfg in engine.cohorts() {
        let visible = match perspective {
            Perspective::GroundTruth => true,
            Perspective::Blue => cfg.faction == Faction::Blue,
            Perspective::Red => cfg.faction == Faction::Red,
        };
        if visible {
            out.push(compute_cohort_telemetry(engine, cfg, b));
        }
    }
    out
}

fn compute_cohort_telemetry(
    engine: &C2Engine,
    cfg: &CohortConfig,
    b: &AgentBuffers,
) -> CohortTelemetry {
    let mut count = 0_usize;
    let mut sum_p = Vec3::ZERO;
    let mut sum_v = Vec3::ZERO;
    let mut sum_bat = 0.0_f64;
    let mut min_bat = 100.0_f32;

    for (i, &cid) in b.cohort_id.iter().enumerate() {
        if cid != cfg.cohort_id {
            continue;
        }
        let (Some(&px), Some(&py), Some(&pz), Some(&vx), Some(&vy), Some(&vz), Some(&bat)) = (
            b.pos_x.get(i),
            b.pos_y.get(i),
            b.pos_z.get(i),
            b.vel_x.get(i),
            b.vel_y.get(i),
            b.vel_z.get(i),
            b.battery_pct.get(i),
        ) else {
            continue;
        };
        count = count.wrapping_add(1);
        sum_p += Vec3::new(px, py, pz);
        sum_v += Vec3::new(vx, vy, vz);
        sum_bat += f64::from(bat);
        if bat < min_bat {
            min_bat = bat;
        }
    }

    let (centroid, mean_vel, radius_sigma, polarization, milling) = if count == 0 {
        (Vec3::from_array(cfg.goal), Vec3::ZERO, [0.0; 3], 0.0, 0.0)
    } else {
        let inv = 1.0 / (count as f32);
        let c = sum_p * inv;
        let mv = sum_v * inv;
        let (sig, pol, mill) = cohort_spread_and_order(cfg.cohort_id, c, count, b);
        (c, mv, sig, pol, mill)
    };

    let (active_count, rtb_count, reserve_count) = match cfg.role {
        CohortRole::Rtb => (0, count, 0),
        CohortRole::Reserve => (0, 0, count),
        _ => (count, 0, 0),
    };

    CohortTelemetry {
        cohort_id: cfg.cohort_id,
        label: cfg.label.clone(),
        faction: cfg.faction,
        role: cfg.role,
        count,
        active_count,
        rtb_count,
        reserve_count,
        centroid: centroid.to_array(),
        radius_sigma,
        mean_vel: mean_vel.to_array(),
        polarization,
        milling,
        mean_battery_pct: if count == 0 {
            0.0
        } else {
            (sum_bat / (count as f64)) as f32
        },
        min_battery_pct: if count == 0 { 0.0 } else { min_bat },
        rotations_rtb: engine.rotations_rtb(cfg.cohort_id),
        rotations_backfill: engine.rotations_backfill(cfg.cohort_id),
    }
}

fn cohort_spread_and_order(
    cohort_id: u8,
    centroid: Vec3,
    count: usize,
    b: &AgentBuffers,
) -> ([f32; 3], f32, f32) {
    let mut var = Vec3::ZERO;
    let mut vsum = Vec3::ZERO;
    let mut lsum = Vec3::ZERO;

    for (i, &cid) in b.cohort_id.iter().enumerate() {
        if cid != cohort_id {
            continue;
        }
        let (Some(&px), Some(&py), Some(&pz), Some(&vx), Some(&vy), Some(&vz)) = (
            b.pos_x.get(i),
            b.pos_y.get(i),
            b.pos_z.get(i),
            b.vel_x.get(i),
            b.vel_y.get(i),
            b.vel_z.get(i),
        ) else {
            continue;
        };
        let r = Vec3::new(px - centroid.x, py - centroid.y, pz - centroid.z);
        var += r * r;
        let vhat = Vec3::new(vx, vy, vz).normalize_or(Vec3::ZERO);
        vsum += vhat;
        lsum += r.normalize_or(Vec3::ZERO).cross(vhat);
    }
    let inv = 1.0 / (count.max(1) as f32);
    let sigma = [
        (var.x * inv).max(0.0).sqrt(),
        (var.y * inv).max(0.0).sqrt(),
        (var.z * inv).max(0.0).sqrt(),
    ];
    let pol = (vsum.length() * inv).clamp(0.0, 1.0);
    let mill = (lsum.length() * inv).clamp(0.0, 1.0);
    (sigma, pol, mill)
}

fn collect_visible_actors(
    engine: &C2Engine,
    b: &AgentBuffers,
    perspective: Perspective,
    step_index: u64,
) -> Vec<ExternalActorView> {
    let observer = match perspective {
        Perspective::GroundTruth => {
            return engine
                .actors()
                .iter()
                .map(|a| ExternalActorView {
                    id: a.id,
                    callsign: a.callsign.clone(),
                    faction: a.faction,
                    role: a.role,
                    pos: a.pos,
                    vel: a.vel,
                    sensor_radius_m: a.sensor_radius_m,
                    uncertainty_radius_m: 0.0,
                    active: a.active,
                })
                .collect();
        }
        Perspective::Blue => Faction::Blue,
        Perspective::Red => Faction::Red,
    };
    let sensors = collect_faction_sensors(engine, observer, b);
    let mut out = Vec::new();
    for a in engine.actors() {
        if a.faction == observer || a.faction == Faction::Neutral {
            out.push(ExternalActorView {
                id: a.id,
                callsign: a.callsign.clone(),
                faction: a.faction,
                role: a.role,
                pos: a.pos,
                vel: a.vel,
                sensor_radius_m: a.sensor_radius_m,
                uncertainty_radius_m: 0.0,
                active: a.active,
            });
            continue;
        }
        if !a.active {
            continue;
        }
        let apos = Vec3::from_array(a.pos);
        let mut best_d = f32::INFINITY;
        for &(sc, sr) in &sensors {
            let d = (apos - sc).length();
            if d <= sr && d < best_d {
                best_d = d;
            }
        }
        if best_d.is_finite() {
            let unc = 2.0 + best_d * 0.08;
            let jitter = deterministic_sensor_jitter(a.id.wrapping_add(700), step_index);
            out.push(ExternalActorView {
                id: a.id,
                callsign: format!("HOSTILE-TRACK-{}", a.id),
                faction: a.faction,
                role: a.role,
                pos: (apos + jitter * (unc * 0.25)).to_array(),
                vel: (Vec3::from_array(a.vel) + jitter * 0.8).to_array(),
                sensor_radius_m: 0.0,
                uncertainty_radius_m: unc,
                active: true,
            });
        }
    }
    out
}

fn collect_visible_fields(
    engine: &C2Engine,
    perspective: Perspective,
) -> Vec<crate::c2::types::SpatialField> {
    let observer = match perspective {
        Perspective::GroundTruth => return engine.fields().to_vec(),
        Perspective::Blue => Faction::Blue,
        Perspective::Red => Faction::Red,
    };
    engine
        .fields()
        .iter()
        .copied()
        .filter(|f| f.faction_filter.is_none() || f.faction_filter == Some(observer))
        .collect()
}

fn collect_visible_events(
    engine: &C2Engine,
    perspective: Perspective,
) -> Vec<crate::c2::types::C2Event> {
    let observer = match perspective {
        Perspective::GroundTruth => return engine.event_log().to_vec(),
        Perspective::Blue => Faction::Blue,
        Perspective::Red => Faction::Red,
    };
    engine
        .event_log()
        .iter()
        .filter(|ev| engine.event_visible_to(ev, observer))
        .cloned()
        .collect()
}

fn visible_rotation_policy(
    engine: &C2Engine,
    perspective: Perspective,
) -> Option<crate::c2::types::BatteryRotationPolicy> {
    let policy = engine.rotation_policy()?;
    match perspective {
        Perspective::GroundTruth => Some(policy.clone()),
        Perspective::Blue => engine
            .cohort(policy.reserve_cohort)
            .is_some_and(|c| c.faction == Faction::Blue)
            .then(|| policy.clone()),
        Perspective::Red => engine
            .cohort(policy.reserve_cohort)
            .is_some_and(|c| c.faction == Faction::Red)
            .then(|| policy.clone()),
    }
}

fn collect_visible_turn_waves(
    engine: &C2Engine,
    perspective: Perspective,
) -> Vec<crate::c2::types::TurnWaveImpulse> {
    let observer = match perspective {
        Perspective::GroundTruth => return engine.turn_waves().to_vec(),
        Perspective::Blue => Faction::Blue,
        Perspective::Red => Faction::Red,
    };
    engine
        .turn_waves()
        .iter()
        .copied()
        .filter(|w| match w.cohort_filter {
            None => true,
            Some(cid) => engine.cohort(cid).is_some_and(|c| c.faction == observer),
        })
        .collect()
}
