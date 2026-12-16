//! Overlapping returns at the two drawn bows. The top has to lift
//! outward past the stops. The wind-down lights pass between the lips
//! of a separate guide on each post. Cross-sections are inferred.
use std::f32::consts::FRAC_PI_2;

use super::{HATCH_RAIL_A, HATCH_REBATES, bow_section};
use crate::canopy::{HATCH_STEPS, POST_REBATE};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::CANOPY_FRAME_INTERIOR;
use glam::Vec3;

pub(super) fn mount(hatch: &mut MeshBuilder, hinge: Vec3, front: f32, aft: f32) -> P38MeshPrim {
    let mut frame = MeshBuilder::new();
    leading_lip(hatch, hinge, front);
    for (y, sign, depth) in [(front, -1., HATCH_REBATES.0), (aft, 1., HATCH_REBATES.1)] {
        rebate(&mut frame, y, sign, depth);
        for side in [-1., 1.] {
            guide(&mut frame, y, sign, side);
            if sign < 0. {
                guide_end(&mut frame, y, side);
            }
        }
    }
    for side in [-1., 1.] {
        hinge_leaf(&mut frame, hatch, hinge, side);
    }
    fixed(
        "/P38g/Canopy/Receivers",
        P38PartRole::CabinExterior,
        CANOPY_FRAME_INTERIOR,
        frame,
    )
}

// The retaining strip overlaps the outside of the fixed bow. Carrying
// the return with the top leaves a recess on the inside for each lever.
// The long forward edge sweeps up across the post as the hatch lifts.
fn leading_lip(hatch: &mut MeshBuilder, hinge: Vec3, front: f32) {
    let rings = (0..=HATCH_STEPS)
        .map(|i| {
            let a = (HATCH_RAIL_A + 0.037) * (2. * i as f32 / HATCH_STEPS as f32 - 1.);
            let back = HATCH_REBATES.0;
            let overlap = ((a.abs() - HATCH_RAIL_A + 0.045) / 0.041).clamp(0., 1.);
            let lip = 0.0088 * overlap.powi(2) * (3. - 2. * overlap);
            [
                (back + 0.001, 0.002),
                (back + 0.001, -0.001),
                (back - 0.001, -0.002),
                (0.021, -0.002),
                (0.018, -0.001),
                (0.018, -0.0004),
                (back - 0.007, -0.0004),
                (back - 0.006, 0.002),
            ]
            .map(|(d, r)| {
                let (p, _, n) = bow_section(front - d, a);
                p + n * (r - lip) - hinge
            })
            .to_vec()
        })
        .collect::<Vec<_>>();
    hatch.folded_channel(&rings);
}

fn rebate(frame: &mut MeshBuilder, y: f32, sign: f32, depth: f32) {
    // The aft return has to reach below the flare of the sash
    // guide. Their projected spans overlap even at the narrow toe.
    let overhang = if sign < 0. { 0.044 } else { 0.068 };
    let sockets = (0..=HATCH_STEPS)
        .map(|i| {
            let a = (HATCH_RAIL_A + overhang) * (2. * i as f32 / HATCH_STEPS as f32 - 1.);
            let corner = ((a.abs() - 0.78) / 0.22).clamp(0., 1.);
            // Opening the curved roof carries the lower ends of its bow
            // forward before it lifts clear. Recess the rebates here.
            let toe = if sign < 0. {
                0.021 - 0.002 * corner
            } else {
                depth - 0.013
            };
            // The front socket ends inside the painted lip. In the wing
            // photographs that lip continues smoothly into the side post.
            let bottom = if sign < 0. {
                0.024 - 0.002 * corner
            } else {
                0.024 + 0.011 * corner
            };
            let heel = if sign < 0. {
                toe + 0.0003
            } else {
                depth + 0.004
            };
            // The fixed rebate is tucked beneath the cap where the
            // moving panel overlaps it. Leave the side guide exposed.
            let seat = if sign < 0. {
                0.004 * ((1.01 - a.abs()) / 0.15).clamp(0., 1.)
            } else {
                0.
            };
            [
                (0.011, 0.001 + seat),
                (toe - 0.002, 0.001 + seat),
                (toe, 0.003 + seat),
                (toe, bottom),
                (heel, bottom),
                (heel + 0.001, bottom + 0.002),
                (heel, bottom + 0.004),
                (toe - 0.003, bottom + 0.004),
                (toe - 0.004, 0.005 + seat),
                (0.011, 0.005 + seat),
            ]
            .map(|(d, r)| {
                let (p, _, n) = bow_section(y + sign * d, a);
                p + n * r
            })
            .to_vec()
        })
        .collect::<Vec<_>>();
    frame.folded_channel(&sockets);
}

