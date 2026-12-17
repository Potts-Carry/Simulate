//! The inboard and outboard cheeks share a transverse upper shaft.
//! Their length and separation are inferred from the two heel axes,
//! the projected flange edges and clearance below the switch box.
//! The concealed crosshead and bearing sections are estimates.

use super::{CENTRE, HEEL_Z, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed, mat};
use crate::cockpit_reservation::{FORWARD_BULKHEAD_FS_IN, RUDDER_PEDAL_FS_IN};
use crate::drawing::fs_to_y;
use crate::mesh::plate::punched_plate;
use glam::Quat;
use std::f32::consts::{FRAC_PI_2, PI};

const LENGTH: f32 = 0.244475;
const ANGLE: f32 = 15_f32.to_radians();
const OUTER: f32 = 0.0929;
// A narrower support obscures the innermost two perforations when
// seen from the starboard wing. The opposing heels constrain the span.
const INNER: f32 = 0.097;
const INNER_BEARING: f32 = INNER + 0.0225;
const WEB: f32 = 0.0032;

fn up() -> Vec3 {
    Quat::from_rotation_x(-ANGLE) * Z
}
fn forward() -> Vec3 {
    Quat::from_rotation_x(-ANGLE) * Y
}
pub(super) fn offset() -> Vec3 {
    up() * LENGTH
}
pub(super) fn rise() -> f32 {
    offset().z
}

pub(super) fn build(
    frame: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    blocks: &mut MeshBuilder,
    heel: Vec3,
    pivot: Vec3,
    side: f32,
) {
    let out = X * side;
    roller(metal, heel, out);
    shaft(metal, pivot, out);
    for d in [-INNER, OUTER] {
        let root = heel + out * d;
        flanges(frame, metal, root, out);
    }
    lock(frame, metal, heel + out * OUTER, out);
    bearing(blocks, pivot + out * 0.114, out, 0.0154);
    bearing(blocks, pivot - out * INNER_BEARING, -out, 0.012);
}

// The heel and shaft pass through the webs. Round each end about
// its own bore so the thin aft flange stays clear of the two caps.
pub(super) fn arm(heel: Vec3, side: f32, outer: bool) -> MeshBuilder {
    let centre = heel + side * X * if outer { OUTER } else { -INNER };
    let semicircle = |i: i32, z, r| {
        let (s, c) = (PI * i as f32 / 24.).sin_cos();
        [c * r, z + s * r]
    };
    let mut rim = Vec::new();
    rim.extend((24..=48).map(|i| semicircle(i, 0., 0.0136)));
    rim.extend([
        [0.0136, 0.013],
        [0.0117, 0.028],
        [0.0117, 0.173],
        [0.013, 0.204],
        [0.019, LENGTH - 0.012],
    ]);
    rim.extend((0..=24).map(|i| semicircle(i, LENGTH, 0.019)));
    rim.extend([
        [-0.019, LENGTH - 0.012],
        [-0.013, 0.204],
        [-0.0117, 0.173],
        [-0.0117, 0.028],
        [-0.0136, 0.013],
    ]);
    rim.reverse();
    let ports = [([0., 0.], 0.00715), ([0., LENGTH], 0.01195)];
    let orient = Quat::from_rotation_x(-ANGLE) * Quat::from_rotation_z(FRAC_PI_2);
    punched_plate(&rim, WEB, &ports).placed(centre, orient)
}

