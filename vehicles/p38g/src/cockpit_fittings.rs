//! Fittings round the instrument board placed from Lockheed's frontal photograph
//! Z-4986 ("P-38 #3474 INSTRUMENT PANEL 12-23-42", a view forward over the control
//! wheel): the main switch box hanging under the board's right half, the row of
//! switches under it, and the reflector gunsight in its frame over the coaming.
//!
//! The two faces of the switch box are registered separately on the wing
//! scans and Z-4986. Their returns and the depth of the case are inferred.

mod switchbox;
pub(crate) use switchbox::{legend_frame, legends};

use glam::Vec3;

use crate::cockpit_reservation::{CockpitInteriorContract, p38g_cockpit_contract};
use crate::drawing::CANOPY_SILL_ABOVE_FRL_IN;
use crate::drawing::frl_to_z;
use crate::mesh::{MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::ARMOR_GLASS;

/// Black wrinkle-finished electrical boxes.
const BOX_BLACK: P38Material = mat([0.009, 0.009, 0.0094], 0.14, 0.49);
/// Bright toggle levers and screw heads.
const TOGGLE_BRIGHT: P38Material = mat([0.37, 0.36, 0.342], 0.89, 0.234);
/// The sight frame's unpainted sheet.
const FRAME_ALUMINIUM: P38Material = mat([0.55, 0.56, 0.57], 0.85, 0.45);
/// The sight head's black body.
const SIGHT_BLACK: P38Material = mat([0.03, 0.03, 0.032], 0.2, 0.6);

/// The gunsight frame: half its width, and its bottom and top above the canopy
/// sill, as photographed with the frame taken at the gunsight's station.
const SIGHT_FRAME_HALF_WIDTH_M: f32 = 0.18;
const SIGHT_FRAME_ABOVE_SILL: (f32, f32) = (0.034, 0.172);
/// Height of the frame's lower member, the bar with seven lightening holes.
const SIGHT_BAR_HEIGHT_M: f32 = 0.035;
const SIGHT_BAR_HOLES: usize = 7;
/// The sight head's ring: its centre above the sill and its radius.
const SIGHT_RING_ABOVE_SILL_M: f32 = 0.147;
const SIGHT_RING_RADIUS_M: f32 = 0.043;

pub(crate) fn fitting_prims() -> Vec<P38MeshPrim> {
    let contract = p38g_cockpit_contract();
    let mut prims = switchbox::prims();
    prims.extend(gunsight_prims(&contract));
    prims
}

fn gunsight_prims(contract: &CockpitInteriorContract) -> Vec<P38MeshPrim> {
    let mount = contract.reflector_gunsight_mount;
    let y = mount.center_m[1];
    let sill = frl_to_z(CANOPY_SILL_ABOVE_FRL_IN);
    let (bottom, top) = (
        sill + SIGHT_FRAME_ABOVE_SILL.0,
        sill + SIGHT_FRAME_ABOVE_SILL.1,
    );
    let half = SIGHT_FRAME_HALF_WIDTH_M;
    let sheet = 0.004;
    let mut frame = MeshBuilder::new();
    // Side posts and the top member.
    for side in [-1.0_f32, 1.0] {
        frame.cuboid(
            Vec3::new(side * half - 0.007, y - sheet, bottom),
            Vec3::new(side * half + 0.007, y + sheet, top),
        );
    }
    frame.cuboid(
        Vec3::new(-half, y - sheet, top - 0.012),
        Vec3::new(half, y + sheet, top),
    );
    // The lower member: two flanges and the webs left between its holes.
    let bar_top = bottom + SIGHT_BAR_HEIGHT_M;
    for z in [bottom, bar_top - 0.006] {
        frame.cuboid(
            Vec3::new(-half, y - 0.012, z),
            Vec3::new(half, y + sheet, z + 0.006),
        );
    }
    let pitch = 2.0 * half / SIGHT_BAR_HOLES as f32;
    for i in 0..=SIGHT_BAR_HOLES {
        let x = -half + pitch * i as f32;
        frame.cuboid(
            Vec3::new(x - 0.008, y - sheet, bottom),
            Vec3::new(x + 0.008, y + sheet, bar_top),
        );
    }
    // The sight head, its lens ring up toward the pilot's line of sight.
    let ring = Vec3::new(0.0, y, sill + SIGHT_RING_ABOVE_SILL_M);
    let mut head = MeshBuilder::new();
    head.tube(
        Vec3::new(0.0, y + 0.03, bar_top),
        ring,
        SIGHT_RING_RADIUS_M * 0.8,
        SIGHT_RING_RADIUS_M,
        20,
    );
    let mut glass = MeshBuilder::new();
    glass.cuboid(
        ring + Vec3::new(-0.04, -0.002, 0.0),
        ring + Vec3::new(0.04, 0.002, 0.075),
    );
    vec![
        fixed(
            "/P38g/CockpitInterior/GunsightFrame",
            P38PartRole::CabinInterior,
            FRAME_ALUMINIUM,
            frame,
        ),
        fixed(
            "/P38g/CockpitInterior/GunsightHead",
            P38PartRole::CabinInterior,
            SIGHT_BLACK,
            head,
        ),
        fixed(
            mount.prim_path,
            P38PartRole::CabinInterior,
            ARMOR_GLASS,
            glass,
        ),
    ]
}

#[cfg(test)]
mod tests;
