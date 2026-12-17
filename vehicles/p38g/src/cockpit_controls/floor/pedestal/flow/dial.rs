//! Sperti A-1. The inclined face carries straight chord masks over
//! the tube. Use the split field and side screws of the early unit
//! photographed by Hangar Thirteen. The setting of the rear disc is
//! indeterminate in the reflective wing views.

use super::{
    C, COVER_GLASS, MeshBuilder, N, P38MeshPrim, P38PartRole, Parts, UP, Vec3, X, fixed, mat,
};
use crate::mesh::P38Material;

const MASK_RADIUS: f32 = 0.02438;

fn part(name: &str, material: P38Material, mesh: MeshBuilder) -> P38MeshPrim {
    fixed(
        &format!("/P38g/CockpitInterior/Pedestal/{name}"),
        P38PartRole::CabinInterior,
        material,
        mesh,
    )
}

fn glass(name: &str, mesh: MeshBuilder) -> P38MeshPrim {
    // The tube has two glass walls and sits behind the cover.
    let acrylic = P38Material {
        opacity: 0.051,
        ..COVER_GLASS
    };
    fixed(
        &format!("/P38g/CockpitInterior/Pedestal/{name}"),
        P38PartRole::CabinGlass,
        acrylic,
        mesh,
    )
}

pub(super) fn assembly(p: &mut Parts) -> Vec<P38MeshPrim> {
    let mut window = MeshBuilder::new();
    // Isolate the optical flats from the rolled edge. Interpolating
    // normals across the whole radius would give the pane optical power.
    window.revolve(
        C,
        N,
        &[
            [0.00319, 0.],
            [0.00319, 0.02408],
            [0.00319, 0.02445],
            [0.0041, 0.02445],
            [0.00429, 0.02415],
            [0.00429, 0.02394],
            [0.00429, 0.],
        ],
        72,
    );
    let [tube, lines, cork] = capsule(p);
    housing(p);
    vec![
        glass("FlowGlass", window),
        tube,
        lines,
        cork,
        mask(),
        field(p),
    ]
}

fn mask() -> P38MeshPrim {
    let mut shade = MeshBuilder::new();
    for sign in [-1., 1.] {
        let half_angle = 0.821_f32;
        let arc = |d| {
            (0..=32)
                .map(|i| {
                    let (s, c) = ((i as f32 / 16. - 1.) * half_angle).sin_cos();
                    C + N * d + (X * s + UP * c * sign) * MASK_RADIUS
                })
                .collect::<Vec<_>>()
        };
        let front = arc(0.00314);
        let back = arc(0.00265);
        let centre = C + UP * (sign * 0.020);
        shade.cast_face(&front, centre + N * 0.00314, N);
        shade.cast_face(&back, centre + N * 0.00265, -N);
        let pairs = front.iter().zip(&back);
        for ((&a, &d), (&b, &c)) in pairs.clone().zip(pairs.cycle().skip(1)) {
            shade.polygon(&[a, b, c, d], a.midpoint(b) - centre);
        }
    }
    fixed(
        "/P38g/CockpitInterior/Pedestal/flow_a1/print",
        P38PartRole::DisplaySurface,
        mat([0.009, 0.008, 0.008], 0., 0.53),
        shade,
    )
    .printed(C, X, UP, MASK_RADIUS)
}

fn housing(p: &mut Parts) {
    p.black.revolve(
        C,
        N,
        &[
            [-0.056, 0.],
            [-0.056, 0.0213],
            [-0.054, 0.0243],
            [-0.003, 0.0243],
            [-0.0027, 0.0245],
            [0.002, 0.0245],
            [0.002, 0.0239],
            [-0.0226, 0.0239],
            [-0.0226, 0.],
        ],
        56,
    );
    p.white.revolve(
        C,
        N,
        &[
            [-0.0228, 0.],
            [-0.0228, 0.0241],
            [0.0029, 0.0241],
            [0.0029, 0.0237],
            [0.0025, 0.0235],
            [-0.019, 0.0235],
            [-0.0218, 0.0220],
            [-0.0218, 0.],
        ],
        64,
    );
}

