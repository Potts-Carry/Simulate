//! Fig. 27 of T.O. 01-75F-1 places the flow indicator above the warning
//! lamp. The two wing views constrain the panel rake and hole pattern.
//! The tube and float follow the A-1 in the Hangar Thirteen oxygen panel.
//! Neither the float nor the unlit jewel is driven by a system signal.

use super::{CADMIUM, Inside, MeshBuilder, P38MeshPrim, P38PartRole, Parts, Vec3, X, Y, Z, fixed};
use crate::cockpit_placards::P38Placard;
use crate::instrument_panel::COVER_GLASS;
use crate::mesh::mat;
use crate::mesh::plate::punched_plate;
use glam::Quat;

const C: Vec3 = Vec3::new(-0.0603, 0.5961, -0.0638);
const UP: Vec3 = Vec3::new(0., 0.40319, 0.915116);
const N: Vec3 = Vec3::new(0., -0.915116, 0.40319);
const PITCH: f32 = 0.02381;
const LIGHT: Vec3 = Vec3::new(-0.04705, 0.57715, -0.10681);

pub(super) fn build(p: &mut Parts) -> Vec<P38MeshPrim> {
    panel(p);
    indicator(p);
    lamp(p);
    let mut clear = MeshBuilder::new();
    let mut red = MeshBuilder::new();
    capsule(p, &mut clear, &mut red);
    let mut pane = MeshBuilder::new();
    pane.disc_xz(0.024, 64);
    let rake = Quat::from_rotation_x(-UP.y.asin());
    let mut tube = fixed(
        "/P38g/CockpitInterior/Pedestal/FlowTube",
        P38PartRole::CabinGlass,
        COVER_GLASS,
        clear,
    );
    tube.double_sided = true;
    let mut glazing = fixed(
        "/P38g/CockpitInterior/Pedestal/FlowGlass",
        P38PartRole::CabinGlass,
        COVER_GLASS,
        pane.placed(C + N * 0.0096, rake),
    );
    glazing.double_sided = true;
    let [panel, bezel] = mount(rake);
    vec![
        glazing,
        tube,
        panel,
        bezel,
        fixed(
            "/P38g/CockpitInterior/Pedestal/FlowFloat",
            P38PartRole::CabinInterior,
            mat([0.30, 0.034, 0.027], 0.14, 0.35),
            red,
        ),
    ]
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
            bezel.push([0.0245 * x + 0.0045 * a.sin(), 0.0245 * z + 0.0045 * a.cos()]);
        }
    }
    let bore = [([0., 0.], 0.024)];
    [
        fixed(
            "/P38g/CockpitInterior/Pedestal/FlowMount",
            P38PartRole::CabinInterior,
            CADMIUM,
            punched_plate(&outline, 0.001, &bore).placed(C - N * 0.001, rake),
        ),
        fixed(
            "/P38g/CockpitInterior/Pedestal/FlowBezel",
            P38PartRole::CabinInterior,
            mat([0.19, 0.182, 0.162], 0.41, 0.38),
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
    p.black.screw(C + X * 0.014 + UP * 0.038, N, 0.0026, 0.7);
    p.black.screw(C + X * 0.005 - UP * 0.069, N, 0.0026, -0.9);
}

fn indicator(p: &mut Parts) {
    p.white.revolve(
        C,
        N,
        &[
            [-0.012, 0.026],
            [-0.002, 0.026],
            [-0.002, 0.0239],
            [0.0094, 0.0239],
            [0.0094, 0.0238],
            [-0.0095, 0.0238],
            [-0.0095, 0.],
        ],
        56,
    );
    p.metal.revolve(
        C,
        N,
        &[
            [0.0018, 0.0282],
            [0.0031, 0.0282],
            [0.0037, 0.0279],
            [0.0042, 0.026],
            [0.0046, 0.025],
            [0.0025, 0.0245],
        ],
        56,
    );
    p.black.revolve(
        C,
        N,
        &[
            [0.0036, 0.0268],
            [0.0069, 0.0269],
            [0.0097, 0.0263],
            [0.0105, 0.0252],
            [0.0105, 0.0243],
            [0.0095, 0.024],
            [0.0034, 0.024],
            [0.0024, 0.0246],
        ],
        64,
    );

    for i in [-1., 1.] {
        for j in [-1., 1.] {
            let stud = C + X * i * PITCH + UP * j * PITCH + N * 0.00191;
            p.black.tube(stud, stud + N * 0.00045, 0.0036, 0.0035, 20);
            p.metal
                .screw(stud + N * 0.00045, N, 0.00255, i * 1.38 - j * 0.81);
        }
        p.black.screw(
            C + X * i * 0.019 + UP * 0.002 - N * 0.00945,
            N,
            0.00155,
            i * 0.58,
        );
        let arc = (0..=24)
            .map(|k| {
                let (s, c) = (k as f32 * std::f32::consts::PI / 24.).sin_cos();
                let x = X * c * 0.0238;
                vec![
                    C + x + UP * s * i * 0.0238 + N * 0.0085,
                    C + x + UP * s * i * 0.0145 + N * 0.0085,
                ]
            })
            .collect::<Vec<_>>();
        p.black.loft_open(&arc, Inside::Point(C));
    }
}

fn capsule(p: &mut Parts, glass: &mut MeshBuilder, red: &mut MeshBuilder) {
    let centre = C;
    glass.revolve(
        centre,
        UP,
        &[
            [-0.017, 0.007],
            [-0.016, 0.008],
            [0.017, 0.008],
            [0.018, 0.007],
            [0.018, 0.0067],
            [-0.017, 0.0067],
            [-0.017, 0.007],
        ],
        40,
    );
    p.metal.revolve(
        centre,
        UP,
        &[
            [-0.016, 0.0082],
            [-0.014, 0.0082],
            [-0.0135, 0.0077],
            [-0.0135, 0.0061],
        ],
        32,
    );
    p.black
        .ellipsoid(centre - UP * 0.0084, Vec3::splat(0.00555), 24, 16);
    for i in 0..4 {
        let y = centre - UP * (0.009 + i as f32 * 0.0014);
        red.revolve(
            y,
            UP,
            &[
                [-0.00038, 0.008],
                [-0.00029, 0.00825],
                [0.00031, 0.00825],
                [0.00038, 0.008],
            ],
            36,
        );
    }
}

fn lamp(p: &mut Parts) {
    p.metal.tube(LIGHT, LIGHT + N * 0.004, 0.0135, 0.0135, 6);
    p.black
        .tube(LIGHT + N * 0.004, LIGHT + N * 0.0105, 0.0115, 0.011, 24);
    p.metal.fluted(LIGHT + N * 0.010, N, 0.0107, 0.009, 42);
    p.metal.revolve(
        LIGHT + N * 0.0025,
        N,
        &[
            [0.016, 0.0096],
            [0.018, 0.0098],
            [0.0195, 0.009],
            [0.020, 0.0077],
            [0.019, 0.0068],
            [0.017, 0.0068],
        ],
        36,
    );
    p.jewel.revolve(
        LIGHT + N * 0.0025,
        N,
        &[
            [0.016, 0.0066],
            [0.019, 0.0066],
            [0.0207, 0.0057],
            [0.0219, 0.0031],
            [0.0222, 0.],
        ],
        36,
    );
    for s in [-1., 1.] {
        p.metal
            .screw(LIGHT + (X * 0.013 + UP * 0.012) * s, N, 0.003, 1.04 * s);
    }
}

pub(super) fn legends(plates: &mut Vec<P38Placard>) {
    for (name, text, y, w, h) in [
        ("FlowType", "A-1", 0.021, 0.005, 0.0022),
        ("FlowLower", "OXYGEN FLOW", -0.017, 0.0138, 0.00235),
        ("FlowLowerLine", "INDICATOR", -0.021, 0.0093, 0.00186),
    ] {
        plates.push(P38Placard {
            name,
            text,
            centre_m: (C + N * 0.00873 + UP * y).to_array(),
            right_m: (X * w).to_array(),
            up_m: (UP * h).to_array(),
        });
    }
}
