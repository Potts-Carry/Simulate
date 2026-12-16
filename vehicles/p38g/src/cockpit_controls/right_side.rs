//! Starboard flap quadrant. The cap triangulates between
//! Z-4972 and Z-4986. The offset at the top of the lever and the curved
//! gate follow the oblique view. The detent spacing is an estimate.
//! The curved trigger projects below the ball in both views.

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, WORN_STEEL, control, turn};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use crate::stations::COCKPIT_GREEN;
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const PIVOT: Vec3 = Vec3::new(0.386, 0.552, 0.159);
const CAP: Vec3 = Vec3::new(0.341, 0.551, 0.368);
// T.O. 01-75F-1, flap control (printed p. 24): DOWN is aft.
const STEP: f32 = 0.174;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = flap_lever();
    prims.extend(flank());
    prims
}

fn flap_lever() -> Vec<P38MeshPrim> {
    let joint = [turn("flap_selector", PIVOT, X, STEP, 1.)];
    let mut arm = MeshBuilder::new();
    let mut knob = MeshBuilder::new();
    let mut lever = MeshBuilder::new();
    let mut trigger = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let base = PIVOT + Z * 0.060;
    arm.casting(base, Z * 0.060, Y * 0.009, X * 0.0035, 0.003);
    arm.revolve(
        PIVOT,
        X,
        &[
            [-0.007, 0.],
            [-0.007, 0.014],
            [-0.006, 0.017],
            [0.006, 0.017],
            [0.007, 0.014],
            [0.007, 0.],
        ],
        24,
    );
    crank(&mut lever, &mut knob, &mut arm);
    catch(&mut trigger, &mut hardware);
    [
        ("", ENAMEL_BLACK, arm),
        ("/Knob", mat([0.011, 0.010, 0.008], 0.12, 0.155), knob),
        ("/Stem", mat([0.293, 0.298, 0.268], 0.56, 0.36), lever),
        ("/Trigger", WORN_STEEL, trigger),
        ("/Wear", CADMIUM, hardware),
    ]
    .into_iter()
    .map(|(label, finish, mesh)| {
        let path = format!("/P38g/CockpitInterior/FlapLever{label}");
        control(&path, finish, mesh, &joint)
    })
    .collect()
}

fn crank(stem: &mut MeshBuilder, knob: &mut MeshBuilder, collar: &mut MeshBuilder) {
    let path = fair_curve(
        &[
            Vec3::new(0.386, 0.552, 0.269),
            Vec3::new(0.385, 0.552, 0.283),
            Vec3::new(0.382, 0.552, 0.294),
            Vec3::new(0.371, 0.552, 0.311),
            Vec3::new(0.355, 0.550, 0.332),
            Vec3::new(0.345, 0.550, 0.351),
            CAP,
        ],
        6,
    );
    stem.conduit(&path, 0.0057, 20);
    let n = Vec3::new(-0.3, 0., 0.955).normalize();
    stem.tube(CAP - n * 0.021, CAP - n * 0.009, 0.0056, 0.0084, 24);
    collar.tube(CAP - n * 0.015, CAP, 0.0087, 0.009, 24);
    knob.ellipsoid(CAP, Vec3::splat(0.0137), 36, 22);
}

// The two photos separate the flat finger pad from the release link
// running behind the elbow. The lower attachment is hidden by the sector.
fn catch(trigger: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let pin = Vec3::new(0.355, 0.550, 0.332);
    let end = Vec3::new(0.331, 0.541, 0.329);
    let pivot = pin - Y * 0.009;
    let along = (pivot - end).normalize();
    trigger.casting(
        pivot.lerp(end, 0.5),
        along * 0.014,
        Y * 0.0048,
        along.cross(Y) * 0.0026,
        0.002,
    );
    metal.tube(pivot - Y * 0.004, pin + Y * 0.009, 0.0045, 0.0045, 18);
    metal.screw(pivot - Y * 0.004, -Y, 0.0032, 0.47);
    let link = fair_curve(
        &[
            pivot,
            Vec3::new(0.348, 0.541, 0.323),
            Vec3::new(0.342, 0.541, 0.308),
            Vec3::new(0.341, 0.541, 0.298),
            Vec3::new(0.35, 0.542, 0.293),
            Vec3::new(0.371, 0.544, 0.292),
            Vec3::new(0.381, 0.546, 0.268),
        ],
        5,
    );
    trigger.conduit(&link, 0.0025, 16);
    let bolt = Vec3::new(0.378, 0.546, 0.27);
    metal.tube(bolt - X * 0.005, bolt + X * 0.012, 0.004, 0.004, 14);
    metal.screw(bolt - X * 0.005, -X, 0.0046, 0.96);
}

