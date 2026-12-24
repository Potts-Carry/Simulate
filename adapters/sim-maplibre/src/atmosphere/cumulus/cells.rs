//! Fixed places on the globe where cumulus clouds can grow.
//!
//! Each face of a cube around the planet carries a square grid. A cell owns at most one
//! group of clouds at a time, and its position, size and age come from a hash of the cell.
//! Every viewer therefore finds the same clouds in the same places, with no seam and no pole.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use glam::DVec3;

use super::STAGES;

/// Weather that decides how many clouds there are and how far they climb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sky {
    /// Share of the ground under cloud.
    pub(super) cover: f32,
    /// Height of the layer above the condensation level.
    pub(super) depth_m: f32,
}

/// One simulated cloud at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cloud {
    /// Direction from the centre of the planet.
    pub(super) place: DVec3,
    /// Age of the simulated cloud, from a fresh heap to a tall tower.
    pub(super) stage: usize,
    /// Size relative to the simulation.
    pub(super) scale: f32,
    /// Bearing, as a share of a full turn.
    pub(super) turn: f32,
}

/// The circle of sky to fill with clouds.
#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    pub(super) centre: DVec3,
    pub(super) planet_m: f64,
    pub(super) reach_m: f64,
}

/// Spacing of the large groups in a layer as deep as the simulated one.
const GROUP_M: f64 = 3_900.0;
/// Independent grids. A nearly closed sky needs more than one group in a cell.
const SHEETS: u64 = 3;
/// Share of the cover that single small heaps provide.
const HEAP_SHARE: f64 = 0.26;

struct Site {
    place: DVec3,
    // The grid is denser away from the middle of a face. Thin it out by the same amount.
    area: f64,
    seed: u64,
}

