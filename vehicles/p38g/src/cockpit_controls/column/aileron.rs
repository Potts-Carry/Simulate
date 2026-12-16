//! The aileron trim scale, T.O. 01-75F-1 fig. 5. The two ear screws,
//! white index and handle triangulate on the pilot-facing end of the
//! cross-arm in both wing photographs. Only the pointer and hand grip
//! turn in the recess. The end stops follow the extent of the painted arc.

use glam::Vec3;

use crate::cockpit_controls::{CADMIUM, GRIP_BLACK, KNOB_IVORY, control, turn};
use crate::mesh::{Inside, MeshBuilder, P38ControlJoint, P38MeshPrim, mat};

const FACE: Vec3 = Vec3::new(0.2414, 0.515, 0.3562);
const RADIUS: f32 = 0.0377;
const LIMIT: f32 = 1.26;

pub(super) fn prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let n = Vec3::new(-0.005, -1., 0.246).normalize();
    let u = Vec3::Z.cross(n).normalize();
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
    for angle in [-0.38, 1.85, -2.38] {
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
    let collar = FACE + radial(-2.33) * 0.058;
    body.tube(collar - n * 0.022, collar - n * 0.004, 0.0073, 0.0073, 28);
    screws.screw(collar - n * 0.004, n, 0.0058, -0.77);
}

fn graduations(
    track: &mut MeshBuilder,
    scale: &mut MeshBuilder,
    n: Vec3,
    radial: impl Fn(f32) -> Vec3,
) {
    let band: Vec<_> = (-36..=36)
        .map(|i| {
            let d = radial(1.35 * i as f32 / 36.);
            let at = |r, z| FACE + d * r + n * z;
            vec![
                at(0.011, 0.),
                at(0.011, 0.00048),
                at(0.0376, 0.00048),
                at(0.0376, 0.),
            ]
        })
        .collect();
    track.loft(&band, true, Inside::Axis);
    for i in -10..=10 {
        let d = radial(LIMIT * i as f32 / 10.);
        let len = if i % 5 == 0 { 0.0024 } else { 0.0013 };
        let width = if i % 5 == 0 { 0.0008 } else { 0.00049 };
        scale.slab(
            FACE + n * 0.00057 + d * (0.037 - len),
            d * len,
            d.cross(n) * width,
            n * 0.0001,
        );
    }
    for side in [-1., 1.] {
        let arc: Vec<_> = (0..=18)
            .map(|i| FACE + n * 0.000695 + radial(side * (0.18 + i as f32 * 0.055)) * 0.031)
            .collect();
        scale.conduit(&arc, 0.000365, 6);
    }
}

fn hand(lever: &mut MeshBuilder, pointer: &mut MeshBuilder, n: Vec3, u: Vec3, v: Vec3) {
    let base = FACE + n * 0.0016;
    pointer.slab(base + v * 0.020, v * 0.012, u * 0.0009, n * 0.00042);
    let arrow = [0.0012, 0.0022].map(|z| {
        let centre = FACE + n * z;
        vec![
            centre + v * 0.029 - u * 0.0045,
            centre + v * 0.029 + u * 0.0045,
            centre + v * 0.037,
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
            [0.0008, 0.0104],
            [0.004, 0.0104],
            [0.006, 0.0089],
            [0.010, 0.0089],
            [0.011, 0.0074],
            [0.011, 0.],
        ],
        40,
    );
    let d = (u - v * 0.81).normalize();
    let w = n.cross(d);
    for side in [-1., 1.] {
        let rings: Vec<_> = [
            (0.004, 0.005, 0.010),
            (0.013, 0.006, 0.0105),
            (0.025, 0.007, 0.0114),
            (0.033, 0.0064, 0.0112),
            (0.035, 0.0058, 0.0108),
            (0.0362, 0.003, 0.0094),
        ]
        .into_iter()
        .map(|(r, b, h)| {
            let at = |x, z| FACE + d * (side * r) + w * x + n * z;
            vec![
                at(-b, 0.003),
                at(b, 0.003),
                at(b, h - 0.002),
                at(b - 0.0014, h),
                at(-b + 0.0014, h),
                at(-b, h - 0.002),
            ]
        })
        .collect();
        lever.loft(&rings, true, Inside::Axis);
    }
    lever.screw(FACE + n * 0.011, n, 0.0034, 1.943);
}
