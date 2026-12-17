//! The outside overlap and side retainers move with the roof panel.
//! The leading strip stands off the fixed post at the two corners.

mod feet;

use super::{HATCH_RAIL_A, HATCH_REBATES, bow_section, carried, rebates, span};
use crate::mesh::{MeshBuilder, P38MeshPrim, mat};
use crate::stations::CANOPY_FRAME;
use glam::Vec3;

pub(super) const PIN_OFFSET: f32 = 0.057;

fn strip_at(y: f32, side: f32, t: f32, rise: f32) -> (Vec3, Vec3) {
    let (p, _, n) = bow_section(y, side * (HATCH_RAIL_A + t));
    (p - n * rise, n)
}

fn band(panel: &mut MeshBuilder, hinge: Vec3, side: f32, front: f32, aft: f32) {
    let rings = span(front, aft)
        .map(|y| {
            [
                (-0.033, -0.001),
                (-0.033, 0.001),
                (-0.031, 0.0022),
                (-0.013, 0.0026),
                (0.011, 0.0024),
                (0.0125, 0.0011),
                (0.0125, -0.0026),
                (0.0105, -0.0035),
                (-0.006, -0.0035),
                (-0.008, -0.002),
                (-0.008, -0.001),
            ]
            .map(|(t, h)| strip_at(y, side, t, h).0 - hinge)
            .to_vec()
        })
        .collect::<Vec<_>>();
    panel.folded_channel(&rings);
}

fn hardware(heads: &mut MeshBuilder, hinge: Vec3, front: f32, aft: f32, side: f32) {
    // The dark seam separates the movable lip's fixings from the row
    // on the fixed strap. Keep the heads beside the running clearance.
    let y = front - 0.036;
    for i in 0..10 {
        let a = side * (i as f32 + 0.5) * 0.1;
        let (p, _, n) = bow_section(y, a);
        heads.screw(p - hinge - n * 0.00187, -n, 0.0033, 5. * a);
    }
    let top = front - HATCH_REBATES.0;
    let base = aft + HATCH_REBATES.1;
    for i in 0..13 {
        let y = top + (base - top) * (i as f32 + 0.5) / 13.;
        let (p, n) = strip_at(y, side, -0.012, 0.00253);
        heads.screw(p - hinge, -n, 0.00324, 47. * y);
    }
}

pub(super) fn retainers(hinge: Vec3, front: f32, aft: f32) -> [P38MeshPrim; 2] {
    let mut skin = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    feet::build(&mut skin, &mut screws, hinge, aft + HATCH_REBATES.1);
    rebates::leading_lip(&mut skin, hinge, front);
    for side in [-1., 1.] {
        band(
            &mut skin,
            hinge,
            side,
            front - HATCH_REBATES.0,
            aft + HATCH_REBATES.1,
        );
        hardware(&mut screws, hinge, front, aft, side);
    }
    [
        carried(
            "/P38g/Canopy/HatchFrames/Retainer",
            hinge,
            CANOPY_FRAME,
            skin,
        ),
        carried(
            "/P38g/Canopy/HatchFrames/Heads",
            hinge,
            mat([0.19, 0.17, 0.13], 0.7, 0.35),
            screws,
        ),
    ]
}
