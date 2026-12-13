//! Terrain casters for the local sunlight map. A forest on a hillside
//! must cast one continuous shadow up to the silhouette of the ridge.
//! Reuse available elevation tiles, including the terrain behind the eye.
//! No new DEM requests or changes to the physical surface are needed.

mod mesh;

use super::surface::{Revision, Surface};
use crate::{pose::sphere_enu_basis, water::SlotWaterFrame};
use glam::{DMat3, DVec3};
use maplibre::{
    coords::{WorldTileCoords, ZoomLevel},
    tcs::tiles::Tiles,
    terrain::TerrainCoverageIndex,
};
pub(super) use mesh::{Buffer, LAYOUT};
use std::collections::BTreeMap;

const STEPS: u16 = 32;
const SIDE: u16 = STEPS + 1;
const VERTICES: u32 = SIDE as u32 * SIDE as u32;
const INDICES: u32 = 6 * STEPS as u32 * STEPS as u32;

struct Patch {
    revision: Revision,
    origin: DVec3,
    points: Vec<[f32; 3]>,
    vertices: Option<wgpu::Buffer>,
    min: f64,
    max: f64,
    touched: u64,
}

impl Patch {
    fn sample(tile: WorldTileCoords, surface: &Surface<'_>) -> Self {
        let n = 2.0_f64.powi(i32::from(u8::from(tile.z)));
        // Both ENU subtraction and this globe-space subtraction stay in f64.
        let origin = surface
            .sample([(f64::from(tile.x) + 0.5) / n, (f64::from(tile.y) + 0.5) / n])
            .0;
        let mut points = Vec::with_capacity(VERTICES as usize);
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for y in 0..=STEPS {
            let v = (f64::from(tile.y) + f64::from(y) / f64::from(STEPS)) / n;
            for x in 0..=STEPS {
                let u = (f64::from(tile.x) + f64::from(x) / f64::from(STEPS)) / n;
                let (p, h) = surface.sample([u, v]);
                min = min.min(h);
                max = max.max(h);
                points.push((p - origin).as_vec3().to_array());
            }
        }
        Self {
            revision: surface.revision(),
            origin,
            vertices: None,
            points,
            min,
            max,
            touched: 0,
        }
    }
}

#[derive(Default)]
pub(super) struct Relief {
    patches: BTreeMap<WorldTileCoords, Patch>,
    epoch: u64,
}

impl Relief {
    pub(super) fn prepare(
        &mut self,
        frame: &SlotWaterFrame,
        coverage: &TerrainCoverageIndex,
        tiles: &Tiles,
        renderer: &maplibre::render::Renderer,
        batch: &mut Buffer,
    ) {
        batch.clear();
        let stamp = &frame.stamp;
        let a = stamp.anchor;
        if frame.sun_enu.z < 0.01
            || a.altitude_msl_m > coverage.max_elevation() + 500.0
            || a.lat_deg.abs() > 85.05
        {
            self.patches.clear();
            return;
        }
        let radius = stamp.render_body.radius_meters;
        let [east, north, up] = sphere_enu_basis(a.lat_deg, a.lon_deg);
        let basis = DMat3::from_cols(east, north, up).transpose();
        let origin = up * (radius + a.altitude_msl_m);
        self.epoch = self.epoch.wrapping_add(1);
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for tile in footprint(frame) {
            let Some(surface) = Surface::get(tile, coverage, tiles, radius) else {
                continue;
            };
            let patch = self
                .patches
                .entry(tile)
                .or_insert_with(|| Patch::sample(tile, &surface));
            if !patch.revision.matches(&surface) {
                *patch = Patch::sample(tile, &surface);
            }
            patch.touched = self.epoch;
            if patch.max < a.altitude_msl_m - 490.0 || patch.min > a.altitude_msl_m + 1500.0 {
                continue;
            }
            min = min.min(patch.min);
            max = max.max(patch.max);
        }
        self.patches
            .retain(|_, p| self.epoch.wrapping_sub(p.touched) < 3);
        if max - min < 4.0 {
            return;
        }
        for patch in self.patches.values_mut() {
            if patch.touched == self.epoch && patch.min <= max && patch.max >= min {
                batch.push(renderer, patch, basis, origin);
            }
        }
        batch.upload(renderer);
    }
}

// The shadow receiver fades within 475 m. Extend the search along the
// sun vector for casters, keeping horizontal sample spacing near 10 m.
fn footprint(frame: &SlotWaterFrame) -> impl Iterator<Item = WorldTileCoords> {
    let a = frame.stamp.anchor;
    let lat = a.lat_deg.to_radians();
    let circumference = std::f64::consts::TAU * frame.stamp.render_body.radius_meters * lat.cos();
    let z = (circumference / 300.0).log2().round().clamp(13.0, 17.0) as u8;
    let n = 1_i32 << z;
    let span = circumference / f64::from(n);
    let sun = frame.sun_enu;
    let x = (a.lon_deg / 360.0 + 0.5) * f64::from(n);
    let y = (0.5 - lat.tan().asinh() / std::f64::consts::TAU) * f64::from(n);
    let range = move |center: f64, dir: f64| {
        let far = center + 780.0 * dir / span;
        let lo = (center.min(far) - 480.0 / span).floor() as i32;
        let hi = (center.max(far) + 480.0 / span).floor() as i32;
        lo..=hi
    };
    let xs = range(x, sun.x);
    range(y, -sun.y)
        .filter(move |v| (0..n).contains(v))
        .flat_map(move |y| {
            xs.clone().map(move |x| WorldTileCoords {
                x: x.rem_euclid(n),
                y,
                z: ZoomLevel::new(z),
            })
        })
}

fn indices() -> Vec<u16> {
    let mut indices = Vec::with_capacity(INDICES as usize);
    for y in 0..STEPS {
        for x in 0..STEPS {
            let i = y * SIDE + x;
            let j = i + SIDE;
            indices.extend([i, j, i + 1, i + 1, j, j + 1]);
        }
    }
    indices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_cells_cover_the_grid_without_addressing_adjacent_patches() {
        let mesh = indices();
        assert_eq!(mesh.len(), INDICES as usize);
        for &[a, b, c] in mesh.as_chunks::<3>().0 {
            let edge = |i: u16| {
                (
                    i32::from(i % SIDE) - i32::from(a % SIDE),
                    i32::from(i / SIDE) - i32::from(a / SIDE),
                )
            };
            let ((x, y), (u, v)) = (edge(b), edge(c));
            assert_eq!(x * v - y * u, -1);
            assert!([a, b, c].into_iter().all(|i| u32::from(i) < VERTICES));
        }
    }
}
