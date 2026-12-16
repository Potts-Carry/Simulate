//! The aileron trim scale, T.O. 01-75F-1 fig. 5. The two ear screws,
//! white index and handle triangulate on the pilot-facing end of the
//! cross-arm in both wing photographs. Only the pointer and hand grip
//! turn in the recess. The end stops follow the extent of the painted arc.

use glam::Vec3;

use crate::cockpit_controls::{CADMIUM, GRIP_BLACK, KNOB_IVORY, control, turn};
use crate::mesh::{Inside, MeshBuilder, P38ControlJoint, P38MeshPrim, mat};

const FACE: Vec3 = Vec3::new(0.24164, 0.51551, 0.35636);
const RADIUS: f32 = 0.03763;
const LIMIT: f32 = 1.26;

pub(super) fn prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let n = Vec3::new(0.012, -1., 0.2465).normalize();
    let u = glam::Quat::from_axis_angle(n, 0.0269) * Vec3::Z.cross(n).normalize();
    let v = n.cross(u);
    let radial = |a: f32| v * a.cos() + u * a.sin();
    let mut case = MeshBuilder::new();
    let mut studs = MeshBuilder::new();
    let mut track = MeshBuilder::new();
    let mut scale = MeshBuilder::new();
    let mut grip = MeshBuilder::new();
    let mut pointer = MeshBuilder::new();
    surround(&mut case, &mut studs, n, radial);
    graduations(&mut track, &mut scale, n, radial);
    hand(&mut grip, &mut pointer, n, u, v);
    let joints = [pitch, turn("trim_aileron", FACE, -n, LIMIT, 0.)];
    let path = "/P38g/CockpitInterior/AileronTab";
    let plate = mat([0.156, 0.15, 0.134], 0.58, 0.37);
    vec![
        control(path, GRIP_BLACK, grip, &joints),
        control(&format!("{path}/Pointer"), KNOB_IVORY, pointer, &joints),
        control(&format!("{path}/Bezel"), plate, case, &[pitch]),
        control(&format!("{path}/Studs"), CADMIUM, studs, &[pitch]),
        control(
            &format!("{path}/Track"),
            mat([0.013, 0.012, 0.01], 0.17, 0.44),
            track,
            &[pitch],
        ),
        control(&format!("{path}/Scale"), KNOB_IVORY, scale, &[pitch]),
    ]
}

fn surround(
    body: &mut MeshBuilder,
    screws: &mut MeshBuilder,
    n: Vec3,
    radial: impl Fn(f32) -> Vec3,
) {
    body.revolve(
        FACE,
        n,
        &[
            [-0.024, 0.006],
            [-0.024, 0.044],
            [-0.020, 0.047],
            [-0.003, 0.047],
            [0.001, 0.0467],
            [0.0023, 0.045],
            [0.0025, 0.039],
            [0.0018, RADIUS],
            [0., RADIUS],
            [0., 0.006],
            [-0.024, 0.006],
        ],
        84,
    );
    for angle in [-0.352, 1.8875] {
        let at = FACE + radial(angle) * 0.0442;
        body.revolve(
            at,
            n,
            &[
                [-0.012, 0.],
                [-0.012, 0.006],
                [-0.001, 0.006],
                [0.0026, 0.0054],
                [0.0026, 0.],
            ],
            26,
        );
        screws.screw(at + n * 0.0026, n, 0.00345, angle * 2.4);
    }
    let collar = FACE + radial(-2.418) * 0.053;
    body.tube(collar - n * 0.022, collar - n * 0.004, 0.0054, 0.0051, 28);
    screws.screw(collar - n * 0.004, n, 0.0031, -0.77);
}

