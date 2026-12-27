//! Ground heights around the eye, taken from the elevation tiles that the map holds.
//!
//! A table is 16 by 16 map tiles of one zoom, so its cells stay where they are when the eye
//! moves on and no shadow crawls. No elevation tile is requested for it.

use super::sweep::NOTHING_M;
use maplibre::{
    coords::{EXTENT, WorldTileCoords, ZoomLevel},
    tcs::tiles::Tiles,
    terrain::{DemTile, DemTileComponent, TerrainCoverageIndex},
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// Map tiles along a side of the table.
const BLOCKS: i32 = 16;
/// Cells along a side of a map tile.
const BLOCK_CELLS: usize = 32;
/// Cells along a side of the table.
pub(super) const SIDE: usize = BLOCKS as usize * BLOCK_CELLS;
/// Coarser elevation than this many zooms above the table's own is not used.
const COARSER: u8 = 4;
/// How often a map tile without elevation is split to look for finer tiles.
const FINEST_CELLS: usize = BLOCK_CELLS / 4;

/// Where a table lies on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    pub(super) zoom: u8,
    /// North-west map tile, not wrapped around the date line.
    corner: [i32; 2],
}

impl Region {
    /// The region of map tiles of `zoom` with `eye` (Web Mercator, 0 to 1) in its middle.
    pub(super) fn around([x, y]: [f64; 2], zoom: u8) -> Self {
        let tiles = f64::from(zoom).exp2();
        let corner = [x, y].map(|v| (v * tiles).round() as i32 - BLOCKS / 2);
        Self { zoom, corner }
    }

    /// Width of the table in Web Mercator.
    pub(super) fn width(self) -> f64 {
        f64::from(BLOCKS) / f64::from(self.zoom).exp2()
    }

    /// A map position in this table, from 0 to 1 inside of it.
    pub(super) fn locate(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [west, north] = self.origin();
        let width = self.width();
        let east = (x - west - 0.5 * width + 0.5).rem_euclid(1.0) - 0.5 + 0.5 * width;
        [east / width, (y - north) / width]
    }

    /// Map position of a cell, given as column and row.
    pub(super) fn position(self, [col, row]: [f64; 2]) -> [f64; 2] {
        let [west, north] = self.origin();
        let cell = self.width() / SIDE as f64;
        [west + (col + 0.5) * cell, north + (row + 0.5) * cell]
    }

    fn origin(self) -> [f64; 2] {
        let tiles = f64::from(self.zoom).exp2();
        self.corner.map(|c| f64::from(c) / tiles)
    }

    /// Whether the eye is still close enough to the middle.
    pub(super) fn serves(self, eye: [f64; 2]) -> bool {
        self.locate(eye).iter().all(|v| (v - 0.5).abs() < 0.08)
    }
}

/// A square of cells that one elevation tile covers.
struct Piece {
    dem: Arc<DemTile>,
    dem_at: WorldTileCoords,
    tile: WorldTileCoords,
    /// First column and row in the table.
    at: [usize; 2],
    cells: usize,
}

/// The elevation tiles for one table and a number that changes with any of them.
pub(super) struct Sources {
    pub(super) region: Region,
    pub(super) version: u64,
    exaggeration: f64,
    pieces: Vec<Piece>,
}

