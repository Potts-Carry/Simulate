//! Inner windscreen retaining channel. The seven holes are visible in
//! Z-4986. The wing views show the return and opening on each cheek.
//! The edges that vanish behind the padded upper rail are extrapolated.

use glam::{Quat, Vec3};

use crate::canopy::inner_pane;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat, plate::punched_plate};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const BASE: Vec3 = Vec3::new(-0.002, 0.467, 0.644);
const W: f32 = 0.157;
const DEPTH: f32 = 0.063;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut rim = MeshBuilder::new();
    let mut alloy = MeshBuilder::new();
    let mut lining = MeshBuilder::new();
    let [left, right, top_right, top_left] = inner_pane();
    let bright = mat([0.39, 0.397, 0.35], 0.73, 0.31);
    let metal = mat([0.173, 0.178, 0.147], 0.55, 0.43);
    let role = P38PartRole::CabinInterior;
    let piece = |suffix: &str, m, body| {
        fixed(
            &format!("/P38g/Canopy/ArmorGlassFrame{suffix}"),
            role,
            m,
            body,
        )
    };
    let mut prims = vec![piece("/Shelf", metal, shelf())];
    for (side, a, b, name) in [
        (-1., left, top_left, "/Left"),
        (1., right, top_right, "/Right"),
    ] {
        let plate = cheek(side);
        prims.push(piece(name, metal, plate));
        channel(&mut rim, &mut alloy, &mut lining, a, b, side);
    }
    for (offset, r) in [(0., 0.0025), (DEPTH, 0.0035)] {
        let at = BASE + Y * offset;
        alloy.tube(at - X * W, at + X * W, r, r, 20);
        let stop = at + Z * 0.005;
        rim.casting(stop, X * W, Y * 0.0017, Z * 0.005, 0.0012);
        lining.tube(
            stop - X * W + Z * 0.005,
            stop + X * W + Z * 0.005,
            0.0015,
            0.0015,
            12,
        );
    }
    let top = top_left.lerp(top_right, 0.5);
    rim.casting(top, X * 0.125, Y * 0.012, Z * 0.005, 0.004);
    for i in -3..=3 {
        let at = BASE + Y * (DEPTH - 0.002) + Z * 0.005 + X * (i as f32 * 0.045);
        alloy.screw(at, -Y, 0.003, i as f32 * 2.14);
    }
    prims.extend([
        piece("", metal, rim),
        piece("/Edges", bright, alloy),
        piece("/Bedding", mat([0.021, 0.024, 0.02], 0., 0.63), lining),
    ]);
    prims
}

fn shelf() -> MeshBuilder {
    let outline = [[-W, 0.], [-W, DEPTH], [W, DEPTH], [W, 0.]];
    let holes = [-3_i32, -2, -1, 0, 1, 2, 3].map(|i| {
        (
            [0.040 * i as f32, 0.031],
            if i % 3 == 0 { 0.017 } else { 0.0145 },
        )
    });
    punched_plate(&outline, 0.0016, &holes)
        .placed(BASE, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
}

fn cheek(side: f32) -> MeshBuilder {
    let outline = [
        [0., 0.],
        [-0.036, 0.055],
        [-0.041, 0.081],
        [-0.035, 0.092],
        [-0.020, 0.094],
        [0.058, 0.066],
        [DEPTH, 0.059],
        [DEPTH, 0.004],
        [0.060, 0.],
    ];
    punched_plate(&outline, 0.0016, &[([0.031, 0.037], 0.014)]).placed(
        BASE + X * W * side,
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    )
}

fn channel(
    rim: &mut MeshBuilder,
    alloy: &mut MeshBuilder,
    lining: &mut MeshBuilder,
    a: Vec3,
    b: Vec3,
    side: f32,
) {
    let up = (b - a).normalize();
    let width = up.cross(X).normalize();
    let across = width.cross(up) * side;
    let run = (b - a) * 0.5;
    let seat = a + run + across * 0.002;
    let depth = 0.040;
    rim.casting(
        seat + width * (depth * 0.5),
        run,
        width * (depth * 0.5),
        across * 0.0028,
        0.002,
    );
    lining.casting(
        seat - across * 0.004 + width * 0.005,
        run,
        across * 0.0025,
        width * 0.008,
        0.0015,
    );
    for d in [0., depth] {
        let edge = seat + width * d;
        rim.casting(edge, run, across * 0.006, width * 0.0016, 0.0016);
        alloy.tube(edge - run, edge + run, 0.0022, 0.0022, 14);
    }
    for k in 1..7 {
        let p = a.lerp(b, k as f32 / 7.) + width * 0.020;
        alloy.screw(p + across * 0.0047, across, 0.0033, k as f32 * 1.31);
    }
    let lug = b + width * 0.021;
    alloy.tube(lug - across * 0.016, lug + across * 0.008, 0.009, 0.009, 24);
    alloy.screw(lug + across * 0.008, across, 0.006, side * 0.3);
}
