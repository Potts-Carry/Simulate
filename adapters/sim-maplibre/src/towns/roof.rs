//! Pitched roofs. Most small houses have four corners, and a ridge along the longer side makes
//! them look like houses and not like boxes.

use super::{Level, ROOF, Town, bay, corner, distance, edges, pick, whole_units, with_kind};

const TILES: [[u8; 3]; 5] = [
    [131, 80, 63],
    [114, 69, 56],
    [98, 76, 67],
    [87, 83, 81],
    [73, 71, 73],
];
/// Height of the ridge above the eaves, for each metre from the wall to the ridge.
const PITCH: f64 = 0.7;

/// A ridge between the middles of the two shorter walls.
pub(super) struct Gable {
    /// The four corners. The first wall is one of the longer ones.
    pub(super) ring: [[f64; 2]; 4],
    pub(super) eaves_m: f32,
    ridge_m: f32,
    half_width_m: f32,
}

impl Gable {
    /// `None` for buildings that are too large, too tall or not close to a rectangle.
    pub(super) fn over(exterior: &[[f64; 2]], height_m: f32, side_m: f64) -> Option<Self> {
        let ring: [[f64; 2]; 4] = straightened(exterior).try_into().ok()?;
        let [a, b, c, d] = ring;
        let [ab, bc, cd, da] =
            [(a, b), (b, c), (c, d), (d, a)].map(|(p, q)| distance(p, q) * side_m);
        let near = |p: f64, q: f64| (p - q).abs() < 0.25 * p.max(q);
        let square = [(d, a, b), (a, b, c)]
            .into_iter()
            .all(|(p, q, r)| turn(p, q, r).1.abs() < 0.35);
        let (long, short) = (ab.max(bc), ab.min(bc));
        if !near(ab, cd) || !near(bc, da) || !square || height_m > 15.0 {
            return None;
        }
        if !(3.5..=18.0).contains(&short) || long > 45.0 {
            return None;
        }
        let rise = (0.5 * short * PITCH) as f32;
        let eaves_m = (height_m - 0.6 * rise).max(2.6);
        Some(Self {
            ring: if ab >= bc { ring } else { [b, c, d, a] },
            eaves_m,
            ridge_m: eaves_m + rise,
            half_width_m: 0.5 * short as f32,
        })
    }

    pub(super) fn build(&self, town: &mut Town, walls: [u8; 4], seed: u32) {
        let [a, b, c, d] = self.ring;
        let half = |[px, py]: [f64; 2], [qx, qy]: [f64; 2]| [0.5 * (px + qx), 0.5 * (py + qy)];
        let (far, near) = (half(b, c), half(d, a));
        let (low, high) = (Level::Above(self.eaves_m), Level::Above(self.ridge_m));
        let tiles = with_kind(pick(&TILES, seed.rotate_left(5)), ROOF);
        for [p, q, r, s] in [[a, b, far, near], [c, d, near, far]] {
            town.face(&[
                corner(p, low, 0.0, tiles),
                corner(q, low, 0.0, tiles),
                corner(r, high, 0.0, tiles),
                corner(s, high, 0.0, tiles),
            ]);
        }
        let mut width = 2.0 * self.half_width_m;
        if let Some([wide, _]) = bay(walls[3])
            && width > 2.0 * wide
        {
            width = whole_units(width, wide);
        }
        for (p, q, top) in [(b, c, far), (d, a, near)] {
            town.face(&[
                corner(p, low, 0.0, walls),
                corner(q, low, width, walls),
                corner(top, high, 0.5 * width, walls),
            ]);
        }
    }
}

/// The ring without corners at which the wall hardly turns.
fn straightened(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let before = ring.iter().cycle().skip(ring.len().saturating_sub(1));
    edges(ring)
        .zip(before)
        .filter(|&((p, next), &previous)| {
            let (sin, cos) = turn(previous, p, next);
            sin.abs() > 0.12 || cos < 0.0
        })
        .map(|((p, _), _)| p)
        .collect()
}

/// Sine and cosine of the turn at `q` on the way from `p` to `r`.
fn turn([px, py]: [f64; 2], [qx, qy]: [f64; 2], [rx, ry]: [f64; 2]) -> (f64, f64) {
    let (ax, ay, bx, by) = (qx - px, qy - py, rx - qx, ry - qy);
    let size = (ax.hypot(ay) * bx.hypot(by)).max(1e-18);
    ((ax * by - ay * bx) / size, (ax * bx + ay * by) / size)
}
