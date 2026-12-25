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
/// Blocks surveyed in one frame. A new elevation tile can ask for every block
/// in range at once, several hundred, which would hold up the frame.
const SURVEYS_PER_FRAME: usize = 16;
pub(super) const VISIBLE_GROUPS: usize = 8;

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
    // Protect the near stand even at low resolution. Use the root's fixed
    // azimuth so neighbouring trees don't switch on a common distance ring.
    fn medium(&self, distance: f32, depth: f32, focal_px: f32) -> bool {
        let seed = self.angle / std::f32::consts::TAU;
        let span = (2.0 * self.width.abs()).max(0.70 * self.height);
        distance > 145.0 + 55.0 * seed && span * focal_px < (36.0 + 12.0 * seed) * depth
    }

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
    // Group by mesh as in gpu::Pipelines. Camera and shadow views
    // have different extents, so each pass uploads only its own instances.
    pub(super) visible: [Vec<Instance>; VISIBLE_GROUPS],
    pub(super) casters: [Vec<Instance>; 4],
}

struct View {
    origin: DVec3,
    local: DMat3,
    clip: glam::Mat4,
    margin: glam::Vec2,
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
        let clip = clip_from_anchor_enu(stamp).as_mat4();
        // Maximum extent of a unit sphere along each clip side plane.
        let depth = clip.row(3).truncate();
        let plane = |axis| {
            let v = clip.row(axis).truncate();
            (depth + v).length().max((depth - v).length())
        };
        let margin = glam::Vec2::new(plane(0), plane(1));
        Self {
            origin: u * (radius + p.altitude_msl_m),
            local: DMat3::from_cols(e, n, u).transpose(),
            clip,
            margin,
            grid: [
                (p.lon_deg / 360.0 + 0.5).rem_euclid(1.0) * scale,
                (0.5 - lat.tan().asinh() / std::f64::consts::TAU) * scale,
            ],
            radius,
            radius_cells: (RANGE_M / dx).ceil() as i64 + 2,
        }
    }

    fn visible_depth(&self, centre: Vec3, radius: f32) -> Option<f32> {
        let clip = self.clip * centre.extend(1.);
        let extent = self.margin * radius;
        (clip.x.abs() <= clip.w + extent.x && clip.y.abs() <= clip.w + extent.y).then_some(clip.w)
    }

    /// Whether `root` can accept a point of this sphere. It never refuses a
    /// sphere with such a point, so whole blocks are skipped without a change
    /// to the picture or to the shadows.
    fn reaches(&self, centre: DVec3, radius: f64) -> bool {
        let offset = centre - self.origin;
        if offset.length() > RANGE_M + radius {
            return false;
        }
        let p = (self.local * offset).as_vec3();
        let clip = self.clip * (p + Vec3::Z * 7.0).extend(1.0);
        let margin = self.margin * (radius as f32 + 0.1) + clip.w + 98.0;
        clip.x.abs() < margin.x && clip.y.abs() < margin.y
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
        self.casters.iter().any(|list| !list.is_empty())
    }

    pub(super) fn populate(
        &mut self,
        stamp: &ConformalFrameStamp,
        [_, height_px]: [u32; 2],
        sun: Vec3,
        tileset: &crate::landcover::TileSet,
        cover: &TerrainCoverageIndex,
        tiles: &Tiles,
    ) {
        for group in self.visible.iter_mut().chain(&mut self.casters) {
            group.clear();
        }
        self.frame = self.frame.wrapping_add(1);
        if tileset.is_empty() || stamp.anchor.altitude_msl_m > 5100.0 {
            self.patches.clear();
            return;
        }
        let view = View::new(stamp);
        self.survey(&view, tileset, cover, tiles);
        self.patches
            .retain(|_, patch| self.frame.wrapping_sub(patch.touched) < 3);
        let focal_px = 0.5 * height_px as f32 * view.clip.row(1).truncate().length();
        self.gather(&view, sun, focal_px);
    }

    /// Bring the blocks in range up to date, the nearest first and a few each
    /// frame. A block whose ground changed keeps its trees until its turn.
    fn survey(
        &mut self,
        view: &View,
        tileset: &crate::landcover::TileSet,
        cover: &TerrainCoverageIndex,
        tiles: &Tiles,
    ) {
        let mut waiting = Vec::new();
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
                    let source = Source { cover_tile, ground };
                    if let Some(patch) = self.patches.get_mut(&block) {
                        patch.touched = self.frame;
                        if patch.matches(&source) {
                            continue;
                        }
                    }
                    let [dx, dy] = [gx + side / 2 - x, gy + side / 2 - y];
                    waiting.push((dx * dx + dy * dy, block, source));
                }
            }
        }
        for (block, source) in nearest(waiting, SURVEYS_PER_FRAME) {
            let mut patch = Patch::survey(block, &source);
            patch.touched = self.frame;
            self.patches.insert(block, patch);
        }
    }

    fn gather(&mut self, view: &View, sun: Vec3, focal_px: f32) {
        let shown = self.patches.values().filter(|patch| {
            patch.touched == self.frame
                && !patch.objects.is_empty()
                && view.reaches(patch.centre, patch.reach)
        });
        for patch in shown {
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
                let distant =
                    !matches!(root.model, Model::Rock) && d > DETAILED_M + 180.0 * root.variety;
                // Opaque crowns taper geometrically over the original 580 m
                // fade range. No alpha test or frame-varying thinning.
                let taper = if distant { fade * (2.0 - fade) } else { 1.0 };
                let tree = Instance {
                    base_height: p.extend(root.height * taper).to_array(),
                    width_angle_seed_fade: [root.width * taper, root.angle, root.variety, fade],
                };
                // Includes buried roots, crown skew, taper and the maximum
                // gust displacement of branch_position in objects.wgsl.
                let centre = p + Vec3::Z * (root.height * 0.5);
                let radius = if matches!(root.model, Model::Rock) {
                    14.
                } else {
                    (0.70 * root.height).hypot(1.75 * root.width.abs() + 3.5)
                };
                if let Some(depth) = view.visible_depth(centre, radius) {
                    let [broad, fir, palm, rocks, mid_broad, mid_fir, mid_palm, far] =
                        &mut self.visible;
                    let medium = root.medium(d, depth, focal_px);
                    let visible = match root.model {
                        Model::Rock => rocks,
                        _ if distant => far,
                        Model::Palm if medium => mid_palm,
                        Model::Fir if medium => mid_fir,
                        Model::Broadleaf if medium => mid_broad,
                        Model::Palm => palm,
                        Model::Fir => fir,
                        Model::Broadleaf => broad,
                    };
                    visible.push(tree);
                }
                if !distant && inside_sun_map(centre, radius, sun) {
                    let [leaves, needles, fronds, stones] = &mut self.casters;
                    let casters = match root.model {
                        Model::Rock => stones,
                        Model::Palm => fronds,
                        Model::Fir => needles,
                        Model::Broadleaf => leaves,
                    };
                    casters.push(tree);
                }
            }
        }
    }
}

