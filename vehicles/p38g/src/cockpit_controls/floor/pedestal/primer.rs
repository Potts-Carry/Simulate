//! T.O. 01-75F-1 Fig. 5 and the wing photographs. The inclined
//! plinth and handle share an axis. Flange thickness and the
//! concealed skirt are inferred.

use super::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, Parts, Vec3, X, Y, Z, fixed, mat};
use crate::mesh::plate::punched_plate;
use glam::Quat;
use std::f32::consts::TAU;

const ORIGIN: Vec3 = Vec3::new(0.0591, 0.48665, -0.1039);
const LIFT: f32 = 0.04755;

pub(super) fn deck_height(y: f32) -> f32 {
    let (s, c) = super::RAKE.sin_cos();
    ORIGIN.z + ((y - ORIGIN.y) * s - LIFT) / c
}

pub(super) fn build(p: &mut Parts) -> [P38MeshPrim; 4] {
    let rotation = Quat::from_rotation_x(super::RAKE);
    let u = rotation * Y;
    let n = rotation * Z;
    let plate = base(p, u, n, rotation);
    collar(p, u, n);

    let [grip, label] = handle(p, u, n);
    [
        grip,
        label,
        sectors(u, n),
        fixed(
            "/P38g/CockpitInterior/Pedestal/PrimerDeck",
            P38PartRole::CabinInterior,
            mat([0.014, 0.012, 0.011], 0.1, 0.41),
            plate,
        ),
    ]
}

// Straight tangents meet a two-inch outside radius. The narrow nose
// runs below the regulator and the inner edge returns behind the duct.
fn base(p: &mut Parts, up: Vec3, n: Vec3, rotation: Quat) -> MeshBuilder {
    let deck = ORIGIN - n * LIFT;
    let mut edge = vec![[-0.0299, 0.0464], [0.0006, 0.0926]];
    for i in 0..=26 {
        let (s, c) = (0.539 - 1.479 * i as f32 / 26.).sin_cos();
        edge.push([-0.0032 + 0.0508 * c, 0.0508 * s]);
    }
    edge.push([-0.0299, -0.082]);
    let layer = |mesh: &mut MeshBuilder, profile: [(f32, f32); 4]| {
        let [(bottom, _), _, _, (top, _)] = profile;
        let rows = profile.map(|(h, k)| {
            edge.iter()
                .map(|&[x, y]| deck + n * h + (X * x + up * y) * k)
                .collect()
        });
        mesh.loft(&rows, false, Inside::Axis);
        let [back, _, _, front] = rows;
        mesh.cast_face(&back, deck + n * bottom, -n);
        mesh.cast_face(&front, deck + n * top, n);
    };
    layer(
        &mut p.case,
        [
            (-0.030, 0.873),
            (-0.029, 0.909),
            (-0.005, 0.962),
            (-0.003, 0.978),
        ],
    );
    layer(
        &mut p.metal,
        [
            (-0.0035, 0.991),
            (-0.003, 1.),
            (-0.0016, 1.),
            (-0.0012, 0.995),
        ],
    );
    let face: Vec<_> = edge.iter().map(|&[x, y]| [x * 0.982, y * 0.982]).collect();
    punched_plate(&face, 0.00064, &[([0., 0.], 0.017)]).placed(
        deck - n * 0.00064,
        rotation * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    )
}

fn collar(p: &mut Parts, up: Vec3, n: Vec3) {
    p.metal.revolve(
        ORIGIN,
        n,
        &[
            [-LIFT, 0.],
            [-LIFT, 0.02673],
            [-0.047, 0.02747],
            [-0.045, 0.02747],
            [-0.0445, 0.0266],
            [-0.0445, 0.0195],
            [-0.0438, 0.0187],
            [-0.041, 0.01768],
            [-0.034, 0.01768],
            [-0.033, 0.0171],
            [-0.031, 0.0165],
            [-0.0304, 0.0152],
            [-0.0304, 0.0117],
            [-0.0288, 0.0117],
            [-0.0285, 0.0113],
            [-0.02075, 0.00985],
            [-0.02075, 0.],
        ],
        56,
    );
    p.black
        .tube(ORIGIN - n * 0.042, ORIGIN - n * 0.036, 0.0184, 0.0184, 36);
    p.black
        .tube(ORIGIN - n * 0.0289, ORIGIN - n * 0.0269, 0.012, 0.012, 32);
    for a in [-1.14_f32, 1.14] {
        let (s, c) = a.sin_cos();
        let v = ORIGIN - n * 0.04415 + (X * s + up * c) * 0.02296;
        p.black.screw(v, n, 0.00284, 0.48 + a);
    }
    p.metal
        .screw(ORIGIN - n * 0.04415 - up * 0.02296, n, 0.00284, 0.63);
}