fn flanges(frame: &mut MeshBuilder, pins: &mut MeshBuilder, p: Vec3, out: Vec3) {
    let u = up();
    let f = forward();
    for s in [-1., 1.] {
        let brim = |t: f32, d: f32| p + f * (s * d) + u * t;
        let edge = [
            brim(0.006, 0.0132),
            brim(0.013, 0.0132),
            brim(0.028, 0.01135),
            brim(0.173, 0.01135),
            brim(0.204, 0.0127),
            brim(LENGTH - 0.012, 0.0187),
            brim(LENGTH, 0.0187),
        ];
        let rails: Vec<_> = edge
            .iter()
            .map(|&q| {
                [
                    (-0.006, -0.001),
                    (-0.0065, -0.0004),
                    (-0.0065, 0.0004),
                    (-0.0058, 0.0011),
                    (0.0058, 0.0011),
                    (0.0065, 0.0004),
                    (0.0065, -0.0004),
                    (0.006, -0.001),
                ]
                .map(|(dx, d)| q + out * dx + f * (s * d))
                .to_vec()
            })
            .collect();
        frame.folded_channel(&rails);
        let scuff = edge.map(|q| q + f * s * 0.000985 - out * 0.0058);
        pins.conduit(&scuff, 0.00068, 8);
    }
}

fn roller(metal: &mut MeshBuilder, p: Vec3, out: Vec3) {
    metal.revolve(
        p,
        out,
        &[
            [-INNER - 0.0044, 0.],
            [-INNER - 0.0044, 0.0068],
            [-INNER - 0.0037, 0.0069],
            [-0.076, 0.0069],
            [-0.076, 0.0108],
            [-0.072, 0.0108],
            [-0.070, 0.0086],
            [-0.066, 0.0095],
            [0.066, 0.0095],
            [0.07, 0.0086],
            [0.072, 0.0108],
            [0.075, 0.0108],
            [0.076, 0.009],
            [0.083, 0.009],
            [0.084, 0.007],
            [0.0966, 0.007],
            [0.0966, 0.0089],
            [0.0977, 0.0089],
            [0.0977, 0.],
        ],
        36,
    );
    let end = p + out * 0.0977;
    metal.tube(end, end + out * 0.00195, 0.0061, 0.0057, 6);
    metal.screw(end + out * 0.00195, out, 0.00245, 0.54);
    // The inner face swings close to the shroud on the centre tunnel.
    // The pivot pin ends in a shallow head inside the width of the flanges.
    let cap = p - out * (INNER + 0.0044);
    metal.tube(cap, cap - out * 0.001, 0.00815, 0.00795, 24);
    metal.screw(cap - out * 0.001, -out, 0.0028, 0.39);
}

fn shaft(pins: &mut MeshBuilder, p: Vec3, out: Vec3) {
    pins.revolve(
        p,
        out,
        &[
            [-INNER - 0.0315, 0.],
            [-INNER - 0.0315, 0.0088],
            [-INNER - 0.0295, 0.009],
            [-INNER - 0.0055, 0.009],
            [-INNER - 0.0055, 0.0116],
            [-INNER + 0.0045, 0.0116],
            [-INNER + 0.0055, 0.015],
            [-INNER + 0.0145, 0.015],
            [-INNER + 0.0175, 0.0127],
            [0.073, 0.0127],
            [0.076, 0.015],
            [0.087, 0.015],
            [0.088, 0.0116],
            [0.097, 0.0116],
            [0.097, 0.009],
            [0.125, 0.009],
            [0.127, 0.0088],
            [0.127, 0.],
        ],
        40,
    );
}

fn bearing(blocks: &mut MeshBuilder, p: Vec3, out: Vec3, len: f32) {
    blocks.revolve(
        p,
        out,
        &[
            [-0.014, 0.0095],
            [-0.014, 0.012],
            [-0.013, 0.013],
            [-0.009, 0.013],
            [-0.009, 0.017],
            [-0.008, 0.018],
            [len - 0.004, 0.018],
            [len - 0.004, 0.020],
            [len, 0.020],
            [len, 0.0095],
            [-0.014, 0.0095],
        ],
        36,
    );
    for side in [-1., 1.] {
        let q = p + out * (len - 0.002) + Y * side * 0.021;
        blocks.casting(q, out * 0.002, Y * 0.011, Z * 0.009, 0.006);
        blocks.tube(q - out * 0.003, q - out * 0.005, 0.0055, 0.0055, 20);
        blocks.tube(q - out * 0.005, q - out * 0.008, 0.0045, 0.0045, 6);
        blocks.screw(q - out * 0.008, -out, 0.0029, side * 0.42);
    }
}

