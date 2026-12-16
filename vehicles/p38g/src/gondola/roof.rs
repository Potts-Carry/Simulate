//! Dimensioned roof profile in the transverse plane.
//!
//! Lockheed SECTION STA. 130, reproduced at
//! <https://aviationcadtechnotes.com/wp-content/uploads/2022/06/3in-grid.jpg>
//! is an XP section. The G general arrangement sets the crown. The grid on
//! <https://aviationcadtechnotes.com/wp-content/uploads/2023/06/p-38-cockpit-glass.jpg>
//! provides estimates of the two end sections, not factory dimensions.
//! The 55½ inch side channel radius is a P-38H proxy from
//! <https://aviationcadtechnotes.com/wp-content/uploads/2022/06/side2.jpg>.
//! The G post ends and the rail rise away from STA 130 are estimates.

mod quarter;

use std::f32::consts::{FRAC_PI_2, FRAC_PI_3};

use super::GondolaSection;
use crate::drawing::{HATCH_AFT_FRAME_FS_IN as AFT, WINDSCREEN_TOP_FRAME_FS_IN as FRONT};
use glam::Vec2;

pub(crate) const RAIL: f32 = FRAC_PI_3;
const GUIDE_RADIUS: f32 = 55.5;
const RAIL_X: f32 = 12.0 + 3.0 / 64.0;
const CROWN: f32 = 8.0 + 53.0 / 64.0;

// Buttock, height above rail, estimated tangent. A level crown permits
// mirroring without a crease. The end tangent approaches the side light.
const OFFSETS: [(f32, f32, f32); 5] = [
    (0.0, CROWN, 0.0),
    (3.0, 8.0 + 27.0 / 64.0, -0.25),
    (6.0, 7.0 + 1.0 / 32.0, -0.65),
    (9.0, 4.0 + 27.0 / 64.0, -1.13),
    (RAIL_X, 0.0, -1.84),
];

// Project the two bow shapes onto the same buttock fractions as the
// STA 130 loft. The change in shoulder curvature is largest forward.
// Blend the depth and tangent together so no seam forms at a knot.
const FORE: [(f32, f32); 5] = [
    (0., 0.),
    (0.29, 0.21),
    (1.45, 0.54),
    (3.78, 1.01),
    (8.50, 1.78),
];
const REAR: [(f32, f32); 5] = [
    (0., 0.),
    (0.43, 0.27),
    (1.69, 0.58),
    (3.87, 1.02),
    (8.20, 1.87),
];

fn profile(fs: f32) -> [(f32, f32, f32); 5] {
    let (end, w, rise) = if fs < 130. {
        (FORE, ((130. - fs) / (130. - FRONT)).min(1.), 8.50)
    } else {
        (REAR, ((fs - 130.) / (AFT - 130.)).min(1.), 8.20)
    };
    let mut grid = OFFSETS;
    for ((_, h, m), (drop, slope)) in grid.iter_mut().zip(end) {
        *h += (CROWN * (1. - drop / rise) - *h) * w;
        *m += (-slope - *m) * w;
    }
    grid
}

fn above_rail(u: f32, fs: f32) -> (f32, f32) {
    for (k, pair) in profile(fs).windows(2).enumerate() {
        let t = 4.0 * u - k as f32;
        if let &[(x0, h0, m0), (x1, h1, m1)] = pair
            && t <= 1.0
        {
            let dx = x1 - x0;
            let slope = (1.0 - t) * m0 - t * m1;
            let h = h0 + (h1 - h0) * t * t * (3.0 - 2.0 * t) + dx * t * (1.0 - t) * slope;
            return (x0 + dx * t, h);
        }
    }
    (RAIL_X, 0.0)
}

// Each section carries its own rail. At the nose and tail the two
// panels taper with the local opening so there is no isolated pole.
fn rail(s: GondolaSection) -> Vec2 {
    const OFFSETS: [(f32, f32, f32); 7] = [
        (FRONT, 12.68, 8.50),
        (130., RAIL_X, CROWN),
        // Interpolate to the rear bow through the taper of the two
        // partly lowered sash beads in the Lockheed wing views.
        (135., 12.08, 9.06),
        (140., 11.71, 8.74),
        (145., 11.30, 8.35),
        (150., 11.25, 8.27),
        (AFT, 11.20, 8.20),
    ];
    let span = s.canopy_half_in;
    let rise = s.canopy_top_h_in - s.deck_h_in;
    for window in OFFSETS.windows(2) {
        if let &[(a, x, z), (b, u, v)] = window
            && (a..=b).contains(&s.fs_in)
        {
            let t = (s.fs_in - a) / (b - a);
            return Vec2::new(x + (u - x) * t, z + (v - z) * t);
        }
    }
    let (x, dz) = if s.fs_in < FRONT {
        (12.68 / 17.89, 8.50 / 23.75)
    } else {
        (11.20 / 16.35, 8.20 / 22.90)
    };
    Vec2::new(x * span, dz * rise)
}

