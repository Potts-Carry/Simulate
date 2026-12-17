//! Inner windscreen retaining channel. The seven holes are visible in
//! Z-4986 with two narrow projections on each cheek. Each wing
//! view looks directly at the low near bore and through the pane
//! toward the high far bore. The upper lip is partly occluded.
//! The edges that vanish behind the padded upper rail are extrapolated.

mod seat;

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
const PORT: [f32; 2] = [0.035, 0.0331];
const UPPER: [f32; 2] = [0.039, 0.067];
const LEAN: f32 = 0.020;
const PORT_R: f32 = 0.01315;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut rim = MeshBuilder::new();
    let mut alloy = MeshBuilder::new();
    let mut lining = MeshBuilder::new();
    let mut rails = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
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
        channel(&mut rails, &mut trim, &mut lining, a, b, side);
    }
    seat::bottom(&mut rails, &mut trim);
    seat::rail(&mut rails);
    for (offset, r) in [(0., 0.00175), (DEPTH, 0.00235)] {
        let at = BASE + Y * offset;
        alloy.tube(at - X * W, at + X * W, r, r, 16);
        let stop = at + Z * 0.0024;
        seat::fold(&mut rim, stop, 0.0013, 0.0024);
        lining.tube(
            stop - X * W + Z * 0.0024,
            stop + X * W + Z * 0.0024,
            0.0015,
            0.0015,
            10,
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
        piece("/Rails", metal, rails),
        piece("/Beads", bright, trim),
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
                [0.0004, r - 0.0001],
                [0.0004, r + 0.00084],
                [0.00158, r + 0.00084],
            ],
            48,
        );
    }
    let inner = BASE + Y * (DEPTH - 0.00032);
    seat::fold(rim, inner + Z * 0.0059, 0.00163, 0.0043);
    let edge = inner + Z * 0.01025;
    alloy.tube(edge - X * W, edge + X * W, 0.0008, 0.0008, 8);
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
        [0.009, 0.105],
        [0.011, 0.111],
        [0.015, 0.114],
        [0.020, 0.114],
        [0.032, 0.108],
        [0.045, 0.096],
        [0.055, 0.080],
        [DEPTH, 0.060],
        [DEPTH, 0.013],
        [0.056, 0.006],
        [0.047, 0.],
    ];
    punched_plate(&outline, 0.0016, &[(PORT, PORT_R), (UPPER, PORT_R)]).placed(
        BASE + X * W * side,
        Quat::from_rotation_y(-side * LEAN) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    )
}

fn cheek_lip(alloy: &mut MeshBuilder, rim: &mut MeshBuilder, side: f32) {
    let a = BASE + X * W * side;
    let tilt = Quat::from_rotation_y(-side * LEAN);
    let up = tilt * Z;
    let x = tilt * X * side;
    for [y, z] in [PORT, UPPER] {
        let centre = a + Y * y + up * z;
        for normal in [x, -x] {
            alloy.revolve(
                centre,
                normal,
                &[
                    [0.00155, PORT_R + 0.00098],
                    [0.00203, PORT_R + 0.0007],
                    [0.00215, PORT_R + 0.00024],
                    [0.00185, PORT_R],
                    [0.00045, PORT_R - 0.00014],
                    [0.00045, PORT_R + 0.00098],
                    [0.00155, PORT_R + 0.00098],
                ],
                48,
            );
        }
    }
    let line = [
        a + up * 0.007,
        a + Y * 0.0016 + up * 0.038,
        a + Y * 0.0076 + up * 0.084,
        a + Y * 0.009 + up * 0.105,
    ];
    alloy.conduit(&line, 0.00212, 16);
    for t in [0.008, 0.051] {
        let seat = a + Y * t + x * 0.00157 + up * 0.009;
        rim.screw(seat, x, 0.00295, 120. * t * side);
    }
    let fore = a + Y * 0.055 + up * 0.054;
    for axis in [x, -x] {
        rim.tube(
            fore + axis * 0.0015,
            fore + axis * 0.0022,
            0.0054,
            0.0054,
            20,
        );
        alloy.screw(fore + axis * 0.0021, axis, 0.0037, 0.84 * side);
    }
    let at = a + Y * 0.018 + up * 0.103;
    let lip = [
        at + up * 0.001 - Y * 0.009,
        at + up * 0.009 - Y * 0.008,
        at + up * 0.014 - Y * 0.003,
        at + up * 0.014 + Y * 0.003,
        at + up * 0.009 + Y * 0.008,
    ];
    let arc = crate::mesh::fair_curve(&lip, 3);
    alloy.conduit(&arc, 0.00235, 14);
    for axis in [x, -x] {
        rim.tube(at + axis * 0.0015, at + axis * 0.0038, 0.0074, 0.0074, 24);
        alloy.tube(at + axis * 0.0037, at + axis * 0.0068, 0.0059, 0.0055, 6);
        rim.screw(at + axis * 0.0067, axis, 0.0035, side * 0.76);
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
    let depth = crate::canopy::INNER_CHANNEL_M;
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
        alloy.tube(start, end, 0.00185, 0.00185, 14);
    }
    let (start, end) = seat(0.016);
    for k in 0..6 {
        let p = start.lerp(end, (k as f32 + 0.64) / 6.56);
        let foot = p + across * 0.00268;
        rim.tube(foot, foot + across * 0.00036, 0.00391, 0.00367, 16);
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