fn field(p: &mut Parts) -> P38MeshPrim {
    let mut foil = MeshBuilder::new();
    let axis = C - N * 0.0215;
    p.black
        .tube(axis - N * 0.0005, axis + N * 0.0005, 0.0164, 0.0164, 48);
    foil.tube(axis + N * 0.00039, axis + N * 0.0009, 0.01574, 0.01574, 52);
    let top = axis + N * 0.0017;
    // The stationary upper field spans the case. Its top corners
    // tuck under the chord mask and leave the white return visible.
    let row = |h: f32| {
        let x = X * (0.02348_f32.powi(2) - h * h).sqrt();
        let r = top + UP * h;
        vec![r - x, r + x, r + x - N * 0.00075, r - x - N * 0.00075]
    };
    let rows: Vec<_> = (0..=16)
        .map(|j| row(0.0008 + 0.001135 * j as f32))
        .collect();
    foil.loft(&rows, true, super::Inside::Axis);
    for side in [-1., 1.] {
        let screw = top + X * side * 0.01845 + UP * 0.004;
        p.metal.screw(screw, N, 0.00264, 1.56);
    }
    let stamp = axis + X * 0.0108 - UP * 0.0034 + N * 0.00096;
    p.black.slab(stamp, X * 0.00031, UP * 0.00229, N * 0.00009);
    for (h, w) in [(0.002, 0.00152), (0., 0.0011)] {
        p.black
            .slab(stamp + UP * h + X * w, X * w, UP * 0.00029, N * 0.00011);
    }
    part("FlowScreen", mat([0.535, 0.402, 0.186], 0.08, 0.64), foil)
}

fn capsule(p: &mut Parts) -> [P38MeshPrim; 3] {
    let centre = C - N * 0.0084;
    let mut clear = MeshBuilder::new();
    clear.revolve(
        centre,
        UP,
        &[
            [-0.0185, 0.0087],
            [-0.0175, 0.00908],
            [-0.0168, 0.00908],
            [0.0168, 0.00908],
            [0.0175, 0.00908],
            [0.0185, 0.0087],
            [0.0185, 0.00722],
            [0.018, 0.00696],
            [0.0172, 0.00696],
            [-0.0172, 0.00696],
            [-0.018, 0.00696],
            [-0.0185, 0.00722],
            [-0.0185, 0.0087],
        ],
        48,
    );
    for side in [-1., 1.] {
        let n = UP * side;
        p.black.revolve(
            centre,
            n,
            &[
                [0.01631, 0.00942],
                [0.0166, 0.0097],
                [0.019, 0.0097],
                [0.019, 0.0067],
                [0.0185, 0.0067],
                [0.0185, 0.00908],
                [0.01631, 0.00908],
                [0.01631, 0.00942],
            ],
            40,
        );
        p.white
            .tube(centre + n * 0.0188, centre + n * 0.0234, 0.0087, 0.0087, 32);
    }
    let mut ball = MeshBuilder::new();
    ball.ellipsoid(centre - UP * 0.00976, Vec3::splat(0.00615), 32, 20);
    let mut bands = MeshBuilder::new();
    for i in 0..5 {
        let at = centre - UP * (0.00682 + i as f32 * 0.00207);
        bands.revolve(
            at,
            UP,
            &[
                [-0.00051, 0.00901],
                [-0.0005, 0.00928],
                [0.00045, 0.00928],
                [0.00051, 0.00901],
                [-0.00051, 0.00901],
            ],
            48,
        );
    }
    [
        glass("FlowTube", clear),
        part("FlowBands", mat([0.184, 0.019, 0.013], 0.17, 0.34), bands),
        part("FlowFloat", mat([0.093, 0.025, 0.014], 0., 0.47), ball),
    ]
}
