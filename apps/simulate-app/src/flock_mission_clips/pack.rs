//! Cohort-aware 3D instance packing, external hero actor silhouettes, and tapered predator
//! wake trails for mission C2 key-clip rendering.

use std::collections::VecDeque;

use glam::Vec3;
use sim_flock::{ActorRole, CohortRole, Faction, FlockWorld};
use sim_render::{FlockInstance, FlockTrailVertex};

use crate::flock_showcase::convert::{FlockVisualFrame, preset_look};

const ACTOR_TRAIL_CAPACITY: usize = 64;

/// Maintains smooth tapered wake-trail histories for active hero external actors.
#[derive(Debug, Default)]
pub struct ActorTrailStore {
    trails: Vec<(u32, VecDeque<(Vec3, Vec3)>)>,
}

impl ActorTrailStore {
    /// Appends current positions of all active actors into their rolling wake trails.
    pub fn record(&mut self, world: &FlockWorld) {
        let Some(c2) = world.c2() else {
            return;
        };
        for actor in c2.actors() {
            if !actor.active {
                continue;
            }
            let pos = Vec3::from_array(actor.pos);
            let fwd = Vec3::from_array(actor.vel).normalize_or(Vec3::X);
            if let Some((_, ring)) = self.trails.iter_mut().find(|(id, _)| *id == actor.id) {
                if ring.len() >= ACTOR_TRAIL_CAPACITY {
                    let _ = ring.pop_front();
                }
                ring.push_back((pos, fwd));
            } else {
                let mut ring = VecDeque::with_capacity(ACTOR_TRAIL_CAPACITY);
                ring.push_back((pos, fwd));
                self.trails.push((actor.id, ring));
            }
        }
    }

    fn trail_for(&self, actor_id: u32) -> Option<&VecDeque<(Vec3, Vec3)>> {
        self.trails
            .iter()
            .find(|(id, _)| *id == actor_id)
            .map(|(_, ring)| ring)
    }
}

/// Packs a C2-enabled [`FlockWorld`] into cohort-colored 3D instances, external hero actors,
/// and tapered actor wake trails.
pub fn pack_mission_frame(
    world: &FlockWorld,
    eye_m: Vec3,
    trails: &ActorTrailStore,
    out: &mut FlockVisualFrame,
) {
    let look = preset_look(world.preset());
    let is_counter_swarm = world
        .c2()
        .is_some_and(|c| c.cohorts().iter().any(|x| x.faction == Faction::Red));
    let scale_boost = if is_counter_swarm { 1.48 } else { 1.0 };
    let b = world.buffers();
    let n = b.len();

    out.instances.clear();
    out.instances.reserve(n);
    for i in 0..n {
        let (
            Some(&px),
            Some(&py),
            Some(&pz),
            Some(&vx),
            Some(&vy),
            Some(&vz),
            Some(&ux),
            Some(&uy),
            Some(&uz),
            Some(&bank),
            Some(&phase),
            Some(&agit),
            Some(&cid),
            Some(&bat),
        ) = (
            b.pos_x.get(i),
            b.pos_y.get(i),
            b.pos_z.get(i),
            b.vel_x.get(i),
            b.vel_y.get(i),
            b.vel_z.get(i),
            b.up_x.get(i),
            b.up_y.get(i),
            b.up_z.get(i),
            b.bank_rad.get(i),
            b.phase.get(i),
            b.agitation.get(i),
            b.cohort_id.get(i),
            b.battery_pct.get(i),
        )
        else {
            continue;
        };
        let fwd = Vec3::new(vx, vy, vz).normalize_or(Vec3::Z);
        let [r, g, bl] = cohort_agent_color(world, cid, bat, bank, agit, i);
        out.instances.push(FlockInstance {
            pos_rel: [px - eye_m.x, py - eye_m.y, pz - eye_m.z],
            scale: look.agent_scale * scale_boost * size_jitter(i),
            forward: fwd.to_array(),
            bank_rad: 0.0,
            up: [ux, uy, uz],
            phase,
            color_rgba: [r, g, bl, 1.0],
        });
    }

    pack_external_actors(world, eye_m, look.predator_scale, trails, out);
}

fn pack_external_actors(
    world: &FlockWorld,
    eye_m: Vec3,
    base_scale: f32,
    trails: &ActorTrailStore,
    out: &mut FlockVisualFrame,
) {
    out.predators.clear();
    out.trails.clear();
    let Some(c2) = world.c2() else {
        return;
    };
    for actor in c2.actors() {
        if !actor.active {
            continue;
        }
        let pos = Vec3::from_array(actor.pos);
        let vel = Vec3::from_array(actor.vel);
        let fwd = vel.normalize_or(Vec3::X);
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = right.cross(fwd).normalize_or(Vec3::Y);
        let (scale, col, trail_rgb) = match actor.role {
            ActorRole::Predator => (
                base_scale * 1.45,
                [0.92, 0.14, 0.10, 1.0],
                [0.98, 0.24, 0.14],
            ),
            ActorRole::Shepherd => (
                base_scale * 1.15,
                [0.16, 0.88, 0.96, 1.0],
                [0.22, 0.86, 0.96],
            ),
            ActorRole::Camera => (
                base_scale * 0.95,
                [0.96, 0.92, 0.44, 1.0],
                [0.96, 0.90, 0.42],
            ),
        };
        out.predators.push(FlockInstance {
            pos_rel: (pos - eye_m).to_array(),
            scale,
            forward: fwd.to_array(),
            bank_rad: 0.0,
            up: up.to_array(),
            phase: world.time_s() * 8.0,
            color_rgba: col,
        });
        if let Some(ring) = trails.trail_for(actor.id) {
            append_actor_trail(ring, eye_m, trail_rgb, &mut out.trails);
        }
    }
}

