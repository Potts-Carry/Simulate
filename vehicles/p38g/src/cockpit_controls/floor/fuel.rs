//! Fuel selector pair and boost switch panel on the port side of the
//! seat. T.O. 01-75FB-1 fig. 9 gives the orientation and the different
//! pointer positions. The depth behind the plate is estimated.

use super::{
    CADMIUM, ENAMEL_BLACK, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed,
};
use crate::cockpit_controls::KNOB_IVORY;
use crate::mesh::fair_curve;
use std::f32::consts::TAU;

const FACE: Vec3 = Vec3::new(-0.338, 0.027, -0.045);

pub(super) fn selectors() -> Vec<P38MeshPrim> {
    let mut panel = MeshBuilder::new();
    let mut labels = MeshBuilder::new();
    let mut hose = MeshBuilder::new();
    let mut chrome = MeshBuilder::new();
    let depth = (FACE.x - crate::cockpit_interior::sidewalls::port_liner::FACE - 0.00065) * 0.5;
    panel.casting(FACE - X * depth, Y * 0.202, Z * 0.065, X * depth, 0.015);
    for i in [-1., 1.] {
        let a = FACE + Y * i * 0.072;
        let axis = if i > 0. { Z } else { Y };
        scale(&mut labels, &mut panel, a);
        handle(&mut chrome, &mut panel, a, axis);
        let pipe = a - X * 0.033 - Z * 0.065;
        chrome.tube(pipe, pipe - Z * 0.016, 0.014, 0.013, 6);
        hose.conduit(
            &fair_curve(
                &[
                    pipe - Z * 0.013,
                    pipe - Z * 0.048,
                    Vec3::new(-0.355, pipe.y - 0.035, -0.18),
                    Vec3::new(-0.339, pipe.y - 0.142, -0.188),
                ],
                4,
            ),
            0.007,
            12,
        );
        for s in [-1., 1.] {
            chrome.screw(
                FACE + Y * i * 0.186 + Z * s * 0.052,
                X,
                0.0037,
                i * 0.42 + s,
            );
        }
    }
    let pad = FACE - Y * 0.155 + Z * 0.083;
    panel.casting(pad - X * 0.023, Y * 0.047, Z * 0.028, X * 0.023, 0.005);
    chrome.casting(pad, Y * 0.047, Z * 0.028, X * 0.0015, 0.004);
    panel.casting(pad + X * 0.002, Y * 0.043, Z * 0.024, X * 0.001, 0.002);
    for s in [-1., 1.] {
        chrome.toggle(pad + Y * s * 0.019 + X * 0.003, X, -Z * 0.41, 0.94);
    }
    [
        ("", ENAMEL_BLACK, panel),
        ("/Scales", KNOB_IVORY, labels),
        ("/Hoses", GRIP_WORN, hose),
        ("/Pointers", CADMIUM, chrome),
    ]
    .into_iter()
    .map(|(suffix, mat, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/FuelSelectors{suffix}"),
            P38PartRole::CabinInterior,
            mat,
            b,
        )
    })
    .collect()
}

fn scale(print: &mut MeshBuilder, body: &mut MeshBuilder, a: Vec3) {
    body.tube(a, a + X * 0.002, 0.054, 0.054, 48);
    for i in 0..8 {
        let (s, c) = (TAU * (i as f32 + 0.5) / 8.).sin_cos();
        let r = Y * s + Z * c;
        print.slab(
            a + X * 0.0022 + r * 0.033,
            X * 0.00025,
            r * 0.019,
            X.cross(r) * 0.00075,
        );
    }
    print.revolve(
        a,
        X,
        &[
            [0.002, 0.053],
            [0.0024, 0.0525],
            [0.0024, 0.051],
            [0.002, 0.0505],
        ],
        56,
    );
}

fn handle(chrome: &mut MeshBuilder, body: &mut MeshBuilder, a: Vec3, d: Vec3) {
    chrome.revolve(
        a,
        X,
        &[
            [0., 0.021],
            [0.003, 0.021],
            [0.008, 0.018],
            [0.010, 0.015],
            [0.010, 0.013],
            [0.014, 0.012],
        ],
        26,
    );
    let axis = X.cross(d);
    chrome.casting(a + X * 0.019, d * 0.054, axis * 0.010, X * 0.006, 0.009);
    body.casting(a + X * 0.025, d * 0.046, axis * 0.006, X * 0.001, 0.005);
    chrome.screw(a + X * 0.026, X, 0.005, 0.88);
    for sign in [-1., 1.] {
        chrome.screw(
            a + X * 0.002 + Z * 0.032 + Y * sign * 0.041,
            X,
            0.0027,
            sign * 0.15,
        );
    }
}