/// The `count` blocks closest to the eye; the block itself settles a tie.
fn nearest<T>(mut waiting: Vec<(i64, Block, T)>, count: usize) -> impl Iterator<Item = (Block, T)> {
    waiting.sort_unstable_by_key(|&(distance, block, _)| (distance, block));
    waiting
        .into_iter()
        .take(count)
        .map(|(_, block, source)| (block, source))
}

/// The orthonormal projection in atmosphere/sunlight.wgsl. A caster
/// outside the sun map cannot affect the terrain or another tree.
fn inside_sun_map(centre: Vec3, radius: f32, sun: Vec3) -> bool {
    if sun.z <= 0.01 {
        return false;
    }
    let axis = sun.truncate();
    let xy = centre.truncate();
    let projected = xy - axis * (centre.z + axis.dot(xy) / (1. + sun.z));
    projected.abs().max_element() <= 384. + radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crown_detail_tracks_projected_size_and_staggers_by_tree() {
        let mut tree = Placement {
            position: DVec3::ZERO,
            height: 12.0,
            width: 5.0,
            angle: 0.0,
            variety: 0.5,
            model: Model::Broadleaf,
        };
        assert!(!tree.medium(100.0, 100.0, 100.0));
        assert!(tree.medium(300.0, 300.0, 800.0));
        assert!(!tree.medium(300.0, 300.0, 1600.0));
        assert!(!tree.medium(300.0, 300.0, 1200.0));
        tree.angle = std::f32::consts::PI;
        assert!(tree.medium(300.0, 300.0, 1200.0));
        assert!(!tree.medium(300.0, 190.0, 1200.0));
    }

    #[test]
    fn nearest_blocks_are_surveyed_first_and_no_more_than_the_limit() {
        let block = |x| Block { x, y: 0, size: 32 };
        let waiting = vec![
            (9, block(0), 'a'),
            (1, block(64), 'b'),
            (4, block(96), 'c'),
            (1, block(32), 'd'),
        ];
        let order: Vec<_> = nearest(waiting, 3).map(|(_, name)| name).collect();
        assert_eq!(order, ['d', 'b', 'c']);
        assert_eq!(nearest(vec![(1, block(0), 'a')], 3).count(), 1);
    }

    #[test]
    fn a_skipped_block_holds_no_root_that_the_view_accepts() {
        let ahead = Vec3::new(0.6, 0.77, -0.2).normalize();
        let clip = glam::camera::rh::proj::directx::perspective_infinite_reverse(0.8, 1.6, 0.1)
            * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, ahead, Vec3::Z);
        let depth = clip.row(3).truncate();
        let plane = |axis| {
            let v = clip.row(axis).truncate();
            (depth + v).length().max((depth - v).length())
        };
        let view = View {
            origin: DVec3::ZERO,
            local: DMat3::IDENTITY,
            clip,
            margin: glam::Vec2::new(plane(0), plane(1)),
            grid: [0.; 2],
            radius: 6371000.0,
            radius_cells: 1,
        };
        let radius = 108.0;
        let (mut skipped, mut kept) = (0_usize, 0_usize);
        for (i, j) in (-13..=13).flat_map(|i| (-13..=13).map(move |j| (i, j))) {
            let centre = DVec3::new(f64::from(i) * 153.0, f64::from(j) * 153.0, -120.0);
            if view.reaches(centre, radius) {
                kept = kept.wrapping_add(1);
                continue;
            }
            skipped = skipped.wrapping_add(1);
            for step in 0..64_u8 {
                let angle = f64::from(step) * std::f64::consts::TAU / 64.0;
                for tilt in [-0.7_f64, 0.0, 0.7] {
                    let spoke = DVec3::new(
                        angle.cos() * tilt.cos(),
                        angle.sin() * tilt.cos(),
                        tilt.sin(),
                    );
                    assert!(view.root(centre + spoke * radius).is_none());
                }
            }
        }
        assert!(kept > 0 && skipped > kept);
    }

    #[test]
    fn sun_map_contains_overlapping_crowns_and_low_angle_casters() {
        let p = Vec3::new(400., 2., 0.);
        assert!(inside_sun_map(p, 20., Vec3::Z));
        assert!(!inside_sun_map(p, 10., Vec3::Z));
        assert!(inside_sun_map(p, 10., Vec3::new(0.8, 0., 0.6)));
        assert!(!inside_sun_map(Vec3::ZERO, 25., -Vec3::Z));
    }

    #[test]
    fn globe_axis_and_height_match_the_terrain_before_projection() -> Result<(), &'static str> {
        for (lat, lon) in [(-4.29_f64, 55.7_f64), (46.71, 7.97), (23.0, -179.9999)] {
            let [east, north, up] = sphere_enu_basis(lat, lon);
            let visible = View {
                origin: up * 6371100.0,
                local: DMat3::from_cols(east, north, up).transpose(),
                clip: glam::Mat4::IDENTITY,
                margin: glam::Vec2::ONE,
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