fn cohort_agent_color(
    world: &FlockWorld,
    cohort_id: u8,
    battery_pct: f32,
    bank: f32,
    agit: f32,
    idx: usize,
) -> [f32; 3] {
    let jitter = (((idx as u32).wrapping_mul(1_597_334_677) >> 24) as f32 / 255.0) - 0.5;
    let Some(cfg) = world.c2().and_then(|c| c.cohort(cohort_id)) else {
        return [0.12, 0.22, 0.34];
    };
    let wave = agit.clamp(0.0, 1.0);
    let crest = ((bank.abs() - 0.16) / 0.55).clamp(0.0, 1.0);
    match (cfg.faction, cfg.role) {
        (Faction::Red, _) => [
            0.78 + 0.18 * wave + 0.04 * jitter,
            0.16 + 0.16 * crest + 0.03 * jitter,
            0.12 + 0.06 * jitter,
        ],
        (Faction::Blue, CohortRole::Rtb) => {
            // Warm amber-gold for low-battery RTB stream heading back to recharge.
            let low = (1.0 - (battery_pct / 100.0)).clamp(0.0, 1.0);
            [
                0.92 + 0.05 * jitter,
                0.56 - 0.18 * low + 0.04 * jitter,
                0.10 + 0.04 * jitter,
            ]
        }
        (Faction::Blue, CohortRole::Reserve) => {
            // Crisp emerald-teal for charged Reserve agents ready for backfill.
            [
                0.12 + 0.04 * jitter,
                0.76 + 0.10 * crest + 0.04 * jitter,
                0.56 + 0.06 * jitter,
            ]
        }
        (Faction::Blue, CohortRole::Flank) => {
            // Bright electric cyan for Transfer X% flanking split lobe.
            [
                0.14 + 0.20 * crest + 0.04 * jitter,
                0.78 + 0.14 * wave + 0.04 * jitter,
                0.96 + 0.03 * jitter,
            ]
        }
        (Faction::Blue, CohortRole::FilmingTarget) => {
            // Dusk starling murmuration with bronze-amber travelling ISM wave crest.
            [
                0.055 + 0.42 * crest + 0.008 * jitter,
                0.058 + 0.20 * crest + 0.008 * jitter,
                0.105 + 0.08 * crest + 0.010 * jitter,
            ]
        }
        _ => {
            // Blue Main effort: rich cobalt/sky blue flashing bright white-cyan on evasion wave.
            [
                0.10 + 0.34 * wave + 0.03 * jitter,
                0.38 + 0.28 * wave + 0.12 * crest + 0.03 * jitter,
                0.86 + 0.10 * crest + 0.04 * jitter,
            ]
        }
    }
}

fn size_jitter(idx: usize) -> f32 {
    let h = ((idx as u32).wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
    0.88 + h * 0.24
}

fn append_actor_trail(
    ring: &VecDeque<(Vec3, Vec3)>,
    eye_m: Vec3,
    rgb: [f32; 3],
    out: &mut Vec<FlockTrailVertex>,
) {
    let len = ring.len();
    if len < 2 {
        return;
    }
    let denom = len.saturating_sub(1).max(1) as f32;
    let mut prev: Option<(Vec3, Vec3, [f32; 4])> = None;
    for (i, &(pos, fwd)) in ring.iter().enumerate() {
        let life = (i as f32 / denom).clamp(0.0, 1.0);
        let rel = pos - eye_m;
        let to_cam = (-rel).normalize_or(Vec3::Y);
        let side = fwd.cross(to_cam).normalize_or(Vec3::Z);
        let half_w = 0.44 * (0.15 + 0.85 * life);
        let col = [rgb[0], rgb[1], rgb[2], 0.62 * life * life];
        let left = rel - side * half_w;
        let right = rel + side * half_w;
        if let Some((pl, pr, pcol)) = prev {
            out.push(FlockTrailVertex {
                pos_rel: pl.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: pr.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: right.to_array(),
                color_rgba: col,
            });
            out.push(FlockTrailVertex {
                pos_rel: pl.to_array(),
                color_rgba: pcol,
            });
            out.push(FlockTrailVertex {
                pos_rel: right.to_array(),
                color_rgba: col,
            });
            out.push(FlockTrailVertex {
                pos_rel: left.to_array(),
                color_rgba: col,
            });
        }
        prev = Some((left, right, col));
    }
}