// At the front the centre pane runs out against the deck. Keep a
// generator through the two surveyed post ends on every slice. The
// changing length of the outboard pane lets it vanish at the foot
// without dragging the post sideways with the broad fuselage.
pub(crate) const POST_FOOT: f32 = 103.85;
const POST_FRACTION: f32 = 0.4737;

fn progress(fs: f32) -> f32 {
    ((fs - POST_FOOT) / (FRONT - POST_FOOT)).clamp(0., 1.)
}

pub(crate) fn post_angle(fs: f32) -> f32 {
    FRAC_PI_2 * (1. - progress(fs) * (1. - POST_FRACTION))
}

/// Fractions of the local opening, from the crown to the lip.
pub(super) fn section(s: GondolaSection, a: f32) -> (f32, f32) {
    let width = s.canopy_half_in;
    let height = s.canopy_top_h_in - s.deck_h_in;
    if s.fs_in >= FRONT || width <= 0.0001 || height <= 0.0001 {
        return arch(s, a);
    }
    let lookup = |fs| super::gondola_section(crate::drawing::fs_to_y(fs));
    let bow = lookup(FRONT);
    let foot = lookup(POST_FOOT);
    let top = post_angle(FRONT);
    let (u, v) = arch(bow, top);
    let boundary = post_angle(s.fs_in);
    let t = progress(s.fs_in);
    let x = u * bow.canopy_half_in;
    let z = bow.deck_h_in + v * (bow.canopy_top_h_in - bow.deck_h_in);
    let edge = if t > 0. {
        let b = foot.canopy_half_in + t * (x - foot.canopy_half_in);
        let h = foot.deck_h_in + t * (z - foot.deck_h_in);
        Vec2::new(b / width, (h - s.deck_h_in) / height).clamp(Vec2::ZERO, Vec2::ONE)
    } else {
        Vec2::X
    };
    if a <= boundary || t == 0. {
        let (bx, bz) = arch(bow, top * a / boundary);
        return (edge.x * bx / u, 1. - (1. - edge.y) * (1. - bz) / (1. - v));
    }
    let q = (a - boundary) / (FRAC_PI_2 - boundary);
    let (bx, bz) = arch(bow, top + q * (FRAC_PI_2 - top));
    let f = Vec2::new((bx - u) / (1. - u), 1. - bz / v);
    let p = edge + (Vec2::X - edge) * Vec2::splat(q).lerp(f, t);
    (p.x + quarter::offset_in(t, q) / width, p.y)
}

fn arch(s: GondolaSection, a: f32) -> (f32, f32) {
    let span = s.canopy_half_in;
    let rise = s.canopy_top_h_in - s.deck_h_in;
    if span <= 0.0001 || rise <= 0.0001 {
        return (0., 0.);
    }
    let knee = rail(s);
    if a <= RAIL {
        let (x, h) = above_rail(a / RAIL, s.fs_in);
        return (
            x * knee.x / (RAIL_X * span),
            1. - (1. - h / CROWN) * knee.y / rise,
        );
    }
    // A circular arc in the transverse plane. Evaluate at constant
    // chord fractions to avoid subtraction at a nearly closed section.
    let t = (a - RAIL) / (FRAC_PI_2 - RAIL);
    let p = Vec2::new(knee.x, rise - knee.y);
    let chord = Vec2::new(span, 0.) - p;
    let l = chord.length();
    let rise_at = |u: f32| (GUIDE_RADIUS.powi(2) - u * u).sqrt();
    let camber = rise_at((t - 0.5) * l) - rise_at(0.5 * l);
    let point = p + t * chord + chord.perp().normalize_or_zero() * camber;
    (point.x / span, point.y / rise)
}

pub(super) fn width(s: GondolaSection, height: f32) -> f32 {
    if height >= 1.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, FRAC_PI_2);
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if section(s, mid).1 > height {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    section(s, hi).0
}
