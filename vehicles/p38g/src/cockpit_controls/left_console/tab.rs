//! The inboard rim and crank are constrained by the right wing photograph.
//! The serrated edge is nearly end-on in Z-4986, which establishes the
//! offset from the console independently of the width of the hub.

use std::f32::consts::TAU;

use super::{
    CADMIUM, GRIP_BLACK, MeshBuilder, P38MeshPrim, TRIM, Vec3, WORN_STEEL, X, Y, Z, control, turn,
};
use crate::mesh::Inside;

const CRANK: f32 = 2.63;

fn radial(a: f32) -> Vec3 {
    Y * a.sin() + Z * a.cos()
}

pub(super) fn wheel() -> Vec<P38MeshPrim> {
    let joint = [turn("trim_elevator", TRIM, X, -1.5 * TAU, 0.)];
    let mut rim = MeshBuilder::new();
    let mut hub = MeshBuilder::new();
    let mut spokes = MeshBuilder::new();
    let mut handle = MeshBuilder::new();
    tread(&mut rim);
    for i in 0..3 {
        web(&mut rim, &mut spokes, radial(CRANK + TAU * i as f32 / 3.));
    }
    hub.revolve(
        TRIM,
        X,
        &[
            [-0.00845, 0.],
            [-0.00845, 0.008],
            [-0.005, 0.011],
            [0.004, 0.011],
            [0.006, 0.009],
            [0.006, 0.007],
            [0.008, 0.006],
            [0.008, 0.],
        ],
        36,
    );
    rim.screw(TRIM + X * 0.008, X, 0.0046, 0.41);
    rim.revolve(
        TRIM,
        X,
        &[
            [0.004, 0.0085],
            [0.004, 0.010],
            [0.005, 0.0105],
            [0.006, 0.0095],
            [0.006, 0.0085],
            [0.004, 0.0085],
        ],
        48,
    );
    crank(&mut rim, &mut handle);
    let path = "/P38g/CockpitInterior/ElevatorTabWheel";
    vec![
        control(path, WORN_STEEL, rim, &joint),
        control(&format!("{path}/Hub"), CADMIUM, hub, &joint),
        control(&format!("{path}/Spokes"), CADMIUM, spokes, &joint),
        control(&format!("{path}/Handle"), GRIP_BLACK, handle, &joint),
    ]
}

fn tread(rim: &mut MeshBuilder) {
    // The fluting fades out into a continuous bright bead on each side.
    // The apparent spacing is just over two pixels on the near edge.
    const TEETH: u32 = 104;
    let rings = (0..=4 * TEETH)
        .map(|i| {
            let n = radial(TAU * (i % (4 * TEETH)) as f32 / (4 * TEETH) as f32);
            let crown = if i % 4 == 0 { 0.05645 } else { 0.05755 };
            let p = |x: f32, r: f32| TRIM + X * x + n * r;
            vec![
                p(-0.0057, 0.051),
                p(-0.0057, 0.0545),
                p(-0.0049, 0.0561),
                p(-0.0036, crown),
                p(0.0036, crown),
                p(0.0049, 0.0561),
                p(0.0058, 0.0545),
                p(0.0058, 0.051),
                p(0.0043, 0.0486),
                p(0.002, 0.0478),
                p(-0.002, 0.0478),
                p(-0.0043, 0.0486),
            ]
        })
        .collect::<Vec<_>>();
    rim.loft(&rings, false, Inside::Axis);
}

fn web(rim: &mut MeshBuilder, spokes: &mut MeshBuilder, radial: Vec3) {
    let side = radial.cross(X);
    let rings = [
        (0.006, 0.0078),
        (0.016, 0.0055),
        (0.041, 0.0043),
        (0.049, 0.0063),
    ]
    .map(|(r, w)| {
        let p = TRIM + radial * r;
        let edge = |x: f32, s: f32| p + side * (s * w) + X * x;
        vec![
            edge(-0.004, -0.65),
            edge(-0.0025, -1.),
            edge(0.0025, -1.),
            edge(0.004, -0.65),
            edge(0.004, 0.65),
            edge(0.0025, 1.),
            edge(-0.0025, 1.),
            edge(-0.004, 0.65),
        ]
    });
    spokes.loft(&rings, true, Inside::Axis);
    for s in [-1., 1.] {
        let mid = TRIM + X * 0.00394 + side * (s * 0.00265);
        rim.tube(
            mid + radial * 0.010,
            mid + radial * 0.048,
            0.0008,
            0.0008,
            8,
        );
    }
}

fn crank(rim: &mut MeshBuilder, handle: &mut MeshBuilder) {
    let pin = TRIM + radial(CRANK) * 0.051;
    rim.revolve(
        pin,
        X,
        &[
            [-0.002, 0.],
            [-0.002, 0.006],
            [0.005, 0.0073],
            [0.008, 0.0066],
            [0.009, 0.0042],
            [0.014, 0.0033],
            [0.017, 0.004],
            [0.027, 0.0035],
            [0.0345, 0.0033],
            [0.0345, 0.],
        ],
        32,
    );
    handle.revolve(
        pin,
        X,
        &[
            [0.013, 0.00345],
            [0.014, 0.0058],
            [0.017, 0.0064],
            [0.023, 0.0054],
            [0.028, 0.0062],
            [0.032, 0.0072],
            [0.035, 0.0063],
            [0.036, 0.0042],
            [0.036, 0.00345],
            [0.013, 0.00345],
        ],
        32,
    );
    rim.revolve(
        pin,
        X,
        &[
            [0.034, 0.],
            [0.034, 0.0058],
            [0.036, 0.005],
            [0.037, 0.004],
            [0.037, 0.],
        ],
        28,
    );
    rim.screw(pin + X * 0.037, X, 0.0031, 0.9);
}
