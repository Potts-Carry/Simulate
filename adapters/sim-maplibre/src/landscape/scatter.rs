//! Stable tree positions in the vector tile grid. Each rendered DEM footprint
//! owns a disjoint range of cells, even while adjacent terrain changes LOD.

use crate::{
    ConformalFrameStamp, clip_from_anchor_enu, landcover::COVER_SIDE, pose::sphere_enu_basis,
    water::WATER_TILE_ZOOM,
};
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DVec3, Vec3};
use maplibre::{tcs::tiles::Tiles, terrain::TerrainCoverageIndex};
use std::collections::BTreeMap;
mod grid;
use grid::{Block, Patch, Source, unit};

const WORLD_CELLS: i64 = (1 << WATER_TILE_ZOOM) * COVER_SIDE as i64;
const RANGE_M: f64 = 1_580.0;
const DETAILED_M: f32 = 460.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Instance {
    base_height: [f32; 4],
    width_angle_seed_fade: [f32; 4],
}

enum Model {
    Broadleaf,
    Fir,
    Palm,
    Rock,
}

struct Placement {
    position: DVec3,
    height: f32,
    width: f32,
    angle: f32,
    variety: f32,
    model: Model,
}

impl Placement {
    // A low cluster, embedded below the survey to keep contact on a slope.
    fn rock(position: DVec3, seed: u32) -> Self {
        let size = unit(seed.rotate_left(7));
        Self {
            position,
            height: 0.46 + 2.48 * size * size,
            width: 1.19 + 3.86 * size,
            angle: std::f32::consts::TAU * unit(seed.rotate_left(20)),
            variety: unit(seed),
            model: Model::Rock,
        }
    }

    fn new(position: DVec3, seed: u32, latitude: f32, height: f32) -> Self {
        let variety = unit(seed);
        let latitude_deg = latitude.to_degrees().abs();
        let forest = ((latitude_deg - 27.0) / 31.0 + height / 4000.0).clamp(0.0, 1.0);
        let fir = unit(seed.rotate_left(10)) < forest;
        let palm =
            !fir && latitude_deg < 25.0 && height < 115.0 && unit(seed.rotate_left(17)) < 0.16;
        let scale = (latitude.cos() * 1.42).clamp(0.73, 1.05);
        let shape = unit(seed.rotate_left(7));
        let width = if fir {
            -3.45 - 1.8 * shape
        } else {
            4.5 + 2.6 * shape
        };
        Self {
            position,
            width: width * scale,
            height: (9.0
                + 10.0 * variety
                + if fir {
                    3.5
                } else if palm {
                    6.5
                } else {
                    0.0
                })
                * scale,
            angle: std::f32::consts::TAU * unit(seed.rotate_left(20)),
            variety,
            model: if palm {
                Model::Palm
            } else if fir {
                Model::Fir
            } else {
                Model::Broadleaf
            },
        }
    }
}

#[derive(Default)]
pub(super) struct Instances {
    patches: BTreeMap<Block, Patch>,
    frame: u64,
    pub(super) broadleaf: Vec<Instance>,
    pub(super) fir: Vec<Instance>,
    pub(super) palm: Vec<Instance>,
    pub(super) rocks: Vec<Instance>,
    pub(super) distant: Vec<Instance>,
}

struct View {
    origin: DVec3,
    local: DMat3,
    clip: glam::Mat4,
    grid: [f64; 2],
    radius: f64,
    radius_cells: i64,
}

impl View {
    fn new(stamp: &ConformalFrameStamp) -> Self {
        let p = stamp.anchor;
        let [e, n, u] = sphere_enu_basis(p.lat_deg, p.lon_deg);
        let radius = stamp.render_body.radius_meters;
        let lat = p.lat_deg.to_radians();
        let scale = WORLD_CELLS as f64;
        let dx = std::f64::consts::TAU * radius * lat.cos().max(0.09) / scale;
        Self {
            origin: u * (radius + p.altitude_msl_m),
            local: DMat3::from_cols(e, n, u).transpose(),
            clip: clip_from_anchor_enu(stamp).as_mat4(),
            grid: [
                (p.lon_deg / 360.0 + 0.5).rem_euclid(1.0) * scale,
                (0.5 - lat.tan().asinh() / std::f64::consts::TAU) * scale,
            ],
            radius,
            radius_cells: (RANGE_M / dx).ceil() as i64 + 2,
        }
    }

    fn root(&self, globe: DVec3) -> Option<Vec3> {
        let offset = globe - self.origin;
        if offset.length_squared() > RANGE_M * RANGE_M {
            return None;
        }
        let p = (self.local * offset).as_vec3();
        let clip = self.clip * (p + Vec3::Z * 7.0).extend(1.0);
        // Keep off-screen casters near the edge of the sun's footprint.
        let margin = clip.w + 98.0;
        (clip.x.abs() < margin && clip.y.abs() < margin).then_some(p)
    }
}

