//! Buildings from open map data: the shape of each house above the ground it stands on. The
//! height of that ground comes later, from the terrain in view.

mod roof;

use crate::water::triangulate_rings;
use std::{collections::BTreeMap, sync::Arc};

/// Zoom of the tiles with single buildings and their heights.
pub(crate) const TOWN_ZOOM: u8 = 14;
/// Where the last buildings have sunk into the ground. `sink` in towns.wgsl uses the same.
pub(crate) const RANGE_M: f64 = 4_600.0;
/// The tiles that have arrived. A tile without buildings is not in here.
pub(crate) type TownSet = BTreeMap<(u32, u32), Arc<Town>>;

/// A building as the map gives it, in shares of the side of its tile, `+Y` to the south.
#[derive(Clone, Debug)]
pub(crate) struct Outline {
    pub(crate) exterior: Vec<[f64; 2]>,
    pub(crate) holes: Vec<Vec<[f64; 2]>>,
    pub(crate) height_m: f32,
    /// Where the building starts above the ground, for bridges between houses.
    pub(crate) floor_m: f32,
    pub(crate) colour: Option<[u8; 3]>,
}

/// How a corner finds its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Level {
    /// At the lowest ground around the building.
    Foot,
    /// Metres above the ground in the middle of the building.
    Above(f32),
}

/// A corner of a wall or a roof.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner {
    pub(crate) at: [f32; 2],
    pub(crate) level: Level,
    /// Metres along the wall.
    pub(crate) along: f32,
    /// Colour, then 0 for a plastered wall, 64 for a hall, 128 for an office front and 255 for a
    /// roof.
    pub(crate) paint: [u8; 4],
}

/// One building: its middle and its share of the corners.
#[derive(Clone, Debug)]
pub(crate) struct House {
    pub(crate) middle: [f32; 2],
    /// Stretches the pattern of the storeys, so that the top one is whole.
    pub(crate) stretch: f32,
    pub(crate) corners: std::ops::Range<usize>,
}

/// All buildings of one tile.
#[derive(Debug, Default)]
pub(crate) struct Town {
    pub(crate) houses: Vec<House>,
    pub(crate) corners: Vec<Corner>,
    pub(crate) indices: Vec<u32>,
}

const PLASTER: u8 = 0;
const HALL: u8 = 64;
const OFFICE: u8 = 128;
const ROOF: u8 = 255;
/// Width of a window with its wall and height of a storey, in metres. towns.wgsl has the same.
const PLASTER_BAY: [f32; 2] = [3.1, 2.9];
const OFFICE_BAY: [f32; 2] = [1.7, 3.5];
const WALLS: [[u8; 3]; 6] = [
    [206, 197, 181],
    [192, 181, 164],
    [214, 210, 202],
    [181, 171, 157],
    [171, 159, 141],
    [200, 184, 156],
];
const FLAT_ROOFS: [[u8; 3]; 4] = [
    [138, 136, 132],
    [118, 116, 113],
    [156, 153, 146],
    [101, 101, 103],
];

impl Town {
    /// Raise the buildings of a tile whose side is `side_m` long.
    pub(crate) fn build(outlines: &[Outline], side_m: f64) -> Option<Self> {
        let mut town = Self::default();
        for outline in outlines {
            town.raise(outline, side_m);
        }
        (!town.indices.is_empty()).then_some(town)
    }

    fn raise(&mut self, outline: &Outline, side_m: f64) {
        // The neighbouring tile draws the rest of a building on the border.
        let exterior = clip(&outline.exterior);
        let whole = exterior.len() == outline.exterior.len() && outline.holes.is_empty();
        let Some(middle) = middle(&exterior) else {
            return;
        };
        let start = self.corners.len();
        let seed = seed(middle);
        let mut walls = pick(&WALLS, seed);
        if let Some(colour) = outline.colour {
            walls = colour.map(|c| (f32::from(c) * 0.86) as u8);
        }
        // Hangars and warehouses are wide and low, and have few windows.
        let wide = area(&exterior) * side_m * side_m > 900.0;
        let front = match outline.height_m {
            24.0.. => OFFICE,
            ..16.0 if wide => HALL,
            _ => PLASTER,
        };
        let paint = with_kind(walls, front);
        let from = if outline.floor_m > 0.0 {
            Level::Above(outline.floor_m)
        } else {
            Level::Foot
        };
        let gable = whole
            .then(|| roof::Gable::over(&exterior, outline.height_m, side_m))
            .flatten();
        let top_m = gable.as_ref().map_or(outline.height_m, |g| g.eaves_m);
        if let Some(gable) = gable {
            self.walls(&gable.ring, from, gable.eaves_m, paint, side_m);
            gable.build(self, paint, seed);
        } else {
            self.walls(&exterior, from, outline.height_m, paint, side_m);
            let mut ring = exterior;
            let mut holes = Vec::new();
            for hole in outline
                .holes
                .iter()
                .map(|h| clip(h))
                .filter(|h| h.len() > 2)
            {
                self.walls(&hole, from, outline.height_m, paint, side_m);
                holes.push(ring.len());
                ring.extend(hole);
            }
            let top = Level::Above(outline.height_m);
            let paint = with_kind(pick(&FLAT_ROOFS, seed.rotate_left(9)), ROOF);
            for triangle in triangulate_rings(&ring, &holes) {
                self.face(&triangle.map(|at| corner(at, top, 0.0, paint)));
            }
        }
        if self.corners.len() > start {
            self.houses.push(House {
                middle: middle.map(|v| v as f32),
                stretch: bay(front).map_or(1.0, |[_, storey]| whole_units(top_m, storey) / top_m),
                corners: start..self.corners.len(),
            });
        }
    }