fn flank() -> Vec<P38MeshPrim> {
    let mut body = MeshBuilder::new();
    let mut channel = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
    let mut cover = MeshBuilder::new();
    let mut dark = MeshBuilder::new();
    let mut cable = MeshBuilder::new();
    enclosure(&mut body, &mut cover, &mut trim);
    sector(&mut channel, &mut trim, &mut dark);
    apron(&mut cover, &mut trim, &mut dark);
    conduit(&mut cable, &mut trim);
    rim(&mut dark, &mut trim);
    [
        ("", COCKPIT_GREEN, body),
        ("/Cover", mat([0.224, 0.249, 0.196], 0.19, 0.49), cover),
        ("/Detents", CADMIUM, trim),
        ("/Sector", mat([0.11, 0.12, 0.1], 0.53, 0.42), channel),
        ("/Channel", GRIP_BLACK, dark),
        ("/Sheath", mat([0.43, 0.40, 0.32], 0., 0.60), cable),
    ]
    .into_iter()
    .map(|(label, finish, mesh)| {
        let path = format!("/P38g/CockpitInterior/FlapGate{label}");
        fixed(&path, P38PartRole::CabinInterior, finish, mesh)
    })
    .collect()
}

fn enclosure(body: &mut MeshBuilder, cover: &mut MeshBuilder, trim: &mut MeshBuilder) {
    // The moving arm passes between two cheeks. Its cross pin seats
    // between the bosses at each end of the shaft.
    for (x, width) in [(0.366, 0.0105), (0.412, 0.016)] {
        body.casting(
            Vec3::new(x, 0.543, 0.151),
            Y * 0.091,
            Z * 0.067,
            X * width,
            0.008,
        );
    }
    body.casting(PIVOT - Z * 0.064, Y * 0.080, X * 0.038, Z * 0.010, 0.005);
    for side in [-1., 1.] {
        trim.tube(
            PIVOT + X * side * 0.0072,
            PIVOT + X * side * 0.012,
            0.013,
            0.015,
            24,
        );
    }
    let plate = [
        (0.574, 0.101),
        (0.574, 0.251),
        (0.570, 0.263),
        (0.56, 0.269),
        (0.509, 0.270),
        (0.484, 0.265),
        (0.462, 0.252),
        (0.450, 0.237),
        (0.448, 0.224),
        (0.448, 0.102),
        (0.454, 0.097),
        (0.568, 0.097),
    ];
    let rows = [0.350, 0.357].map(|x| plate.iter().map(|&(y, z)| Vec3::new(x, y, z)).collect());
    cover.loft(&rows, true, Inside::Axis);
    let top = Vec3::new(0.349, 0.516, 0.246);
    trim.casting(top, Y * 0.045, Z * 0.013, -X * 0.0014, 0.004);
    for (y, z, r) in [
        (0.551, 0.248, 0.0043),
        (0.484, 0.245, 0.0043),
        (0.566, 0.104, 0.0038),
        (0.459, 0.11, 0.0038),
    ] {
        let q = Vec3::new(if z > 0.2 { 0.3476 } else { 0.350 }, y, z);
        trim.screw(q, -X, r, y * 137.);
    }
    let handle = fair_curve(
        &[
            Vec3::new(0.35, 0.526, 0.21),
            Vec3::new(0.342, 0.525, 0.206),
            Vec3::new(0.34, 0.52, 0.193),
            Vec3::new(0.34, 0.507, 0.141),
            Vec3::new(0.343, 0.503, 0.137),
            Vec3::new(0.35, 0.501, 0.136),
        ],
        4,
    );
    cover.conduit(&handle, 0.00235, 12);
}