fn guide(frame: &mut MeshBuilder, y: f32, sign: f32, side: f32) {
    let reach = if sign < 0. { 0.006 } else { 0.003 };
    let rows = (0..=24)
        .map(|i| {
            let a =
                side * (HATCH_RAIL_A - 0.007 + (FRAC_PI_2 - HATCH_RAIL_A + 0.007) * i as f32 / 24.);
            // The upper end clears the rising hatch before the lip
            // flares out along the unobstructed edge of the light.
            let u = ((i as f32 - 1.) / 3.).clamp(0., 1.);
            let taper = if sign < 0. {
                (i as f32 / 24.).powi(2)
            } else {
                0.
            };
            let depth = POST_REBATE + reach + taper * 0.005;
            let end = 0.019 + (depth - 0.019) * u * u * (3. - 2. * u);
            [
                (0.011, -0.003),
                (0.013, -0.006),
                (end - 0.002, -0.006),
                (end, -0.005),
                (end, -0.003),
                (0.017, -0.003),
                (0.017, 0.019),
                (end, 0.019),
                (end, 0.023),
                (0.011, 0.023),
            ]
            .map(|(d, r)| {
                let (p, _, n) = bow_section(y + sign * d, a);
                p + n * r
            })
            .to_vec()
        })
        .collect::<Vec<_>>();
    frame.folded_channel(&rows);
}

// The stepped guide ends are visible beyond both latch pins in
// Z-4986 and on the far posts in the two wing views. The outer
// corners triangulate to about 317 mm off centre at z = 735 mm.
fn guide_end(frame: &mut MeshBuilder, y: f32, side: f32) {
    let rows = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.;
            let a = side * (HATCH_RAIL_A - 0.037 + t * 0.031);
            let (base, _, normal) = bow_section(y, a);
            let back = 0.0145 + 0.0045 * t * t;
            let height = 0.0073 - 0.0035 * t;
            let front = 0.0105 + 0.001 * t;
            [
                (front, 0.0036),
                (front, -height + 0.0014),
                (front + 0.001, -height + 0.0001),
                (back - 0.0008, -height),
                (back, -height + 0.0006),
                (back, -height + 0.0022),
                (back - 0.001, -height + 0.0031),
                (back - 0.001, 0.0036),
            ]
            .map(|(d, h)| base - Vec3::Y * d + normal * h)
            .to_vec()
        })
        .collect::<Vec<_>>();
    frame.folded_channel(&rows);
}

fn hinge_leaf(frame: &mut MeshBuilder, hatch: &mut MeshBuilder, hinge: Vec3, side: f32) {
    let pin = Vec3::X * (side * 0.057);
    let c = hinge + pin;
    let x = Vec3::X;
    let y = Vec3::Y;
    let z = Vec3::Z;
    for sign in [-1., 1.] {
        let root = c + x * (sign * 0.016);
        frame.tube(root - x * 0.005, root + x * 0.005, 0.008, 0.008, 28);
        frame.casting(
            root - z * 0.009 - y * 0.004,
            x * 0.005,
            y * 0.009,
            z * 0.009,
            0.002,
        );
        frame.screw(root + x * (sign * 0.005), sign * x, 0.0038, 0.);
    }
    hatch.tube(pin - x * 0.010, pin + x * 0.010, 0.008, 0.008, 28);
    let reach = y * HATCH_REBATES.1 - z * 0.009;
    hatch.casting(
        pin + reach * 0.52,
        x * 0.009,
        reach * 0.54,
        reach.cross(x).normalize() * 0.0025,
        0.002,
    );
    hatch.casting(
        pin + reach - z * 0.002,
        x * 0.010,
        y * 0.009,
        z * 0.004,
        0.003,
    );
    for t in [-1., 1.] {
        hatch.screw(
            pin + reach + z * 0.002 + y * (t * 0.005),
            z,
            0.0025,
            side * t,
        );
    }
}