// The two dark sectors and the bright lower screw survive on the right
// wing plate. OFF appears in T.O. 01-75F-1, Section II. The side
// legends are inferred. US 2,012,721 Fig. 2 supplies a proxy for the
// three screw positions. The photographs do not identify the pump body.
fn sectors(up: Vec3, n: Vec3) -> P38MeshPrim {
    let mut disc = MeshBuilder::new();
    let c = ORIGIN - n * 0.0445;
    disc.revolve(
        c,
        n,
        &[
            [-0.00016, 0.01984],
            [-0.00016, 0.02628],
            [0.00025, 0.02628],
            [0.00035, 0.02612],
            [0.00035, 0.02001],
            [0.00025, 0.01984],
            [-0.00016, 0.01984],
        ],
        56,
    );
    fixed(
        "/P38g/CockpitInterior/Pedestal/primer_index/print",
        P38PartRole::DisplaySurface,
        mat([0.39, 0.36, 0.32], 0.42, 0.49),
        disc,
    )
    .printed(c, X, up, 0.0263)
}

// AirCorps Depot, Parker 401-AH. Its two legends, the break in the
// pinstripe and the tapered loop agree with both G scans. The part
// number and concealed stem are not established for this aircraft.
const WIDTH: f32 = 0.01436;
const LENGTH: f32 = 0.02628;

fn shape(angle: f32, up: Vec3) -> Vec3 {
    let (s, c) = angle.sin_cos();
    X * (WIDTH * s * (1. - 0.229 * c * c)) + up * (LENGTH * c)
}

fn drop(r: Vec3, up: Vec3) -> f32 {
    0.00371 * (r.x / WIDTH).powi(2) + 0.00406 * (r.dot(up) / LENGTH).powi(2)
}

// A countersunk hole runs through the crown. Keep the same engraving
// coordinates on both faces so the thin rim meets its backing cleanly.
fn cap(top: Vec3, up: Vec3, n: Vec3) -> MeshBuilder {
    let mut rings = Vec::new();
    for offset in [0., -0.00057] {
        for i in 0..=10 {
            let t = if offset == 0. { i } else { 10 - i } as f32 / 10.;
            let row = (0..64)
                .map(|j| {
                    let a = TAU * j as f32 / 64.;
                    let (s, c) = a.sin_cos();
                    let hole = (X * s + up * c) * 0.00404;
                    let r = hole.lerp(shape(a, up) * 0.989, t);
                    top + r + n * (offset - drop(r, up))
                })
                .collect();
            rings.push(row);
        }
    }
    rings.extend_from_within(..1);
    let mut cap = MeshBuilder::new();
    cap.loft(&rings, false, Inside::Winding);
    cap
}

fn handle(p: &mut Parts, up: Vec3, n: Vec3) -> [P38MeshPrim; 2] {
    let top = ORIGIN + n * 0.0028;
    let mut grip = MeshBuilder::new();
    shoulder(&mut grip, top, up, n);
    p.metal.screw(top - n * 0.00078, n, 0.00386, -0.31);
    [
        fixed(
            "/P38g/CockpitInterior/Pedestal/PrimerGrip",
            P38PartRole::CabinInterior,
            mat([0.009, 0.008, 0.007], 0., 0.239),
            grip,
        ),
        fixed(
            "/P38g/CockpitInterior/Pedestal/primer_handle/print",
            P38PartRole::DisplaySurface,
            mat([0.008, 0.007, 0.007], 0., 0.282),
            cap(top, up, n),
        )
        .printed(top, X, up, 0.0269),
    ]
}

// The fine serrations end at the shoulder. Their count is estimated
// from the ridges visible on the near edge of the donor knob.
fn shoulder(grip: &mut MeshBuilder, top: Vec3, up: Vec3, n: Vec3) {
    let levels = [
        (0., 0.0100, -0.02387, 0.),
        (0., 0.0111, -0.02315, 0.),
        (0., 0.01123, -0.01149, 0.),
        (0., 0.0117, -0.00986, 0.),
        (0.13, 0.01069, -0.00819, 0.),
        (0.7, 0.00375, -0.00525, 0.),
        (0.958, 0., -0.00321, 0.),
        (0.993, 0., -0.00259, 1.),
        (1., 0., -0.00109, 1.),
        (0.983, 0., -0.00049, 0.),
    ];
    let edge: Vec<Vec3> = (0..280)
        .map(|j| shape(-TAU * j as f32 / 280., up))
        .collect();
    let mut rings: Vec<Vec<Vec3>> = levels
        .into_iter()
        .map(|(w, b, h, k)| {
            edge.iter()
                .enumerate()
                .map(|(i, &v)| {
                    let tooth = if i % 2 == 0 { 0.00022 * k } else { 0. };
                    let r = v * w + v.normalize() * (b - tooth);
                    top + r + n * (h - w * drop(r, up))
                })
                .collect()
        })
        .collect();
    for i in (2..=5).rev() {
        let row = edge
            .iter()
            .map(|&v| {
                let r = v * (i as f32 / 6.);
                top + r - n * (0.00050 + drop(r, up))
            })
            .collect();
        rings.push(row);
    }
    grip.loft(&rings, false, Inside::Winding);
    for (ring, d, sign) in [(rings.first(), -0.02387, -1.), (rings.last(), -0.0005, 1.)] {
        if let Some(row) = ring {
            grip.cast_face(row, top + n * d, sign * n);
        }
    }
}