impl Sources {
    pub(super) fn gather(region: Region, cover: &TerrainCoverageIndex, tiles: &Tiles) -> Self {
        let mut search = Search {
            cover,
            tiles,
            coarsest: region.zoom.saturating_sub(COARSER),
            hash: DefaultHasher::new(),
            pieces: Vec::new(),
        };
        let exaggeration = cover.exaggeration();
        exaggeration.to_bits().hash(&mut search.hash);
        let world = 1_i32.checked_shl(u32::from(region.zoom)).unwrap_or(1);
        let [west, north] = region.corner;
        for row in 0..BLOCKS {
            for col in 0..BLOCKS {
                let y = north + row;
                if !(0..world).contains(&y) {
                    continue;
                }
                let tile = WorldTileCoords {
                    x: (west + col).rem_euclid(world),
                    y,
                    z: ZoomLevel::new(region.zoom),
                };
                let at = [col, row].map(|v| v as usize * BLOCK_CELLS);
                search.cover(tile, at, BLOCK_CELLS);
            }
        }
        Self {
            region,
            version: search.hash.finish(),
            exaggeration,
            pieces: search.pieces,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
}

struct Search<'a> {
    cover: &'a TerrainCoverageIndex,
    tiles: &'a Tiles,
    coarsest: u8,
    hash: DefaultHasher,
    pieces: Vec<Piece>,
}

impl Search<'_> {
    fn cover(&mut self, tile: WorldTileCoords, at: [usize; 2], cells: usize) {
        if let Some((dem_at, dem, revision)) = self.loaded(tile) {
            (dem_at, revision, Arc::as_ptr(&dem) as usize, at).hash(&mut self.hash);
            self.pieces.push(Piece {
                dem,
                dem_at,
                tile,
                at,
                cells,
            });
            return;
        }
        if cells <= FINEST_CELLS {
            return;
        }
        let half = cells / 2;
        let [col, row] = at;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let child = WorldTileCoords {
                x: tile.x * 2 + dx,
                y: tile.y * 2 + dy,
                z: ZoomLevel::new(u8::from(tile.z).saturating_add(1)),
            };
            self.cover(
                child,
                [col + dx as usize * half, row + dy as usize * half],
                half,
            );
        }
    }

    fn loaded(&self, tile: WorldTileCoords) -> Option<(WorldTileCoords, Arc<DemTile>, u32)> {
        let at = self.cover.loaded_dem_for(tile)?;
        if u8::from(at.z) < self.coarsest {
            return None;
        }
        let DemTileComponent::Loaded(dem) = self.tiles.query::<&DemTileComponent>(at)? else {
            return None;
        };
        Some((at, Arc::clone(dem.as_ref()), dem.revision))
    }
}

/// The heights of one table, above the sea.
pub(super) struct Ground {
    pub(super) region: Region,
    pub(super) version: u64,
    pub(super) cells: Vec<f32>,
}

/// Ground being read, a piece at a time.
pub(super) struct Survey {
    sources: Sources,
    cells: Vec<f32>,
}

impl Survey {
    pub(super) fn new(sources: Sources) -> Self {
        Self {
            sources,
            cells: vec![NOTHING_M; SIDE * SIDE],
        }
    }

    /// Reads one more piece. `false` when there was none left.
    pub(super) fn step(&mut self) -> bool {
        let Some(piece) = self.sources.pieces.pop() else {
            return false;
        };
        let scale = |z: ZoomLevel| f64::from(u8::from(z)).exp2();
        let in_dem = scale(piece.dem_at.z) / scale(piece.tile.z);
        let cell = 1.0 / piece.cells as f64;
        let [col, row] = piece.at;
        let place = |tile: i32, dem: i32, i: usize| {
            ((f64::from(tile) + (i as f64 + 0.5) * cell) * in_dem - f64::from(dem)) * EXTENT
        };
        let rows = self.cells.as_chunks_mut::<SIDE>().0.iter_mut().skip(row);
        for (j, line) in rows.take(piece.cells).enumerate() {
            let y = place(piece.tile.y, piece.dem_at.y, j);
            for (i, height) in line.iter_mut().skip(col).take(piece.cells).enumerate() {
                let x = place(piece.tile.x, piece.dem_at.x, i);
                *height = (piece.dem.elevation_at_tile_coords(x, y) * self.sources.exaggeration)
                    .max(f64::from(NOTHING_M)) as f32;
            }
        }
        true
    }

    pub(super) fn finish(self) -> Ground {
        Ground {
            region: self.sources.region,
            version: self.sources.version,
            cells: self.cells,
        }
    }
}

#[cfg(test)]
mod tests;
