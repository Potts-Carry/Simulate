//! The cockpit's structure and fittings around the controls: floor, side walls with
//! their frames and stringers, the consoles, the seat with its armour and headrest,
//! the switch and radio control boxes, canopy hardware, and the seated pilot whom
//! every camera but the pilot's own eye sees.
//!
//! Dimensions not given by a source are scaled from the two period P-38G photographs
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>,
//! <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>)
//! against the contract's eyepoint and panel, and are inferred.

use crate::cockpit_opening::GLAZING_BASE_DROP_M;
use crate::mesh::{P38Material, P38MeshPrim, mat};
use crate::stations::interpolate_gondola;

mod fittings;
mod pilot;
mod placards;
mod seat;
mod walls;

pub use placards::{P38Placard, p38g_placards};

/// Inner face of the side walls beside the seat, m.
const WALL_X: f32 = 0.45;
/// Top of the cockpit floor, m.
const FLOOR_Z: f32 = -0.22;

/// Inner face of the side wall at station `y`: just inside the glazing base, which
/// narrows aft of the seat as the gondola does.
fn wall_x(y: f32) -> f32 {
    let (_, _, _, _, _, w_canopy) = interpolate_gondola(y);
    w_canopy - 0.012
}

/// Top of the side wall at station `y`, just under the glazing base.
fn sill_z(y: f32) -> f32 {
    let (_, _, z_top, _, _, _) = interpolate_gondola(y);
    z_top - GLAZING_BASE_DROP_M - 0.008
}

/// Black crackle finish of the electrical and radio boxes.
const CRACKLE_BLACK: P38Material = mat([0.04, 0.04, 0.042], 0.1, 0.7);
/// Bare aluminium where boots, sleeves and hands have worn the paint away.
const WORN_ALUMINIUM: P38Material = mat([0.17, 0.17, 0.16], 0.3, 0.7);
/// Data and instruction placards: black-painted plates, lettered by the renderer.
const PLACARD_BLACK: P38Material = mat([0.03, 0.03, 0.03], 0.3, 0.5);
/// Cadmium-plated hardware.
const CADMIUM: P38Material = mat([0.30, 0.30, 0.29], 0.8, 0.5);

pub(crate) fn cabin_prims() -> Vec<P38MeshPrim> {
    let mut prims = walls::prims();
    prims.extend(seat::prims());
    prims.extend(fittings::prims());
    prims.extend(pilot::prims());
    prims.extend(placards::prims());
    prims
}

#[cfg(test)]
mod tests;
