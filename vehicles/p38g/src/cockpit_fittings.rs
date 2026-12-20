//! Fittings round the instrument board placed from Lockheed's frontal photograph
//! Z-4986 ("P-38 #3474 INSTRUMENT PANEL 12-23-42", a view forward over the control
//! wheel): the main switch box hanging under the board's right half, the row of
//! switches under it, and the USAAF Type N-3A/N-3B reflector gunsight mounted on the
//! forward edge of the inner armor-glass shelf.
//!
//! The two faces of the switch box are registered separately on the wing
//! scans and Z-4986. Their returns and the depth of the case are inferred.

mod gunsight;
mod switchbox;
pub(crate) use switchbox::{legend_frame, legends};

use glam::Vec3;

use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat};

/// Black wrinkle-finished electrical boxes.
const BOX_BLACK: P38Material = mat([0.009, 0.009, 0.0094], 0.14, 0.49);
/// Bright toggle levers and screw heads.
const TOGGLE_BRIGHT: P38Material = mat([0.37, 0.36, 0.342], 0.89, 0.234);

pub(crate) fn fitting_prims() -> Vec<P38MeshPrim> {
    let contract = p38g_cockpit_contract();
    let mut prims = switchbox::prims();
    prims.extend(gunsight::prims(&contract));
    prims
}

#[cfg(test)]
mod tests;