fn sector(rails: &mut MeshBuilder, metal: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let dir = |t: f32| Vec3::new(0., t.sin(), t.cos());
    for s in [-1., 1.] {
        let point = |i: i32| dir(-0.754 + i as f32 * 0.031);
        let rings = (0..=42)
            .map(|i| {
                let n = point(i);
                let a = PIVOT + X * s * 0.008;
                let b = PIVOT + X * s * 0.026;
                vec![a + n * 0.061, a + n * 0.098, b + n * 0.098, b + n * 0.061]
            })
            .collect::<Vec<_>>();
        rails.loft(&rings, true, Inside::Axis);
        let bead: Vec<_> = (0..=42)
            .map(|i| PIVOT + X * s * 0.011 + point(i) * 0.098)
            .collect();
        dark.conduit(&bead, 0.002, 10);
        for i in [2, 39] {
            metal.screw(
                PIVOT + X * s * 0.019 + point(i) * 0.098,
                point(i),
                0.0036,
                0.81 * i as f32,
            );
        }
    }
    for i in -1..=3 {
        let n = dir(-STEP * (i as f32 - 0.5));
        let c = PIVOT + X * 0.017 + n * 0.099;
        metal.casting(c, X * 0.008, n * 0.002, X.cross(n) * 0.0025, 0.0015);
    }
}

fn apron(cover: &mut MeshBuilder, trim: &mut MeshBuilder, dark: &mut MeshBuilder) {
    // Folded shroud just ahead of the handle, open at the rear.
    let p = Vec3::new(0.328, 0.612, 0.266);
    let rings = (0..=16)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::FRAC_PI_2 / 16.;
            let out = Z * angle.sin() - Y * angle.cos();
            let a = p + out * 0.018;
            let b = a + X * 0.075;
            vec![a, b, b + out * 0.002, a + out * 0.002]
        })
        .collect::<Vec<_>>();
    cover.loft(&rings, true, Inside::Axis);
    let top = p + Z * 0.019;
    cover.casting(
        top + Y * 0.005 + X * 0.0375,
        Y * 0.006,
        -X * 0.0375,
        Z * 0.0011,
        0.001,
    );
    for (dx, w) in [(0.007, 0.007), (0.068, 0.007)] {
        let c = p + X * dx - Y * 0.019 - Z * 0.043;
        cover.casting(c, X * w, Z * 0.044, Y * 0.0016, 0.0011);
        let q = c - Y * 0.0014 + Z * 0.016;
        trim.screw(q, -Y, 0.0043, 0.41);
        let end = c - Z * 0.039;
        dark.casting(end + Y * 0.011, X * w, Y * 0.013, Z * 0.003, 0.002);
    }
    for x in [0.005, 0.067] {
        trim.screw(top + X * x + Y * 0.006 + Z * 0.001, Z, 0.0031, 0.45);
    }
}

fn conduit(cable: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let line = fair_curve(
        &[
            Vec3::new(0.408, 0.450, 0.192),
            Vec3::new(0.415, 0.435, 0.244),
            Vec3::new(0.419, 0.460, 0.273),
            Vec3::new(0.416, 0.525, 0.276),
            Vec3::new(0.412, 0.591, 0.277),
            Vec3::new(0.412, 0.610, 0.268),
            Vec3::new(0.405, 0.622, 0.237),
            Vec3::new(0.405, 0.622, 0.214),
        ],
        5,
    );
    cable.conduit(&line, 0.0036, 12);
    for i in [14, 20] {
        if let Some(&p) = line.get(i) {
            metal.tube(p - Y * 0.004, p + Y * 0.004, 0.0044, 0.0044, 14);
        }
    }
}

fn rim(dark: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let outline = [
        (0.571, 0.251),
        (0.564, 0.268),
        (0.556, 0.272),
        (0.509, 0.272),
        (0.48, 0.266),
        (0.46, 0.252),
        (0.450, 0.236),
    ];
    let rings = outline.map(|(y, z)| {
        let p = Vec3::new(0.354, y, z);
        let a = p + X * 0.016;
        vec![p, a, a - Z * 0.003, p - Z * 0.003]
    });
    dark.loft(&rings, true, Inside::Axis);
    for (y, z) in [(0.557, 0.272), (0.515, 0.272), (0.47, 0.259)] {
        trim.screw(Vec3::new(0.362, y, z), Z, 0.0023, y * 84.);
    }
}
