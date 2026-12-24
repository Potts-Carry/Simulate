//! Lookup grid that tells the shaders which clouds are near a point.

use glam::DVec3;

use super::{
    STAGES, Stage, axes,
    cells::{self, Cloud, Region, Sky},
};

/// Squares along one side of the grid.
pub(super) const SIDE: u32 = 192;
/// Clouds listed for one square, the largest first.
pub(super) const LAYERS: u32 = 16;
/// Edge of a square.
pub(super) const SQUARE_M: f64 = 1_000.0;
/// Resolution and offset of a packed position.
const POSITION_M: f64 = 3.0;
const MARGIN_M: f64 = 2_300.0;
/// The shader bends each cloud by up to this much.
const BEND_M: f64 = 90.0;

/// Clouds around one point of the globe, in the plane that touches it there.
#[derive(Clone, Debug)]
pub(super) struct Table {
    pub(super) centre: DVec3,
    pub(super) planet_m: f64,
    pub(super) sky: Sky,
    pub(super) texels: Vec<[u32; 2]>,
}

fn half_m() -> f64 {
    0.5 * f64::from(SIDE) * SQUARE_M
}

// Position in steps of three metres, then a mark, the stage, the bearing and the size.
fn pack(at: [f64; 2], cloud: &Cloud) -> [u32; 2] {
    let [x, y] = at.map(|v| ((v + MARGIN_M) / POSITION_M).round().clamp(0.0, 65_535.0) as u32);
    let turn = (f64::from(cloud.turn).rem_euclid(1.0) * 1_024.0) as u32;
    let scale = (f64::from(cloud.scale) * 2_048.0)
        .round()
        .clamp(1.0, 4_095.0) as u32;
    let stage = (cloud.stage as u32).min(7);
    [
        x | (y << 16),
        1 | (stage << 1) | (turn.min(1_023) << 4) | (scale << 14),
    ]
}

impl Table {
    pub(super) fn new(centre: DVec3, planet_m: f64, sky: Sky, stages: [Stage; STAGES]) -> Self {
        let region = Region {
            centre,
            planet_m,
            reach_m: 1.45 * half_m(),
        };
        let mut clouds = cells::clouds(&region, sky, stages);
        let height = |c: &Cloud| {
            let shape = stages.get(c.stage).copied().unwrap_or_default();
            shape.top_m * c.scale
        };
        clouds.sort_by(|a, b| height(b).total_cmp(&height(a)));
        let [east, north, _] = axes(centre);
        let cells = (SIDE * SIDE) as usize;
        let mut texels = vec![[0; 2]; cells * LAYERS as usize];
        let mut used = vec![0_usize; cells];
        for cloud in &clouds {
            let shape = stages.get(cloud.stage).copied().unwrap_or_default();
            let reach = f64::from(shape.reach_m * cloud.scale) + BEND_M;
            let at = [east, north].map(|axis| cloud.place.dot(axis) * planet_m + half_m());
            let word = pack(at, cloud);
            for cell in squares(at, reach) {
                let Some(count) = used.get_mut(cell) else {
                    continue;
                };
                if let Some(slot) = texels
                    .get_mut(*count * cells + cell)
                    .filter(|_| *count < LAYERS as usize)
                {
                    *slot = word;
                    *count = count.wrapping_add(1);
                }
            }
        }
        Self {
            centre,
            planet_m,
            sky,
            texels,
        }
    }

    /// True while a viewer at `place` can keep using this table.
    pub(super) fn serves(&self, place: DVec3, planet_m: f64, sky: Sky) -> bool {
        const WANDER_M: f64 = 6_000.0;
        self.planet_m == planet_m
            && self.sky == sky
            && self.centre.distance(place) * planet_m < WANDER_M
    }

    /// Rows that take a point relative to the viewer to metres from the corner of the grid.
    pub(super) fn rows(&self, basis: [DVec3; 3], viewer: DVec3) -> [[f32; 4]; 2] {
        let [east, north, _] = axes(self.centre);
        [east, north].map(|axis| {
            let [x, y, z] = basis.map(|v| v.dot(axis) as f32);
            [x, y, z, (viewer.dot(axis) + half_m()) as f32]
        })
    }
}

// Indices of the squares that a disc touches.
fn squares(at: [f64; 2], reach: f64) -> impl Iterator<Item = usize> {
    let side = f64::from(SIDE);
    let [cols, rows] = at.map(|v| {
        let first = ((v - reach) / SQUARE_M).floor().clamp(0.0, side) as u32;
        let end = ((v + reach) / SQUARE_M).ceil().clamp(0.0, side) as u32;
        first..end
    });
    let [x, y] = at;
    rows.flat_map(move |j| cols.clone().map(move |i| (i, j)))
        .filter(move |&(i, j)| {
            let gap = |k: u32, v: f64| {
                let from = f64::from(k) * SQUARE_M;
                (from - v).max(v - from - SQUARE_M).max(0.0)
            };
            gap(i, x).hypot(gap(j, y)) <= reach
        })
        .map(|(i, j)| (j * SIDE + i) as usize)
}

#[cfg(test)]
mod tests;