fn scramble(value: u64) -> u64 {
    let a = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let b = (a ^ (a >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    b ^ (b >> 31)
}

fn combine(seed: u64, value: u64) -> u64 {
    scramble(
        seed ^ value
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .wrapping_add(0x2545_f491_4f6c_dd1d),
    )
}

fn draws(seed: u64, salt: u64) -> [f64; 4] {
    let bits = combine(seed, salt);
    [0_u32, 16, 32, 48].map(|shift| ((bits >> shift) & 0xffff) as f64 / 65_536.0)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn ease(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Smooth random field in space, between zero and one.
fn undulation(p: DVec3) -> f64 {
    let base = p.floor();
    let t = (p - base).map(|x| x * x * (3.0 - 2.0 * x));
    let at = |x: f64, y: f64, z: f64| {
        let c = base + DVec3::new(x, y, z);
        let seed = [c.x, c.y, c.z]
            .into_iter()
            .fold(7, |seed, v| combine(seed, (v as i64).cast_unsigned()));
        draws(seed, 5).first().copied().unwrap_or(0.5)
    };
    let row = |y, z| mix(at(0.0, y, z), at(1.0, y, z), t.x);
    let sheet = |z| mix(row(0.0, z), row(1.0, z), t.y);
    mix(sheet(0.0), sheet(1.0), t.z)
}

/// Clouds gather in groups with open lanes between them.
fn grouping(at_m: DVec3) -> f64 {
    let wide = undulation(at_m / 23_000.0);
    let near = undulation(at_m / 9_500.0 + DVec3::splat(41.0));
    ease(0.28, 0.72, 0.60 * wide + 0.40 * near)
}

/// Calls `visit` for every cell with its site inside the region.
fn visit_sites(region: &Region, spacing_m: f64, sheet: u64, mut visit: impl FnMut(Site)) {
    let count = (FRAC_PI_2 * region.planet_m / spacing_m).round().max(1.0);
    // One step on the grid is at least 0.7 of the nominal distance.
    let span = region.reach_m / region.planet_m / 0.7;
    let nearest = (region.reach_m / region.planet_m).cos();
    for face in 0..6_u64 {
        let turned = |v: DVec3| match face / 2 {
            0 => DVec3::new(v.y, v.z, v.x),
            1 => DVec3::new(v.z, v.x, v.y),
            _ => v,
        };
        let restored = |v: DVec3| match face / 2 {
            0 => DVec3::new(v.z, v.x, v.y),
            1 => DVec3::new(v.y, v.z, v.x),
            _ => v,
        };
        let side = if face % 2 == 0 { 1.0 } else { -1.0 };
        let local = turned(region.centre);
        let depth = local.z * side;
        if depth < 0.5 {
            continue;
        }
        let cells = |v: f64| {
            let a = (v / depth).atan();
            let index = |x: f64| ((x + FRAC_PI_4) / FRAC_PI_2 * count).floor();
            let first = index(a - span).max(0.0) as u64;
            let end = index(a + span).min(count - 1.0) + 1.0;
            first..end.max(0.0) as u64
        };
        for (i, j) in cells(local.x).flat_map(|i| cells(local.y).map(move |j| (i, j))) {
            let seed = [face, i, j, sheet, count as u64]
                .into_iter()
                .fold(3, combine);
            let [x, y, _, _] = draws(seed, 1);
            let angle = |k: u64, r: f64| {
                ((k as f64 + 0.5 + 0.8 * (r - 0.5)) / count * FRAC_PI_2 - FRAC_PI_4).tan()
            };
            let (u, v) = (angle(i, x), angle(j, y));
            let square = 1.0 + u * u + v * v;
            let place = restored(DVec3::new(u, v, side) / square.sqrt());
            if place.dot(region.centre) >= nearest {
                let area = (1.0 + u * u) * (1.0 + v * v) / (square * square.sqrt());
                visit(Site { place, area, seed });
            }
        }
    }
}

fn beside(place: DVec3, bearing: f64, distance_rad: f64) -> DVec3 {
    let [east, north, _] = super::axes(place);
    let (sin, cos) = (bearing * std::f64::consts::TAU).sin_cos();
    (place + (east * cos + north * sin) * distance_rad).normalize()
}

/// The growth stages in this layer and their size.
#[derive(Clone, Copy)]
struct Growth {
    stages: [super::Stage; STAGES],
    depth_m: f64,
    oldest: f64,
    spacing: f64,
}

impl Growth {
    fn new(stages: [super::Stage; STAGES], depth_m: f32) -> Self {
        let depth_m = f64::from(depth_m).max(150.0);
        let reached = stages
            .iter()
            .filter(|s| f64::from(s.top_m) < 1.45 * depth_m);
        let deepest = stages
            .iter()
            .map(|s| f64::from(s.top_m))
            .fold(0.0, f64::max);
        // Shallow clouds are narrow and stand closer together. Move in steps, so that a
        // small change in the forecast does not rearrange the whole sky.
        let ratio = (depth_m / (0.8 * deepest)).sqrt().clamp(0.36, 1.0);
        Self {
            stages,
            depth_m,
            oldest: reached.count().saturating_sub(1) as f64,
            spacing: ((ratio.log2() * 4.0).round() / 4.0).exp2(),
        }
    }

    fn stage(&self, stage: f64) -> (usize, super::Stage) {
        let index = stage.clamp(0.0, self.oldest) as usize;
        (index, self.stages.get(index).copied().unwrap_or_default())
    }

    // A tower and the younger heaps that build its shoulders. The shoulders are wide and most
    // groups stay low: a crowd of narrow towers looks artificial.
    fn group(&self, site: &Site, planet_m: f64, crowd: f64, grown: f64) -> [Cloud; 3] {
        let [age, girth, height, turn] = draws(site.seed, 2);
        let [bearing, gap, near, far] = draws(site.seed, 3);
        let climb = age.powf(2.4) * mix(0.45, 1.25, crowd);
        let (stage, shape) = self.stage((1.0 + self.oldest * climb).floor());
        let room = mix(0.55, 0.98, height) * self.depth_m / f64::from(shape.top_m).max(1.0);
        let scale = mix(0.80, 1.35, girth).min(room) * grown;
        let step = scale * mix(750.0, 1_150.0, gap) / planet_m;
        let cloud = |place, stage, scale: f64, turn: f64| Cloud {
            place,
            stage,
            scale: scale.min(1.9) as f32,
            turn: turn as f32,
        };
        // A shoulder may widen until it reaches the top of the layer.
        let shoulder = |stage: usize, widen: f64| {
            let (_, shape) = self.stage(stage as f64);
            (scale * widen).min(1.1 * self.depth_m / f64::from(shape.top_m).max(1.0))
        };
        let older = self.stage(1.0).0.min(stage);
        [
            cloud(site.place, stage, scale, turn),
            cloud(
                beside(site.place, bearing, step),
                older,
                shoulder(older, mix(1.05, 1.45, near)),
                gap,
            ),
            cloud(
                beside(site.place, bearing + 0.25, 0.9 * step),
                0,
                shoulder(0, mix(1.10, 1.55, far)),
                girth,
            ),
        ]
    }

    fn heap(&self, site: &Site, grown: f64) -> Cloud {
        let [size, age, turn, _] = draws(site.seed, 2);
        let (stage, shape) = self.stage((age * 1.35).floor());
        let room = self.depth_m / f64::from(shape.top_m).max(1.0);
        Cloud {
            place: site.place,
            stage,
            scale: (mix(0.22, 0.85, size * size).min(room) * grown) as f32,
            turn: turn as f32,
        }
    }

    fn footprint_m2(&self, cloud: &Cloud) -> f64 {
        let (_, shape) = self.stage(cloud.stage as f64);
        f64::from(shape.area_m2 * cloud.scale * cloud.scale)
    }

    // Share of a shoulder that the tower does not cover, taking both for discs.
    fn outside(&self, tower: &Cloud, cloud: &Cloud, gap_m: f64) -> f64 {
        let [wide, narrow] = [tower, cloud].map(|c| (self.footprint_m2(c) / PI).sqrt().max(1.0));
        ((gap_m + narrow - wide) / (2.0 * narrow)).clamp(0.0, 1.0)
    }

    // Mean ground area under one group and under one heap.
    fn mean_area_m2(&self) -> [f64; 2] {
        const SAMPLES: u64 = 512;
        const PLANET_M: f64 = 6.4e6;
        let mut sum = [0.0; 2];
        for k in 0..SAMPLES {
            let site = Site {
                place: DVec3::X,
                area: 1.0,
                seed: combine(11, k),
            };
            let crowd = draws(site.seed, 9).first().copied().unwrap_or(0.5);
            let [group, heap] = &mut sum;
            let clouds = self.group(&site, PLANET_M, crowd, 1.0);
            let [tower, shoulders @ ..] = &clouds;
            *group += self.footprint_m2(tower);
            for cloud in shoulders {
                let gap = tower.place.distance(cloud.place) * PLANET_M;
                *group += self.footprint_m2(cloud) * self.outside(tower, cloud, gap);
            }
            *heap += self.footprint_m2(&self.heap(&site, 1.0));
        }
        sum.map(|total| (total / SAMPLES as f64).max(1.0))
    }
}

/// Lists every cloud in the region.
pub(super) fn clouds(region: &Region, sky: Sky, stages: [super::Stage; STAGES]) -> Vec<Cloud> {
    let growth = Growth::new(stages, sky.depth_m);
    let [group_m2, heap_m2] = growth.mean_area_m2();
    // Clouds land on top of each other at random, so cover rises more slowly than their
    // number. Solve for the number that leaves the right share of open sky.
    let open = -(1.0 - f64::from(sky.cover).clamp(0.0, 0.97)).ln();
    // From the ground the sides of the clouds hide sky as well, until the gaps have closed.
    let wanted = open * mix(0.65, 1.03, ease(1.05, 1.90, open));
    let mut found = Vec::new();
    let sorts = [
        (
            GROUP_M * growth.spacing,
            (1.0 - HEAP_SHARE) / group_m2,
            0_u64,
        ),
        (0.49 * GROUP_M * growth.spacing, HEAP_SHARE / heap_m2, 64),
    ];
    for (spacing_m, per_m2, salt) in sorts {
        let load = wanted * per_m2 * spacing_m * spacing_m;
        for sheet in 0..SHEETS {
            visit_sites(region, spacing_m, sheet + salt, |site| {
                let crowd = grouping(site.place * region.planet_m);
                let share = load * site.area * mix(0.30, 1.70, crowd) - sheet as f64;
                let [lot, ..] = draws(site.seed, 4);
                // A cloud grows from nothing as the cover rises instead of popping in.
                let grown = ease(0.0, 0.10, share - lot).sqrt();
                if grown < 0.2 {
                    return;
                }
                if salt == 0 {
                    found.extend(growth.group(&site, region.planet_m, crowd, grown));
                } else {
                    found.push(growth.heap(&site, grown));
                }
            });
        }
    }
    found
}

#[cfg(test)]
mod tests;