// The outboard lever and its narrow link follow the hanger, as in
// the fore-and-aft views in T.O. 01-75FB-1 figures 5 and 6.
fn lock(frame: &mut MeshBuilder, pins: &mut MeshBuilder, p: Vec3, out: Vec3) {
    let u = up();
    let aft = -forward();
    let seat = p + u * 0.019;
    let link = seat + aft * 0.0158;
    frame.tube(link, link + u * 0.169, 0.00245, 0.00245, 14);
    for t in [0., 0.102, 0.168] {
        let q = link + u * t;
        frame.casting(
            q - aft * 0.0038,
            aft * 0.0065,
            out * 0.004,
            u * 0.0035,
            0.0025,
        );
        pins.screw(q - out * 0.004, -out, 0.00275, t * 15.);
    }
    let head = link + u * 0.168;
    frame.casting(
        head + u * 0.004 - aft * 0.007,
        u * 0.015,
        aft * 0.011,
        out * 0.008,
        0.004,
    );
    for s in [-1., 1.] {
        let side = out * s;
        let q = head + side * 0.008;
        pins.tube(q, q + side * 0.0015, 0.0064, 0.0064, 16);
        pins.screw(q + side * 0.0015, side, 0.004, 0.613);
    }
    let foot = p + aft * 0.014;
    frame.casting(
        foot + u * 0.003,
        aft * 0.0055,
        u * 0.020,
        out * 0.0035,
        0.003,
    );
    frame.casting(
        foot - u * 0.019 + aft * 0.004,
        aft * 0.0115,
        u * 0.0035,
        out * 0.00635,
        0.0035,
    );
    for i in -1..=2 {
        let q = foot - u * 0.0224 + aft * (i as f32 * 0.0042 + 0.002);
        frame.tube(q - out * 0.0056, q + out * 0.0056, 0.00073, 0.00073, 8);
    }
    let axis = foot - u * 0.010;
    pins.tube(axis - out * 0.005, axis + out * 0.005, 0.0046, 0.0046, 20);
    pins.screw(axis - out * 0.005, -out, 0.003, 0.72);
}

pub(super) fn centre() -> P38MeshPrim {
    let mut bracket = MeshBuilder::new();
    let base = Vec3::new(0., fs_to_y(RUDDER_PEDAL_FS_IN), HEEL_Z + rise());
    let end = fs_to_y(FORWARD_BULKHEAD_FS_IN);
    let w = CENTRE - INNER_BEARING - 0.012;
    for s in [-1., 1.] {
        let cheek = [w - 0.004, w].map(|x| {
            [
                (-0.039, -0.012),
                (-0.034, -0.021),
                (end - base.y, -0.046),
                (end - base.y, 0.032),
                (-0.034, 0.020),
                (-0.039, 0.012),
            ]
            .map(|(y, z)| base + Vec3::new(x * s, y, z))
            .to_vec()
        });
        bracket.folded_channel(&cheek);
        for d in [-0.029, 0.028] {
            let p = base + X * (s * w) + Y * d;
            bracket.screw(p - X * (s * 0.004), -X * s, 0.004, 0.3);
        }
    }
    for y in [base.y, base.y + 0.134, end - 0.016] {
        let p = base.with_y(y);
        bracket.casting(p, X * (w - 0.0038), Y * 0.013, Z * 0.019, 0.006);
    }
    fixed(
        "/P38g/CockpitInterior/PedalBracket",
        P38PartRole::CabinInterior,
        mat([0.095, 0.105, 0.064], 0.26, 0.53),
        bracket,
    )
}
