//! Resolve jittered cells once per patch, reusing anchors until either
//! source tile changes. Weak keys let the terrain and vector LRUs evict
//! tiles independently without extending the lifetime of the DEM pixels.

use super::super::surface::{Revision, Surface};
use glam::DVec3;
use std::sync::{Arc, Weak};

use super::{Placement, WORLD_CELLS};
use crate::landcover::{COVER_SIDE, LandCover};

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Block {
    pub(super) x: usize,
    pub(super) y: usize,
    pub(super) size: usize,
}

impl Block {
    pub(super) fn key(self) -> (u32, u32) {
        ((self.x / COVER_SIDE) as u32, (self.y / COVER_SIDE) as u32)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub(super) cover_tile: &'a Arc<LandCover>,
    pub(super) ground: Surface<'a>,
}

pub(super) struct Patch {
    cover_tile: Weak<LandCover>,
    ground: Revision,
    pub(super) touched: u64,
    pub(super) objects: Vec<Placement>,
    /// A sphere on the globe around the roots of all objects.
    pub(super) centre: DVec3,
    pub(super) reach: f64,
}

impl Patch {
    pub(super) fn matches(&self, source: &Source<'_>) -> bool {
        self.ground.matches(&source.ground)
            && self.cover_tile.as_ptr() == Arc::as_ptr(source.cover_tile)
    }

    pub(super) fn survey(block: Block, source: &Source<'_>) -> Self {
        let mut objects = Vec::new();
        for y in block.y..block.y + block.size {
            let latitude = latitude((y as f64 + 0.5) / WORLD_CELLS as f64);
            let cos_lat = latitude.cos() as f32;
            for x in block.x..block.x + block.size {
                let (cx, cy) = (x % COVER_SIDE, y % COVER_SIDE);
                let rock = source.cover_tile.exposed_rock(cx, cy);
                if !rock && !source.cover_tile.contains(cx, cy) {
                    continue;
                }
                let seed = hash(x as u32, y as u32);
                // Mercator cells shrink towards the poles. Keep the number of
                // trunks per square metre bounded at high latitudes.
                if !keep(seed, cos_lat) {
                    continue;
                }
                let [u, v] = jittered(x, y, seed);
                let (position, h) = source.ground.sample([u, v]);
                if rock {
                    if h > 0.2 {
                        objects.push(Placement::rock(position, seed));
                    }
                } else {
                    objects.push(Placement::new(position, seed, latitude as f32, h as f32));
                }
            }
        }
        let (centre, reach) = bounds(&objects);
        Self {
            centre,
            reach,
            cover_tile: Arc::downgrade(source.cover_tile),
            ground: source.ground.revision(),
            touched: 0,
            objects,
        }
    }
}

fn bounds(objects: &[Placement]) -> (DVec3, f64) {
    let Some(first) = objects.first() else {
        return (DVec3::ZERO, 0.0);
    };
    let (low, high) = objects
        .iter()
        .fold((first.position, first.position), |(low, high), object| {
            (low.min(object.position), high.max(object.position))
        });
    ((low + high) * 0.5, (high - low).length() * 0.5)
}

pub(super) fn keep(seed: u32, cos_lat: f32) -> bool {
    unit(seed.rotate_left(14)) < (cos_lat * 1.42).powi(2)
}

pub(super) fn latitude(v: f64) -> f64 {
    ((0.5 - v) * std::f64::consts::TAU).sinh().atan()
}

pub(super) fn jittered(x: usize, y: usize, seed: u32) -> [f64; 2] {
    let offset = |n| 0.06 + f64::from(unit(n)) * 0.88;
    [
        (x as f64 + offset(hash(seed, 1987))) / WORLD_CELLS as f64,
        (y as f64 + offset(hash(343, seed))) / WORLD_CELLS as f64,
    ]
}

pub(super) fn unit(seed: u32) -> f32 {
    (seed >> 8) as f32 / 16_777_216.0
}

pub(super) fn hash(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

/// The `count` blocks closest to the eye; the block itself settles a tie.
pub(super) fn nearest<T>(
    mut waiting: Vec<(i64, Block, T)>,
    count: usize,
) -> impl Iterator<Item = (Block, T)> {
    waiting.sort_unstable_by_key(|&(distance, block, _)| (distance, block));
    waiting
        .into_iter()
        .take(count)
        .map(|(_, block, source)| (block, source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_origin_and_jitter_are_independent_of_the_camera() {
        for (x, y) in [(0, 0), (1024, 65000), (WORLD_CELLS as usize - 1, 1)] {
            let seed = hash(x as u32, y as u32);
            let [u, v] = jittered(x, y, seed);
            assert_eq!((u * WORLD_CELLS as f64).floor() as usize, x);
            assert_eq!((v * WORLD_CELLS as f64).floor() as usize, y);
            let other = jittered(x, y, hash(x as u32, y as u32));
            assert_eq!([u, v], other);
        }
    }

    #[test]
    fn bounds_hold_every_root() {
        assert_eq!(bounds(&[]), (DVec3::ZERO, 0.0));
        let objects: Vec<_> = (0..64_u32)
            .map(|i| {
                let [x, y, z] = [1, 2, 3].map(|n| f64::from(unit(hash(i, n))) * 153.0);
                Placement::rock(DVec3::new(6_371_000.0 + x, y, z), i)
            })
            .collect();
        let (centre, reach) = bounds(&objects);
        assert!(reach < 133.0);
        for object in &objects {
            assert!(object.position.distance(centre) <= reach + 1e-6);
        }
    }

    #[test]
    fn latitude_compensation_tracks_mercator_area() {
        let count = |scale| (0..65536).filter(|&x| keep(hash(x, 308), scale)).count();
        assert_eq!(count(1.0), 65536);
        assert!((7600..8900).contains(&count(0.25)));
        assert!(count(0.1) < 1500);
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
}
