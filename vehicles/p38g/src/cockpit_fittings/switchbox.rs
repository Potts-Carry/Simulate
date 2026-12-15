//! Electrical panel below the instrument board. Z-4986 gives the switch
//! pattern. In the wing pair the large circular plate centres near
//! (-80, 753, 143) mm, the lower toggles near Y 710 and the two extended
//! paddles near Y 645. The fold below the title separates the two planes.
//! T.O. 01-75F-1 fig. 5 shows both angled plates and the two fan scales.

mod lettering;
mod meters;
mod mount;
pub(crate) use lettering::legends;

use super::{BOX_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, TOGGLE_BRIGHT, Vec3, fixed, mat};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const FOLD: Vec3 = Vec3::new(0., 0.713, 0.121);
const BOX_CENTRE: f32 = 0.109;
const HALF_SPAN: f32 = 0.249;

struct Face {
    up: Vec3,
    normal: Vec3,
}

impl Face {
    fn new(up: Vec3) -> Self {
        let up = up.normalize();
        Self {
            up,
            normal: X.cross(up),
        }
    }
    fn at(&self, x: f32, h: f32) -> Vec3 {
        FOLD + X * x + self.up * h
    }
}

struct BoxParts {
    black: MeshBuilder,
    metal: MeshBuilder,
    lettering: MeshBuilder,
    rubber: MeshBuilder,
    tin: MeshBuilder,
}

fn upper() -> Face {
    Face::new(Y * 0.068 + Z * 0.068)
}
fn lower() -> Face {
    Face::new(Y * 0.008 + Z * 0.070)
}

