//! Dimensioned roof profile in the transverse plane.
//!
//! Lockheed SECTION STA. 130, reproduced at
//! <https://aviationcadtechnotes.com/wp-content/uploads/2022/06/3in-grid.jpg>
//! is an XP section. The shape between the rails is a proxy, scaled to the
//! G general arrangement at each station. Some fractional callouts are indistinct.
//! The side lights below the rails are separate, shallow curved panes.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_3};

use crate::drawing::{CANOPY_SILL_ABOVE_FRL_IN, CANOPY_TOP_ABOVE_FRL_IN};

pub(crate) const RAIL: f32 = FRAC_PI_3;
const SEMI_SPAN: f32 = 15.2;
const RISE: f32 = CANOPY_TOP_ABOVE_FRL_IN - CANOPY_SILL_ABOVE_FRL_IN;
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

fn above_rail(u: f32) -> (f32, f32) {
    for (k, pair) in OFFSETS.windows(2).enumerate() {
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

/// Fractions of the local sill half-width and sill-to-crown height.
pub(super) fn section(a: f32) -> (f32, f32) {
    if a <= RAIL {
        let (x, h) = above_rail(a / RAIL);
        return (x / SEMI_SPAN, (RISE - CROWN + h) / RISE);
    }
    let t = (a - RAIL) / (FRAC_PI_2 - RAIL);
    // Estimated 1/8 in camber at mid-chord. The side channel drawing
    // reproduced with STA 130 is not identified as G production glass.
    let x = RAIL_X + (SEMI_SPAN - RAIL_X) * t + 0.5 * t * (1.0 - t);
    (x / SEMI_SPAN, (RISE - CROWN) * (1.0 - t) / RISE)
}

pub(super) fn width(height: f32) -> f32 {
    if height >= 1.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, FRAC_PI_2);
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if section(mid).1 > height {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    section(hi).0
}
