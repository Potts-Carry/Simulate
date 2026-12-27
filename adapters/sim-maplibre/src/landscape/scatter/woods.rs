//! Forests beyond the single trees, out to several kilometres. One crown stands for a few
//! trees. Each block of the vector tile grid is resolved once and stays on the graphics card,
//! so the cost of a frame does not grow with the number of crowns.

use super::{
    Instance, Placement, View, WORLD_CELLS,
    grid::{Block, Source, hash, jittered, keep, latitude, nearest},
};
use crate::landcover::{COVER_SIDE, LandCover, TileSet};
use crate::landscape::surface::{Revision, Surface};
use glam::{DVec3, Vec3};
use maplibre::{tcs::tiles::Tiles, terrain::TerrainCoverageIndex};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak},
};

/// Where the last crowns have shrunk to nothing. `vs_woods` in objects.wgsl uses the same.
const RANGE_M: f64 = 6_200.0;
/// Closer than this, single trees make the forest.
const START_M: f64 = 1_000.0;
/// From here on, one crown in four carries the forest alone.
const COARSE_M: f64 = 3_200.0;
/// Cells along a side of a block.
const BLOCK_CELLS: i64 = 128;
/// Blocks resolved in one frame. Each takes several thousand height samples.
const SURVEYS_PER_FRAME: usize = 2;
/// Width of a crown that stands for the trees of four cells.
const SPREAD: f32 = 1.4;

/// The crowns of one block. Those that stay visible furthest come first.
struct Stand {
    cover_tile: Weak<LandCover>,
    ground: Revision,
    touched: u64,
    centre: DVec3,
    reach: f64,
    /// Empty once `buffer` holds them.
    crowns: Vec<Instance>,
    coarse: u32,
    total: u32,
    buffer: Option<wgpu::Buffer>,
}

impl Stand {
    fn matches(&self, source: &Source<'_>) -> bool {
        self.ground.matches(&source.ground)
            && self.cover_tile.as_ptr() == Arc::as_ptr(source.cover_tile)
    }

    fn survey(block: Block, source: &Source<'_>) -> Self {
        let mid = |start: usize| (start as f64 + block.size as f64 * 0.5) / WORLD_CELLS as f64;
        let (centre, _) = source.ground.sample([mid(block.x), mid(block.y)]);
        let (mut coarse, mut fine) = (Vec::new(), Vec::new());
        let mut reach = 0.0_f64;
        for y in (block.y..block.y + block.size).step_by(2) {
            for x in (block.x..block.x + block.size).step_by(2) {
                let Some((cell, seed)) = tree_of_four([x, y], source.cover_tile) else {
                    continue;
                };
                let [_, v] = cell.map(|n| (n as f64 + 0.5) / WORLD_CELLS as f64);
                let latitude = latitude(v) as f32;
                if !keep(seed, latitude.cos()) {
                    continue;
                }
                let [cx, cy] = cell;
                let (position, height) = source.ground.sample(jittered(cx, cy, seed));
                let tree = Placement::new(position, seed, latitude, height as f32);
                let offset = position - centre;
                reach = reach.max(offset.length() + f64::from(tree.height));
                let lasting = is_coarse(x, y);
                let crown = Instance {
                    base_height: offset.as_vec3().extend(tree.height).to_array(),
                    width_angle_seed_fade: [
                        tree.width * SPREAD,
                        tree.angle,
                        tree.variety,
                        f32::from(u8::from(lasting)),
                    ],
                };
                if lasting { &mut coarse } else { &mut fine }.push(crown);
            }
        }
        let count = coarse.len() as u32;
        coarse.append(&mut fine);
        Self {
            cover_tile: Arc::downgrade(source.cover_tile),
            ground: source.ground.revision(),
            touched: 0,
            centre,
            reach,
            total: coarse.len() as u32,
            crowns: coarse,
            coarse: count,
            buffer: None,
        }
    }

    /// How many crowns to draw with the nearest of them at `near` metres.
    fn count(&self, near: f64) -> u32 {
        if near > COARSE_M {
            self.coarse
        } else {
            self.total
        }
    }
}

/// Whether the crown of these four cells is the one that lasts among its neighbours. Which of
/// the four neighbours it is differs from place to place, or far slopes would show rows.
fn is_coarse(x: usize, y: usize) -> bool {
    let pick = hash((x / 4) as u32, (y / 4) as u32) >> 9;
    (x / 2 % 2, y / 2 % 2) == ((pick % 2) as usize, (pick / 2 % 2) as usize)
}

