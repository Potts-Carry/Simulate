//! Inner windscreen retaining channel. The seven holes are visible in
//! Z-4986. The wing views show the return and opening on each cheek.
//! The edges that vanish behind the padded upper rail are extrapolated.

use glam::{Quat, Vec3};

use crate::canopy::inner_pane;
use crate::mesh::{
    Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat, plate::punched_plate,
};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const BASE: Vec3 = Vec3::new(-0.002, 0.467, 0.656);
const W: f32 = 0.157;
const DEPTH: f32 = 0.063;
const PORT: [f32; 2] = [0.0345, 0.0335];
const PORT_R: f32 = 0.01315;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut rim = MeshBuilder::new();
    let mut alloy = MeshBuilder::new();
    let mut lining = MeshBuilder::new();
    let [left, right, top_right, top_left] = inner_pane();
    let bright = mat([0.39, 0.397, 0.35], 0.73, 0.31);
    let metal = mat([0.25, 0.243, 0.215], 0.55, 0.43);
    let role = P38PartRole::CabinInterior;
    let piece = |suffix: &str, m, body| {
        fixed(
            &format!("/P38g/Canopy/ArmorGlassFrame{suffix}"),
            role,
            m,
            body,
        )
    };
    let mut prims = vec![piece("/Shelf", bright, shelf())];
    for (side, a, b, name) in [
        (-1., left, top_left, "/Left"),
        (1., right, top_right, "/Right"),
    ] {
        cheek_lip(&mut alloy, &mut rim, side);
        let plate = cheek(side);
        prims.push(piece(name, metal, plate));
        channel(&mut rim, &mut alloy, &mut lining, a, b, side);
    }
    for (offset, r) in [(0., 0.00175), (DEPTH, 0.00235)] {
        let at = BASE + Y * offset;
        alloy.tube(at - X * W, at + X * W, r, r, 20);
        let stop = at + Z * 0.0024;
        rim.casting(stop, X * W, Y * 0.0013, Z * 0.0024, 0.0012);
        lining.tube(
            stop - X * W + Z * 0.0024,
            stop + X * W + Z * 0.0024,
            0.0015,
            0.0015,
            12,
        );
    }

    sill(&mut rim, &mut alloy);
    for i in -3..=3 {
        let at = BASE + Y * (DEPTH - 0.002) + Z * 0.006 + X * (i as f32 * 0.045);
        alloy.screw(at, -Y, 0.003, i as f32 * 2.14);
    }
    prims.extend([
        piece("", metal, rim),
        piece("/Edges", bright, alloy),
        piece("/Bedding", mat([0.021, 0.024, 0.02], 0., 0.63), lining),
    ]);
    prims
}

// Three bores share the larger diameter. Their centres are about 5 mm
// ahead of the other four, visible in the row of ellipses in Z-4986.
fn apertures() -> [([f32; 2], f32); 7] {
    [-3_i32, -2, -1, 0, 1, 2, 3].map(|i| {
        let (depth, radius) = if i % 3 == 0 {
            (0.02743, 0.0179)
        } else {
            (0.02234, 0.01495)
        };
        ([0.04085 * i as f32, depth], radius)
    })
}