    fn walls(&mut self, ring: &[[f64; 2]], from: Level, top_m: f32, paint: [u8; 4], side_m: f64) {
        let mut along = 0.0;
        let top = Level::Above(top_m);
        for (a, b) in edges(ring) {
            // A long wall starts with a whole window and ends with one. The short pieces of a
            // round wall share theirs.
            let mut length = distance(a, b) * side_m;
            if let Some([wide, _]) = bay(paint[3])
                && length > 2.0 * f64::from(wide)
            {
                along = 0.0;
                length = f64::from(whole_units(length as f32, wide));
            }
            let next = along + length;
            // An edge on the border of the tile runs through the inside of the building.
            if !on_border(a, b) {
                let [s, t] = [along as f32, next as f32];
                self.face(&[
                    corner(a, from, s, paint),
                    corner(b, from, t, paint),
                    corner(b, top, t, paint),
                    corner(a, top, s, paint),
                ]);
            }
            along = next;
        }
    }

    /// A flat face with three or four corners.
    fn face(&mut self, corners: &[Corner]) {
        let Ok(start) = u32::try_from(self.corners.len()) else {
            return;
        };
        self.corners.extend_from_slice(corners);
        self.indices.extend([start, start + 1, start + 2]);
        if corners.len() == 4 {
            self.indices.extend([start, start + 2, start + 3]);
        }
    }
}

fn corner(at: [f64; 2], level: Level, along: f32, paint: [u8; 4]) -> Corner {
    Corner {
        at: at.map(|v| v as f32),
        level,
        along,
        paint,
    }
}

/// The unit that repeats on a front, `None` without windows.
fn bay(kind: u8) -> Option<[f32; 2]> {
    match kind {
        PLASTER => Some(PLASTER_BAY),
        OFFICE => Some(OFFICE_BAY),
        _ => None,
    }
}

/// The nearest length that holds whole units, at least one.
fn whole_units(length: f32, unit: f32) -> f32 {
    (length / unit).round().max(1.0) * unit
}

fn with_kind([r, g, b]: [u8; 3], kind: u8) -> [u8; 4] {
    [r, g, b, kind]
}

fn pick<const N: usize>(palette: &[[u8; 3]; N], seed: u32) -> [u8; 3] {
    palette
        .get(seed as usize % N)
        .copied()
        .unwrap_or([150, 148, 144])
}

fn edges(ring: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> {
    let next = ring.iter().cycle().skip(1);
    ring.iter().copied().zip(next.copied())
}

fn distance([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> f64 {
    (bx - ax).hypot(by - ay)
}

fn on_border([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> bool {
    let same = |a: f64, b: f64| a == b && (a == 0.0 || a == 1.0);
    same(ax, bx) || same(ay, by)
}

/// Mean of the corners, `None` without an area.
fn middle(ring: &[[f64; 2]]) -> Option<[f64; 2]> {
    if ring.len() < 3 {
        return None;
    }
    let n = ring.len() as f64;
    let [x, y] = ring
        .iter()
        .fold([0.0, 0.0], |[x, y], [px, py]| [x + px, y + py]);
    Some([x / n, y / n])
}

fn area(ring: &[[f64; 2]]) -> f64 {
    let twice: f64 = edges(ring)
        .map(|([ax, ay], [bx, by])| ax * by - bx * ay)
        .sum();
    0.5 * twice.abs()
}

/// Stable for a building, whichever frame it arrives in.
fn seed(middle: [f64; 2]) -> u32 {
    let [x, y] = middle.map(|v| (v * 16_384.0) as u32);
    let h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    (h ^ (h >> 15)).wrapping_mul(0x846c_a68b) >> 7
}

/// The part of a ring inside of the tile.
fn clip(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = ring.to_vec();
    for (axis, limit, sign) in [(0, 0.0, 1.0), (0, 1.0, -1.0), (1, 0.0, 1.0), (1, 1.0, -1.0)] {
        let value = |[x, y]: [f64; 2]| if axis == 0 { x } else { y };
        let inside = |p| (value(p) - limit) * sign >= 0.0;
        if out.iter().all(|&p| inside(p)) {
            continue;
        }
        let mut kept = Vec::with_capacity(out.len() + 2);
        for (a, b) in edges(&out) {
            if inside(a) {
                kept.push(a);
            }
            if inside(a) != inside(b) {
                let t = (limit - value(a)) / (value(b) - value(a));
                let ([ax, ay], [bx, by]) = (a, b);
                let [x, y] = [ax + (bx - ax) * t, ay + (by - ay) * t];
                kept.push(if axis == 0 { [limit, y] } else { [x, limit] });
            }
        }
        out = kept;
    }
    out
}

#[cfg(test)]
mod tests;