// The two wing photographs resolve four roughly 18 degree intervals
// to either side of the inward-pointing triangle. Only the outer arcs
// and index strokes are clear enough to reproduce.
fn graduations(
    track: &mut MeshBuilder,
    scale: &mut MeshBuilder,
    n: Vec3,
    radial: impl Fn(f32) -> Vec3,
) {
    let band: Vec<_> = (-44..=44)
        .map(|i| {
            let d = radial(1.61 * i as f32 / 44.);
            let at = |r, z| FACE + d * r + n * z;
            vec![
                at(0.01065, -0.0001),
                at(0.01065, 0.00048),
                at(0.03747, 0.00048),
                at(0.03747, -0.0001),
            ]
        })
        .collect();
    track.folded_channel(&band);
    for i in -4_i32..=4 {
        let d = radial(std::f32::consts::PI * i as f32 / 10.);
        let len = if i.abs() == 4 || i == 0 {
            0.00235
        } else {
            0.00155
        };
        scale.slab(
            FACE + n * 0.00057 + d * 0.03242,
            d * len,
            d.cross(n) * 0.00073,
            n * 0.000135,
        );
    }
    for side in [-1., 1.] {
        let arc: Vec<_> = (0..=19)
            .map(|i| FACE + n * 0.00064 + radial(side * (0.70 + i as f32 * 0.043)) * 0.03572)
            .collect();
        scale.conduit(&arc, 0.000365, 6);
        for a in [0.489, 0.615, 0.738] {
            let d = radial(side * a);
            scale.slab(
                FACE + n * 0.00059 + d * 0.03533,
                d * 0.00131,
                d.cross(n) * 0.00124,
                n * 0.000145,
            );
        }
    }
}

fn hand(lever: &mut MeshBuilder, pointer: &mut MeshBuilder, n: Vec3, u: Vec3, v: Vec3) {
    let base = FACE + n * 0.00166;
    pointer.slab(base + v * 0.0226, v * 0.0145, u * 0.00096, n * 0.00041);
    let arrow = [0.00123, 0.00226].map(|z| {
        let centre = FACE + n * z;
        vec![
            centre + v * 0.0354 - u * 0.00408,
            centre + v * 0.0354 + u * 0.00408,
            centre + v * 0.0282,
        ]
    });
    pointer.loft(&arrow, true, Inside::Axis);
    lever.revolve(
        FACE,
        n,
        &[
            [-0.002, 0.],
            [-0.002, 0.0052],
            [0.0008, 0.0052],
            [0.0008, 0.0097],
            [0.002, 0.0104],
            [0.004, 0.0104],
            [0.0074, 0.0098],
            [0.0086, 0.0089],
            [0.0096, 0.0076],
            [0.0101, 0.0061],
            [0.0101, 0.00425],
            [0.0095, 0.00387],
            [0.0095, 0.],
        ],
        40,
    );
    let d = (u - v * 0.93).normalize();
    for side in [-1., 1.] {
        lobe(lever, n, d * side);
    }
    lever.screw(FACE + n * 0.0095, n, 0.0034, 1.943);
}

// The highlights on the two lobes bend around both ends of the grip.
// Use the same rounded asymmetric section on each side of the spindle.
fn lobe(lever: &mut MeshBuilder, n: Vec3, d: Vec3) {
    let w = n.cross(d);
    let mut rings = Vec::new();
    for (r, b, h) in [
        (4., 4.48, 8.9),
        (7., 4.8, 9.),
        (11., 5.25, 9.14),
        (19., 5.92, 9.56),
        (26., 6.04, 9.72),
        (30., 5.8, 9.57),
        (32.3, 5.42, 9.18),
        (34., 4.63, 8.54),
        (35.2, 3.45, 7.81),
        (35.87, 2.23, 6.98),
        (36.33, 1.36, 6.02),
    ] {
        let half_z = (h - 2.66) * 0.5;
        let row = (0..24)
            .map(|k| {
                let (s, c) = (k as f32 * std::f32::consts::TAU / 24.).sin_cos();
                let x = c.signum() * c.abs().powf(0.67) * b;
                let z = 2.66 + half_z * (1. + s.signum() * s.abs().powf(0.72));
                FACE + (d * r + w * x + n * z) * 0.001
            })
            .collect();
        rings.push(row);
    }
    lever.loft(&rings, false, Inside::Winding);
    if let [first, .., last] = rings.as_slice() {
        for (row, axis) in [(first, -d), (last, d)] {
            let mid = row.iter().copied().sum::<Vec3>() / row.len() as f32;
            lever.cast_face(row, mid, axis);
        }
    }
}