fn shelf() -> MeshBuilder {
    let outline = [[-W, 0.], [-W, DEPTH], [W, DEPTH], [W, 0.]];
    punched_plate(&outline, 0.0016, &apertures())
        .placed(BASE, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
}

fn sill(rim: &mut MeshBuilder, alloy: &mut MeshBuilder) {
    for ([x, y], r) in apertures() {
        let a = BASE + X * x + Y * y;
        alloy.revolve(
            a,
            Z,
            &[
                [0.00158, r + 0.00084],
                [0.00198, r + 0.00041],
                [0.00188, r + 0.00017],
                [0.00142, r - 0.0001],
                [0., r - 0.0001],
            ],
            48,
        );
    }
    let inner = BASE + Y * (DEPTH - 0.00032);
    rim.casting(inner + Z * 0.0059, X * W, Y * 0.00163, Z * 0.0043, 0.00079);
    let edge = inner + Z * 0.01025;
    alloy.tube(edge - X * W, edge + X * W, 0.0008, 0.0008, 12);
    // A round bend turns each end of the return up into the upright.
    for s in [-1., 1.] {
        let a = BASE + X * s * (W - 0.009);
        let bend: Vec<_> = (0..=10)
            .map(|i| {
                let (f, g) = (std::f32::consts::FRAC_PI_2 * i as f32 / 10.).sin_cos();
                a + (X * s * f + Z * (1. - g) + Y * f * 0.03) * 0.009
            })
            .collect();
        rim.conduit(&bend, 0.002, 10);
    }
}

// The nearly vertical folded edges are distinct from the slanting ones
// holding the pane. Their contours come from the two near-side views.
fn cheek(side: f32) -> MeshBuilder {
    let outline = [
        [0., 0.],
        [0.0016, 0.038],
        [0.0076, 0.084],
        [0.009, 0.086],
        [0.013, 0.087],
        [0.027, 0.081],
        [0.058, 0.060],
        [DEPTH, 0.053],
        [DEPTH, 0.013],
        [0.056, 0.006],
        [0.047, 0.],
    ];
    punched_plate(&outline, 0.0016, &[(PORT, PORT_R)]).placed(
        BASE + X * W * side,
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    )
}

fn cheek_lip(alloy: &mut MeshBuilder, rim: &mut MeshBuilder, side: f32) {
    let a = BASE + X * W * side;
    let centre = a + Y * PORT[0] + Z * PORT[1];
    for normal in [X, -X] {
        alloy.revolve(
            centre,
            normal,
            &[
                [0.00155, PORT_R + 0.00098],
                [0.00203, PORT_R + 0.0007],
                [0.00215, PORT_R + 0.00024],
                [0.00185, PORT_R],
                [0., PORT_R - 0.00014],
            ],
            48,
        );
    }
    let line = [
        a + Z * 0.007,
        a + Y * 0.0016 + Z * 0.038,
        a + Y * 0.0076 + Z * 0.084,
    ];
    alloy.conduit(&line, 0.00212, 16);
    for t in [0.008, 0.051] {
        let seat = a + Y * t + X * side * 0.00157 + Z * 0.009;
        rim.screw(seat, X * side, 0.00232, 120. * t * side);
    }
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
    // Mitre the outer rail into the folded cheek below and the flat pad
    // support above. A square cut would put its return across the side hole.
    let seat = |d: f32| {
        let foot = a + width * d + across * 0.002;
        let run = (foot.y - BASE.y) / -up.y;
        let start = foot + up * run.max(0.);
        let end = foot + up * ((0.852 - foot.z) / up.z);
        (start, end)
    };
    let depth = 0.033;
    let row = |s: f32| {
        let (a, b) = seat(0.);
        let (d, c) = seat(depth);
        let offset = across * s;
        [a, b, c, d, a].map(|v| v + offset).to_vec()
    };
    let inside = Inside::Point(a.midpoint(b) + width * depth * 0.5);
    rim.loft_open(&[row(-0.0028), row(0.0028)], inside);
    for (shift, normal) in [(-0.0028, -across), (0.0028, across)] {
        let mut plate = row(shift);
        plate.pop();
        rim.polygon(&plate, normal);
    }
    let (low, high) = seat(0.005);
    lining.casting(
        low.midpoint(high) - across * 0.004,
        up * (0.5 * low.distance(high) - 0.005),
        across * 0.0025,
        width * 0.007,
        0.0015,
    );
    for d in [0., depth] {
        let (start, end) = seat(d);
        let run = (end - start) * 0.5;
        rim.casting(
            start.midpoint(end),
            run,
            across * 0.0057,
            width * 0.0016,
            0.0015,
        );
        alloy.tube(start, end, 0.00185, 0.00185, 16);
    }
    let (start, end) = seat(0.016);
    for k in 0..6 {
        let p = start.lerp(end, (k as f32 + 0.64) / 6.56);
        let foot = p + across * 0.00268;
        rim.tube(foot, foot + across * 0.00036, 0.00391, 0.00367, 20);
        alloy.screw(foot + across * 0.00035, across, 0.00304, k as f32 * 1.31);
    }
    let lug = end - up * 0.012;
    alloy.tube(
        lug - across * 0.012,
        lug + across * 0.008,
        0.0075,
        0.0075,
        28,
    );
    alloy.screw(lug + across * 0.008, across, 0.0058, side * 0.3);
}