pub(crate) fn legend_frame() -> (Vec3, Vec3) {
    let face = upper();
    (face.at(0.125, 0.020) + face.normal * 0.0004, face.up)
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut parts = BoxParts {
        black: MeshBuilder::new(),
        metal: MeshBuilder::new(),
        lettering: MeshBuilder::new(),
        rubber: MeshBuilder::new(),
        tin: MeshBuilder::new(),
    };
    enclosure(&mut parts);
    ignition(&mut parts);
    upper_switches(&mut parts);
    let glass = meters::build(&mut parts);
    lower_switches(&mut parts);
    paddles(&mut parts);
    lower_cover(&mut parts);
    [
        ("", BOX_BLACK, parts.black),
        ("/Toggles", TOGGLE_BRIGHT, parts.metal),
        (
            "/Graduations",
            mat([0.76, 0.72, 0.59], 0., 0.57),
            parts.lettering,
        ),
        (
            "/Dials",
            mat([0.009, 0.009, 0.008], 0.07, 0.61),
            parts.rubber,
        ),
        ("/Plated", mat([0.297, 0.284, 0.263], 0.72, 0.31), parts.tin),
    ]
    .into_iter()
    .map(|(suffix, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/SwitchBoxes{suffix}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .chain([glass])
    .chain(mount::prims())
    .collect()
}

fn enclosure(p: &mut BoxParts) {
    let frame = upper();
    let v = frame.up;
    let n = frame.normal;
    p.black.casting(
        frame.at(BOX_CENTRE, 0.048) - n * 0.019,
        X * HALF_SPAN,
        v * 0.048,
        n * 0.019,
        0.004,
    );
    p.tin.casting(
        frame.at(BOX_CENTRE, 0.001),
        X * (HALF_SPAN - 0.001),
        v * 0.0015,
        n * 0.0012,
        0.001,
    );
    let row = lower();
    p.black.casting(
        row.at(BOX_CENTRE, -0.035) - row.normal * 0.045,
        X * HALF_SPAN,
        row.up * 0.036,
        row.normal * 0.045,
        0.005,
    );
    for (i, x) in [-0.132, -0.063, 0.026, 0.129, 0.242, 0.348]
        .into_iter()
        .enumerate()
    {
        for y in [0.007, 0.089] {
            p.metal
                .screw(frame.at(x, y), n, 0.0026, 0.32 + i as f32 * 0.71);
        }
        p.tin.screw(row.at(x, -0.065), row.normal, 0.0033, x * 73.);
    }
    // The back of the box returns to the panel mount under the lower flanges.
    for x in [-0.118, 0.212, 0.333] {
        p.black.casting(
            Vec3::new(x, 0.810, 0.118),
            X * 0.016,
            Y * 0.027,
            Z * 0.021,
            0.004,
        );
        p.tin.screw(Vec3::new(x, 0.825, 0.097), -Z, 0.005, 0.3);
    }
}

fn ignition(p: &mut BoxParts) {
    let plane = upper();
    let a = plane.at(-0.080, 0.045);
    let n = plane.normal;
    let v = plane.up;
    p.metal.revolve(
        a,
        n,
        &[
            [0., 0.039],
            [0.002, 0.039],
            [0.003, 0.038],
            [0.003, 0.0365],
            [0.001, 0.0365],
        ],
        56,
    );
    p.rubber.tube(a, a + n * 0.0016, 0.037, 0.037, 56);
    p.lettering.casting(
        a + v * 0.017 + n * 0.0018,
        X * 0.005,
        v * 0.010,
        n * 0.0004,
        0.001,
    );
    for side in [-1., 1.] {
        let c = a + X * side * 0.018 - v * 0.010 + n * 0.0016;
        p.tin.tube(c, c + n * 0.006, 0.010, 0.009, 6);
        p.metal.revolve(
            c,
            n,
            &[
                [0.006, 0.006],
                [0.011, 0.006],
                [0.013, 0.005],
                [0.017, 0.005],
            ],
            20,
        );
        p.metal.casting(
            c + n * 0.015 - v * 0.006,
            X * 0.0045,
            v * 0.013,
            n * 0.004,
            0.004,
        );
        p.rubber.screw(c + n * 0.019, n, 0.0026, 1.02);
        for k in -3..=3 {
            let t = k as f32 * 0.44;
            let d = X * t.sin() + v * t.cos();
            p.lettering
                .slab(c + d * 0.014, d * 0.001, n.cross(d) * 0.0006, n * 0.00026);
        }
        p.tin
            .screw(a + X * side * 0.031 - v * 0.027, n, 0.0033, 0.7 * side);
    }
}

fn upper_switches(p: &mut BoxParts) {
    let plane = upper();
    let v = plane.up;
    let n = plane.normal;
    let plate = plane.at(0.1265, 0.067);
    p.rubber
        .casting(plate, X * 0.0695, v * 0.024, n * 0.0006, 0.002);
    for (i, x) in [0.068, 0.087, 0.107, 0.127, 0.146, 0.166, 0.185]
        .into_iter()
        .enumerate()
    {
        let c = plane.at(x, 0.068) + n * 0.0006;
        if i == 2 {
            p.tin.tube(c, c + n * 0.005, 0.006, 0.006, 6);
            p.lettering
                .ellipsoid(c + n * 0.005, Vec3::splat(0.004), 14, 8);
        } else {
            p.metal.toggle(c, n, v * 0.93, 0.88);
        }
        p.tin
            .screw(plane.at(x, 0.047) + n * 0.0006, n, 0.00145, x * 47.);
    }
    for x in [0.060, 0.193] {
        p.metal
            .screw(plane.at(x, 0.088) + n * 0.0006, n, 0.00165, x * 93.);
    }
    let twin = plane.at(0.037, 0.049);
    p.tin.casting(twin, X * 0.022, v * 0.021, n * 0.001, 0.002);
    p.black
        .casting(twin + n * 0.001, X * 0.021, v * 0.020, n * 0.0006, 0.0015);
    for side in [-1., 1.] {
        let c = twin + X * side * 0.010 + n * 0.0016;
        p.metal.tube(c, c + n * 0.004, 0.006, 0.005, 6);
        for s in [-1., 1.] {
            p.tin.screw(
                twin + X * (0.0175 * side) + v * (0.016 * s) + n * 0.00165,
                n,
                0.0017,
                1.91 * s,
            );
        }
        p.lettering
            .ellipsoid(c + n * 0.005, Vec3::splat(0.0038), 16, 8);
    }
}

fn lower_switches(p: &mut BoxParts) {
    let plane = lower();
    let n = plane.normal;
    let v = plane.up;
    for (i, x) in [0.018, 0.052, 0.080, 0.101, 0.121, 0.141, 0.161]
        .into_iter()
        .enumerate()
    {
        let c = plane.at(x, -0.032);
        p.metal
            .toggle(c, n, -v * 0.39, if i < 2 { 1.12 } else { 0.91 });
        if i >= 4 {
            p.lettering
                .slab(c + v * 0.012, X * 0.006, v * 0.00066, n * 0.00025);
        }
        p.lettering
            .slab(c - v * 0.013, X * 0.0035, v * 0.00062, n * 0.00025);
    }
    for x in [0.262, 0.321] {
        let c = plane.at(x, -0.036);
        p.tin.revolve(
            c,
            n,
            &[[0., 0.021], [0.004, 0.021], [0.005, 0.019], [0.005, 0.016]],
            32,
        );
        p.rubber.fluted(c, n, 0.018, 0.019, 36);
        let front = c + n * 0.019;
        p.lettering.revolve(
            front,
            n,
            &[[0., 0.011], [0.0006, 0.010], [0.0006, 0.008], [0., 0.0075]],
            28,
        );
        p.lettering
            .slab(front + v * 0.011, X * 0.0014, v * 0.004, n * 0.0008);
        p.metal.screw(front, n, 0.003, 0.3);
    }
}

fn paddles(p: &mut BoxParts) {
    let face = Vec3::new(-0.0855, 0.648, 0.098);
    p.black
        .casting(face + Y * 0.034, X * 0.041, Z * 0.032, Y * 0.034, 0.004);
    p.tin.casting(face, X * 0.040, Z * 0.030, Y * 0.001, 0.002);
    for side in [-1., 1.] {
        let c = face + X * 0.0205 * side + Z * 0.012;
        p.rubber
            .casting(c - Y * 0.001, X * 0.008, Z * 0.017, Y * 0.001, 0.005);
        p.tin.tube(c - Y * 0.001, c - Y * 0.010, 0.007, 0.006, 6);
        let pin = c - Y * 0.010;
        let down = Vec3::new(0., -0.44, -0.898);
        p.metal.casting(
            pin + down * 0.015,
            X * 0.005,
            down * 0.020,
            down.cross(X) * 0.004,
            0.004,
        );
        p.tin.screw(pin - Y * 0.004, -Y, 0.0035, side);
        for sign in [-1., 1.] {
            p.metal.screw(
                face + X * side * 0.035 + Z * sign * 0.025 - Y * 0.001,
                -Y,
                0.0028,
                side + sign,
            );
        }
    }
    for y in [0.658, 0.678, 0.698] {
        let a = Vec3::new(face.x, y, 0.130);
        p.tin.casting(a, X * 0.031, Y * 0.001, Z * 0.001, 0.0008);
    }
}

fn lower_cover(p: &mut BoxParts) {
    let face = Vec3::new(0.081, 0.654, 0.032);
    p.black
        .casting(face + Y * 0.035, X * 0.049, Z * 0.032, Y * 0.035, 0.008);
    p.tin
        .casting(face - Y * 0.001, X * 0.037, Z * 0.026, Y * 0.0014, 0.003);
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            p.metal.screw(
                face + Vec3::new(s * 0.031, -0.0024, t * 0.020),
                -Y,
                0.003,
                s + 0.47 * t,
            );
        }
    }
    let edge = face + X * 0.049 + Y * 0.028;
    p.rubber
        .casting(edge - Y * 0.021, Z * 0.030, Y * 0.007, X * 0.004, 0.004);
    p.tin
        .tube(edge - X * 0.005, edge + X * 0.006, 0.007, 0.007, 6);
}