/// The tree that stands for four cells, if at least two of them are wooded. It is one of the
/// single trees, so a crown rises where that tree sinks.
fn tree_of_four([x, y]: [usize; 2], cover: &LandCover) -> Option<([usize; 2], u32)> {
    let wooded = [[0, 0], [1, 0], [0, 1], [1, 1]]
        .map(|[dx, dy]| [x + dx, y + dy])
        .into_iter()
        .filter(|&[x, y]| cover.contains(x % COVER_SIDE, y % COVER_SIDE));
    let mut trees = wooded.map(|cell @ [x, y]| (cell, hash(x as u32, y as u32)));
    let first = trees.next()?;
    let second = trees.next()?;
    Some(if first.1 < second.1 { first } else { second })
}

/// A block to draw: its place in eye axes, its crowns and how many of them.
pub(in crate::landscape) struct Drawn<'a> {
    pub(in crate::landscape) offset: Vec3,
    pub(in crate::landscape) crowns: &'a wgpu::Buffer,
    pub(in crate::landscape) count: u32,
}

/// All blocks around the eyes.
#[derive(Default)]
pub(in crate::landscape) struct Woods {
    stands: BTreeMap<Block, Stand>,
    frame: u64,
}

impl Woods {
    pub(super) fn clear(&mut self) {
        self.stands.clear();
    }

    /// Bring the blocks in range up to date, the nearest first and a few each frame.
    pub(super) fn survey(
        &mut self,
        view: &View,
        tileset: &TileSet,
        cover: &TerrainCoverageIndex,
        tiles: &Tiles,
    ) {
        self.frame = self.frame.wrapping_add(1);
        let mut waiting = Vec::new();
        for tile in cover.rendered_tiles() {
            let zoom = u8::from(tile.z);
            let size = WORLD_CELLS.checked_shr(u32::from(zoom)).unwrap_or_default();
            if zoom < 11 || size < 2 {
                continue;
            }
            let Some(ground) = Surface::get(tile, cover, tiles, view.radius) else {
                continue;
            };
            let corner = [i64::from(tile.x) * size, i64::from(tile.y) * size];
            for (block, distance) in blocks(corner, size, view.grid, view.cell_m) {
                let Some(cover_tile) = tileset.get(&block.key()).filter(|c| c.has_trees()) else {
                    continue;
                };
                let source = Source { cover_tile, ground };
                if let Some(stand) = self.stands.get_mut(&block) {
                    stand.touched = self.frame;
                    if stand.matches(&source) {
                        continue;
                    }
                }
                waiting.push((distance as i64, block, source));
            }
        }
        for (block, source) in nearest(waiting, SURVEYS_PER_FRAME) {
            let mut stand = Stand::survey(block, &source);
            stand.touched = self.frame;
            self.stands.insert(block, stand);
        }
        let frame = self.frame;
        self.stands
            .retain(|_, stand| frame.wrapping_sub(stand.touched) < 3);
    }

    /// The blocks in the picture, with their crowns on the graphics card.
    pub(super) fn gather(
        &mut self,
        view: &View,
        upload: impl Fn(&[Instance]) -> wgpu::Buffer,
    ) -> impl Iterator<Item = Drawn<'_>> {
        let frame = self.frame;
        self.stands.values_mut().filter_map(move |stand| {
            if stand.touched != frame || stand.total == 0 {
                return None;
            }
            let far = (stand.centre - view.origin).length();
            if far + stand.reach < START_M || far - stand.reach > RANGE_M {
                return None;
            }
            let offset = view.place(stand.centre);
            view.visible_depth(offset, stand.reach as f32)?;
            let count = stand.count(far - stand.reach);
            let crowns = &*stand
                .buffer
                .get_or_insert_with(|| upload(&std::mem::take(&mut stand.crowns)));
            (count > 0).then_some(Drawn {
                offset,
                crowns,
                count,
            })
        })
    }
}

/// The blocks of a tile that reach into the range, with their distance from the eye in metres.
fn blocks(
    [west, north]: [i64; 2],
    size: i64,
    [x, y]: [f64; 2],
    cell_m: f64,
) -> impl Iterator<Item = (Block, f64)> {
    let side = size.min(BLOCK_CELLS);
    let world = WORLD_CELLS as f64;
    let steps = size / side;
    (0..steps * steps).filter_map(move |i| {
        let corner = [west + i % steps * side, north + i / steps * side];
        let half = side as f64 * 0.5;
        let [cx, cy] = corner.map(|c| c as f64 + half);
        let dx = (cx - x + world * 0.5).rem_euclid(world) - world * 0.5;
        let distance = dx.hypot(cy - y) * cell_m;
        let margin = half * std::f64::consts::SQRT_2 * cell_m;
        let [bx, by] = corner.map(|c| usize::try_from(c).ok());
        let block = Block {
            x: bx?,
            y: by?,
            size: side as usize,
        };
        let reaches = distance - margin < RANGE_M && distance + margin > 0.6 * START_M;
        reaches.then_some((block, distance))
    })
}

#[cfg(test)]
mod tests;
