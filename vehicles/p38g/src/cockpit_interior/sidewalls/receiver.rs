//! Range receiver below the starboard switch bank. Z-4972 fixes the
//! hanging plug and knob silhouettes. The later right-side photograph
//! (Pilot's Flight Operating Instructions P-38H/J/L, fig. 7) helps constrain the rake and cradle.
//! Receiver type and finish are uncertain. T.O. 01-75FB-1, fig. 8
//! shows another face and the plug on the opposite side.
//!
//! Size proxy: <https://www.si.edu/object/receiver-radio-range-bc-1206-fairchild-pt-26%3Anasm_A19601725000>.
//! Dial pattern: Airborne Radio Equipment Handbook, p. 107.
//! <https://www.radiomanual.info/schemi/Surplus_Handbooks/Airborne_radio_equipment_handbook_1943.pdf#page=117>

mod panel;
mod support;

const STAYS: [f32; 2] = [96., 121.];
const FEET: [f32; 2] = [-32., 32.];

pub(super) fn passages() -> Vec<([f32; 2], [f32; 2])> {
    FEET.into_iter()
        .flat_map(|x| {
            STAYS.map(|depth| {
                let a = at(x, 57., -depth);
                ([-a.y, a.z + 0.0034], [0.0124, 0.0083])
            })
        })
        .collect()
}

use glam::Vec3;

use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::COCKPIT_GREEN;

// In the receiver face, U runs aft and V outboard. Local dimensions
// are in mm and the mounting station is in airframe metres.
const ORIGIN: Vec3 = Vec3::new(0.31711, 0.21055, 0.07505);
const U: Vec3 = Vec3::new(0.059056, -0.964617, -0.256956);
const V: Vec3 = Vec3::new(0.998212, 0.059454, 0.006226);
const N: Vec3 = Vec3::new(0.009272, -0.256864, 0.966403);
const W: f32 = 4.5 * INCH_M * 0.5;
const H: f32 = 4.375 * INCH_M * 0.5;
const DEPTH: f32 = 7.5 * INCH_M - 0.022;

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    ORIGIN + (U * x + V * y + N * z) * 0.001
}

struct Receiver {
    chassis: MeshBuilder,
    plate: MeshBuilder,
    trim: MeshBuilder,
    grip: MeshBuilder,
    scale: MeshBuilder,
    lead: MeshBuilder,
    cradle: MeshBuilder,
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut r = Receiver {
        chassis: MeshBuilder::new(),
        plate: MeshBuilder::new(),
        trim: MeshBuilder::new(),
        grip: MeshBuilder::new(),
        scale: MeshBuilder::new(),
        lead: MeshBuilder::new(),
        cradle: MeshBuilder::new(),
    };
    enclosure(&mut r);
    panel::build(&mut r);
    support::build(&mut r);
    [
        ("Case", mat([0.37, 0.353, 0.301], 0.49, 0.452), r.chassis),
        ("Cover", mat([0.015, 0.016, 0.015], 0.23, 0.525), r.plate),
        ("Bezels", mat([0.379, 0.36, 0.308], 0.76, 0.31), r.trim),
        ("Knobs", mat([0.264, 0.24, 0.174], 0.045, 0.268), r.grip),
        ("Dial", mat([0.141, 0.132, 0.107], 0.09, 0.492), r.scale),
        ("Cord", mat([0.023, 0.021, 0.018], 0.045, 0.331), r.lead),
        ("Mount", COCKPIT_GREEN, r.cradle),
    ]
    .into_iter()
    .map(|(key, m, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/RangeReceiver/{key}"),
            P38PartRole::CabinInterior,
            m,
            mesh,
        )
    })
    .collect()
}

fn enclosure(r: &mut Receiver) {
    let back = ORIGIN - N * DEPTH;
    let rim = ORIGIN - N * 0.004;
    let body = (back + N * 0.001 + rim) * 0.5;
    r.chassis.casting(
        body,
        U * (W - 0.001),
        V * (H - 0.001),
        N * ((DEPTH - 0.005) * 0.5),
        0.004,
    );
    r.chassis.casting(
        back + N * 0.002,
        U * (W - 0.0005),
        V * (H - 0.0005),
        N * 0.002,
        0.003,
    );
    r.plate
        .casting(ORIGIN - N * 0.002, U * W, V * H, N * 0.002, 0.0028);
    for side in [-1., 1.] {
        r.plate.casting(
            at(51.5 * side, 0., 0.35),
            U * 0.0048,
            V * 0.0545,
            N * 0.00065,
            0.0025,
        );
        for sign in [-1., 1.] {
            r.trim.screw(
                at(51.5 * side, 43. * sign, 0.98),
                N,
                0.0032,
                0.51 * side - 0.85 * sign,
            );
            r.trim.screw(
                at(48. * side, 1., -9.) + V * (H - 0.002) * sign,
                V * sign,
                0.0027,
                side + sign * 0.36,
            );
        }
    }
    r.trim.screw(at(-20.6, -38.1, 0.), N, 0.0032, 0.33);
    // The two marks on the inboard side are visible in fig. 7 but
    // their lettering cannot be recovered.
    for (depth, height) in [(26., 10.), (47., 7.5)] {
        let p = at(2., 1., -depth) - V * H;
        r.plate
            .casting(p, U * 0.024, N * (height * 0.001), V * 0.0007, 0.0013);
        for s in [-1., 1.] {
            r.trim.tube(
                p + s * U * 0.021 - V * 0.0007,
                p + s * U * 0.021 - V * 0.0011,
                0.0016,
                0.00135,
                10,
            );
        }
    }
}