impl Instances {
    pub(super) fn casts_shadows(&self) -> bool {
        !(self.palm.is_empty()
            && self.broadleaf.is_empty()
            && self.fir.is_empty()
            && self.rocks.is_empty())
    }

    pub(super) fn populate(
        &mut self,
        stamp: &ConformalFrameStamp,
        tileset: &crate::landcover::TileSet,
        cover: &TerrainCoverageIndex,
        tiles: &Tiles,
    ) {
        self.broadleaf.clear();
        self.fir.clear();
        self.palm.clear();
        self.rocks.clear();
        self.distant.clear();
        self.frame = self.frame.wrapping_add(1);
        if tileset.is_empty() || stamp.anchor.altitude_msl_m > 5100.0 {
            self.patches.clear();
            return;
        }
        let view = View::new(stamp);
        let [x, y] = view.grid.map(|p| p.floor() as i64);
        let r = view.radius_cells;
        for tile in cover.rendered_tiles() {
            let zoom = u8::from(tile.z);
            if zoom < 12 {
                continue;
            }
            let Some(ground) = super::surface::Surface::get(tile, cover, tiles, view.radius) else {
                continue;
            };
            let size = WORLD_CELLS.checked_shr(u32::from(zoom)).unwrap_or_default();
            if size < 1 {
                continue;
            }
            let side = size.min(32);
            let west = i64::from(tile.x) * size;
            let west = x + (west - x + WORLD_CELLS / 2).rem_euclid(WORLD_CELLS) - WORLD_CELLS / 2;
            let north = i64::from(tile.y) * size;
            let interval = |start: i64, center: i64| {
                let lo = start.max((center - r).div_euclid(side) * side);
                (lo..(start + size).min(center + r)).step_by(side as usize)
            };
            let xs = interval(west, x);
            for gy in interval(north, y) {
                for gx in xs.clone() {
                    let block = Block {
                        x: gx.rem_euclid(WORLD_CELLS) as usize,
                        y: gy as usize,
                        size: side as usize,
                    };
                    let Some(cover_tile) = tileset.get(&block.key()).filter(|c| c.has_objects())
                    else {
                        continue;
                    };
                    let source = Source {
                        cover_tile,
                        ground: &ground,
                    };
                    let patch = self
                        .patches
                        .entry(block)
                        .or_insert_with(|| Patch::survey(block, &source));
                    if !patch.matches(&source) {
                        *patch = Patch::survey(block, &source);
                    }
                    patch.touched = self.frame;
                }
            }
        }
        self.patches
            .retain(|_, patch| self.frame.wrapping_sub(patch.touched) < 3);
        self.gather(&view);
    }

    fn gather(&mut self, view: &View) {
        for patch in self.patches.values().filter(|p| p.touched == self.frame) {
            for root in &patch.objects {
                let Some(p) = view.root(root.position) else {
                    continue;
                };
                let d = p.length();
                let fade = match root.model {
                    Model::Rock => ((670.0 - d) / 260.0).clamp(0.0, 1.0),
                    _ => ((RANGE_M as f32 - d) / 580.0).clamp(0.0, 1.0),
                };
                if fade == 0.0 {
                    continue;
                }
                let tree = Instance {
                    base_height: p.extend(root.height).to_array(),
                    width_angle_seed_fade: [root.width, root.angle, root.variety, fade],
                };
                let group = match root.model {
                    Model::Rock => &mut self.rocks,
                    _ if d > DETAILED_M + 180.0 * root.variety => &mut self.distant,
                    Model::Palm => &mut self.palm,
                    Model::Fir => &mut self.fir,
                    Model::Broadleaf => &mut self.broadleaf,
                };
                group.push(tree);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globe_axis_and_height_match_the_terrain_before_projection() -> Result<(), &'static str> {
        for (lat, lon) in [(-4.29_f64, 55.7_f64), (46.71, 7.97), (23.0, -179.9999)] {
            let [east, north, up] = sphere_enu_basis(lat, lon);
            let visible = View {
                origin: up * 6371100.0,
                local: DMat3::from_cols(east, north, up).transpose(),
                clip: glam::Mat4::IDENTITY,
                grid: [0.; 2],
                radius: 6371000.0,
                radius_cells: 1,
            };
            let uv = [
                lon / 360.0 + 0.5,
                0.5 - lat.to_radians().tan().asinh() / std::f64::consts::TAU,
            ];
            let p = visible
                .root(super::super::surface::globe(uv) * 6371012.0)
                .ok_or("no tree at the eye")?;
            assert!(p.distance(Vec3::Z * -88.0) < 0.0001);
        }
        Ok(())
    }
}
