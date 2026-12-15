//! Relief on the faces with no simulated hand. The recesses, stepped
//! lips and fan-shaped windows are estimates from the board of 43-2285.
//! Fixed ink lives in the instrument pack alongside the working dials.

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, EMPTY_INSTRUMENT, FACE_RECESS_M, Opening};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
const OUT: Vec3 = Vec3::NEG_Y;

pub(super) fn details(frame: DMat4, openings: &[Opening]) -> [P38MeshPrim; 4] {
    let mut edge = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut slots = MeshBuilder::new();
    let mut shadow = MeshBuilder::new();
    for o in openings {
        super::fittings::add_relief(&mut screws, &mut slots, o);
        if o.instrument != EMPTY_INSTRUMENT {
            continue;
        }
        let c = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
        let r = o.dial_radius();
        match o.slot.as_str() {
            "flap_and_gear_position" => windows(&mut shadow, &mut edge, c, r),
            "dual_indicator_right" | "dual_indicator_lower" => {
                let (offset, drop) = if o.slot == "dual_indicator_lower" {
                    (0.091, 0.012)
                } else {
                    (0.248, 0.48)
                };
                for side in [-1., 1.] {
                    let at = c + (side * offset * X - drop * Z) * r;
                    socket(&mut shadow, &mut edge, at, r * 0.074);
                }
            }
            "ammeter" => ammeter(&mut shadow, &mut edge, c, r),
            "carburetor_air_temperature" => thermometer(&mut shadow, &mut edge, c, r),
            _ => {}
        }
    }
    super::fittings::board_hardware(&mut screws, &mut slots);
    let detail = |name: &str, material, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/{name}"),
            P38PartRole::CabinInterior,
            material,
            frame,
            mesh,
        )
    };
    [
        detail("CaseMarkings", mat([0.24, 0.215, 0.17], 0.61, 0.42), edge),
        detail("ScaleMasks", mat([0.021, 0.021, 0.021], 0.12, 0.66), shadow),
        detail("Screws", mat([0.096, 0.093, 0.083], 0.74, 0.3), screws),
        detail("Slots", mat([0.009, 0.009, 0.01], 0., 0.89), slots),
    ]
}

fn socket(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3, size: f32) {
    black.revolve(
        c,
        OUT,
        &[
            [0., size * 1.18],
            [0.001, size * 1.12],
            [0.00135, size * 0.99],
            [0.00135, size * 0.51],
            [0.0005, size * 0.47],
            [0.0005, 0.],
        ],
        30,
    );
    metal.revolve(
        c,
        OUT,
        &[
            [0.0006, size * 0.43],
            [0.0014, size * 0.46],
            [0.00155, size * 0.35],
            [0.00155, size * 0.25],
            [0.00075, size * 0.25],
        ],
        24,
    );
}

fn windows(shadow: &mut MeshBuilder, edge: &mut MeshBuilder, c: Vec3, r: f32) {
    for side in [-1., 1.] {
        let well = c + (side * 0.37 * X - 0.105 * Z) * r;
        let y = OUT * 0.0006;
        let u = (side * 0.81 * X + 0.59 * Z) * r;
        let v = OUT.cross(u);
        shadow.casting(well + y, u * 0.13, v * 0.08, y, 0.0022);
        let rim = well + y * 2.1;
        for k in [-1., 1.] {
            let lip = rim + v * 0.074 * k;
            edge.tube(lip - u * 0.084, lip + u * 0.084, 0.00038, 0.00038, 8);
        }
        socket(shadow, edge, well + y * 2., r * 0.036);
    }
    socket(shadow, edge, c + Z * (0.48 * r), r * 0.079);
    let flap = c - Z * 0.69 * r;
    shadow.casting(
        flap + OUT * 0.0006,
        X * 0.28 * r,
        Z * 0.075 * r,
        OUT * 0.00059,
        0.0013,
    );
    for k in [-1., 1.] {
        let lip = flap + Z * (0.069 * r * k) + OUT * 0.0012;
        edge.tube(lip - X * 0.24 * r, lip + X * 0.24 * r, 0.00037, 0.00037, 8);
    }
}

fn ammeter(shadow: &mut MeshBuilder, edge: &mut MeshBuilder, c: Vec3, r: f32) {
    // An eccentric mask leaves the upper segment of the scale exposed.
    let mut lip = Vec::<Vec3>::new();
    for i in 0..=40 {
        let a = (i as f32 / 40. - 0.5) * 1.96;
        let x = 0.705 * a.sin();
        let p = c + (X * x + Z * (0.705 * a.cos() - 0.58)) * r;
        let q = c + (X * x - Z * (0.94 - x * x).sqrt()) * r;
        let at = p + OUT * 0.00155;
        if let Some(&last) = lip.last() {
            let below = c + (last - c).dot(X) * X;
            let other = below - Z * (0.94 * r * r - (below - c).length_squared()).sqrt();
            shadow.polygon(&[last, at, q + OUT * 0.00155, other + OUT * 0.00155], OUT);
            shadow.polygon(&[last, at, p, last - OUT * 0.00155], Z);
        }
        lip.push(at);
    }
    edge.conduit(&lip, 0.00028, 8);
}

fn thermometer(shadow: &mut MeshBuilder, edge: &mut MeshBuilder, c: Vec3, r: f32) {
    let arc = |radius: f32, depth: f32| {
        (0..=40)
            .map(|i| {
                let a = (i as f32 / 40. - 0.5) * 1.82;
                let (s, cos) = a.sin_cos();
                c + ((X * s + Z * cos) * radius - Z * 0.43) * r + OUT * depth
            })
            .collect::<Vec<_>>()
    };
    let upper = arc(0.777, 0.00096);
    for edge in upper.windows(2) {
        if let &[a, b] = edge {
            shadow.polygon(&[a, b, b - OUT * 0.00096, a - OUT * 0.00096], Z);
        }
    }
    edge.conduit(&upper, 0.00025, 8);
}
