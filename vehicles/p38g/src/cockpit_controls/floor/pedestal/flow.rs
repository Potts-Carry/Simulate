//! Fig. 27 of T.O. 01-75F-1 places the flow indicator above the warning
//! lamp. The two wing views constrain the panel rake and hole pattern.
//! The tube and float follow the A-1 in the Hangar Thirteen oxygen panel.
//! Neither the float nor the unlit jewel is driven by a system signal.

mod dial;

use super::{CADMIUM, Inside, MeshBuilder, P38MeshPrim, P38PartRole, Parts, Vec3, X, Y, Z, fixed};
use crate::cockpit_controls::OXYGEN_STUD as PITCH;
use crate::instrument_panel::COVER_GLASS;
use crate::mesh::mat;
use crate::mesh::plate::punched_plate;
use glam::Quat;

const C: Vec3 = Vec3::new(-0.0587, 0.59455, -0.06185);
const UP: Vec3 = Vec3::new(0., 0.463296, 0.886204);
const N: Vec3 = Vec3::new(0., -0.886204, 0.463296);
const LIGHT: Vec3 = Vec3::new(-0.0469, 0.5725, -0.10405);

pub(super) fn build(p: &mut Parts) -> Vec<P38MeshPrim> {
    panel(p);
    bezel(p);
    lamp(p);
    let rake = Quat::from_rotation_x(-UP.y.asin());
    let mut parts = dial::assembly(p);
    parts.extend(mount(rake));
    parts
}

fn mount(rake: Quat) -> [P38MeshPrim; 2] {
    let outline = [
        [-0.029, 0.045],
        [0.029, 0.045],
        [0.033, 0.041],
        [0.033, -0.045],
        [0.022, -0.081],
        [-0.007, -0.081],
        [-0.033, -0.045],
        [-0.033, 0.041],
    ];
    let mut bezel = Vec::new();
    for (x, z, phase) in [(1., 1., 0.), (1., -1., 1.), (-1., -1., 2.), (-1., 1., 3.)] {
        for k in 0..=5 {
            let a = (phase + k as f32 / 5.) * std::f32::consts::FRAC_PI_2;
            bezel.push([
                0.0240 * x + 0.00595 * a.sin(),
                0.0240 * z + 0.00595 * a.cos(),
            ]);
        }
    }
    let mut bore = vec![([0., 0.], 0.02455)];
    for i in [-1., 1.] {
        for j in [-1., 1.] {
            bore.push(([i * PITCH, j * PITCH], 0.00216));
        }
    }
    let mut holes = bore.clone();
    holes.push(([0.0118, -0.04765], 0.010));
    holes.push(([0.0139, 0.0354], 0.0017));
    holes.push(([0.00475, -0.0702], 0.0017));
    [
        fixed(
            "/P38g/CockpitInterior/Pedestal/FlowMount",
            P38PartRole::CabinInterior,
            CADMIUM,
            punched_plate(&outline, 0.001, &holes).placed(C - N * 0.001, rake),
        ),
        fixed(
            "/P38g/CockpitInterior/Pedestal/FlowBezel",
            P38PartRole::CabinInterior,
            mat([0.042, 0.041, 0.039], 0.28, 0.49),
            punched_plate(&bezel, 0.00095, &bore).placed(C + N * 0.00095, rake),
        ),
    ]
}

fn panel(p: &mut Parts) {
    let frame = [
        (-0.081, -0.007, 0.022),
        (-0.045, -0.033, 0.033),
        (0.041, -0.033, 0.033),
        (0.045, -0.029, 0.029),
    ];
    let edge = C + UP * 0.045;
    let top = Vec3::new(C.x, 0.680, edge.z);
    p.case.casting(
        edge.midpoint(top) - Z * 0.002,
        X * 0.031,
        Y * ((top.y - edge.y) * 0.5),
        Z * 0.002,
        0.002,
    );
    for side in [-1., 1.] {
        let cheek = frame.map(|(dz, left, right)| {
            let a = C + UP * dz + X * if side > 0. { right } else { left };
            let b = Vec3::new(a.x, 0.682, a.z);
            vec![a, b, b - X * side * 0.002, a - X * side * 0.002]
        });
        p.case.loft(&cheek, true, Inside::Axis);
        for t in [0.015, 0.052] {
            p.metal
                .screw(edge + Y * t + X * side * 0.023, Z, 0.0026, t * 47. + side);
        }
    }
    p.black.screw(C + X * 0.0139 + UP * 0.0354, N, 0.0026, 0.7);
    p.black
        .screw(C + X * 0.00475 - UP * 0.0702, N, 0.0026, -0.9);
}

fn bezel(p: &mut Parts) {
    p.black.revolve(
        C,
        N,
        &[
            [0.00176, 0.02862],
            [0.00235, 0.02872],
            [0.00346, 0.02828],
            [0.00443, 0.02776],
            [0.00506, 0.02685],
            [0.00525, 0.02595],
            [0.00525, 0.02556],
            [0.005, 0.02435],
            [0.00477, 0.02407],
            [0.00426, 0.02407],
            [0.00426, 0.02464],
            [0.00176, 0.02464],
            [0.00176, 0.02862],
        ],
        72,
    );
    for i in [-1., 1.] {
        for j in [-1., 1.] {
            let stud = C + X * i * PITCH + UP * j * PITCH;
            p.black
                .tube(stud - N * 0.004, stud + N * 0.0024, 0.00196, 0.00196, 20);
            p.black
                .tube(stud + N * 0.00186, stud + N * 0.00244, 0.00358, 0.00349, 20);
            p.metal
                .screw(stud + N * 0.00243, N, 0.00291, i * 1.38 - j * 0.81);
        }
    }
}

fn lamp(p: &mut Parts) {
    let run = (X * 0.016 + UP * 0.010).normalize();
    let across = N.cross(run);
    p.metal.casting(
        LIGHT + N * 0.0028,
        run * 0.02215,
        across * 0.0067,
        N * 0.0029,
        0.0047,
    );
    p.metal
        .tube(LIGHT - N * 0.006, LIGHT + N * 0.004, 0.0096, 0.0096, 24);
    p.metal.tube(LIGHT, LIGHT + N * 0.0058, 0.0135, 0.0135, 6);
    p.black
        .tube(LIGHT + N * 0.0056, LIGHT + N * 0.0095, 0.0115, 0.011, 28);
    p.metal.fluted(LIGHT + N * 0.009, N, 0.0107, 0.009, 42);
    p.metal.revolve(
        LIGHT,
        N,
        &[
            [0.0178, 0.0096],
            [0.0189, 0.0098],
            [0.0196, 0.009],
            [0.020, 0.0077],
            [0.019, 0.00655],
            [0.0178, 0.00655],
            [0.0178, 0.0096],
        ],
        36,
    );
    p.jewel.revolve(
        LIGHT,
        N,
        &[
            [0.0179, 0.],
            [0.0179, 0.0066],
            [0.019, 0.0066],
            [0.0207, 0.0057],
            [0.0219, 0.0031],
            [0.0222, 0.],
        ],
        36,
    );
    for s in [-1., 1.] {
        let base = LIGHT + run * (0.01884 * s) + N * 0.0057;
        p.metal.screw(base, N, 0.003, 1.04 * s);
    }
}
