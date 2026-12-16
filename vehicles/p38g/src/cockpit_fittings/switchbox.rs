//! Electrical switch box. Three elliptical rims in Z-4986 and the
//! ignition surround in the wing photographs constrain the sloping
//! lid. The fold lies about 57 mm aft of the ignition centre. Treat
//! the inferred 20 by 5 inch lid and the lower rake as estimates.

mod lettering;
mod meters;
mod mount;
mod tray;
pub(crate) use lettering::legends;

use super::{BOX_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, TOGGLE_BRIGHT, Vec3, fixed, mat};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const FOLD: Vec3 = Vec3::new(0., 0.6985, 0.1365);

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
    rims: MeshBuilder,
}

fn upper() -> Face {
    Face::new(Y + Z * 0.0895)
}
fn lower() -> Face {
    Face::new(Y * 0.201 + Z)
}

pub(crate) fn legend_frame() -> (Vec3, Vec3) {
    let face = upper();
    (face.at(0.125, 0.0265) + face.normal * 0.0004, face.up)
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut parts = BoxParts {
        black: MeshBuilder::new(),
        metal: MeshBuilder::new(),
        lettering: MeshBuilder::new(),
        rubber: MeshBuilder::new(),
        tin: MeshBuilder::new(),
        rims: MeshBuilder::new(),
    };
    let shell = tray::prims(&mut parts);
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
        ("/Rims", mat([0.44, 0.425, 0.397], 0.83, 0.253), parts.rims),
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
    .chain(shell)
    .chain([glass])
    .chain(mount::prims())
    .collect()
}

fn ignition(p: &mut BoxParts) {
    let plane = upper();
    let [x, h] = tray::IGNITION;
    let a = plane.at(x, h);
    let n = plane.normal;
    let v = plane.up;
    p.rims.revolve(
        a,
        n,
        &[
            [0.00269, 0.03995],
            [0.00283, 0.04017],
            [0.00310, 0.04016],
            [0.00334, 0.03996],
            [0.00341, 0.03910],
            [0.00324, 0.03881],
            [0.00279, 0.03864],
            [0.00269, 0.03995],
        ],
        64,
    );
    p.black.revolve(
        a,
        n,
        &[
            [0., 0.041],
            [0.002, 0.041],
            [0.00268, 0.040],
            [0.00268, 0.0386],
            [0.0012, 0.0384],
            [0.0012, 0.0347],
            [-0.005, 0.0347],
            [-0.005, 0.03515],
            [0., 0.03515],
            [0., 0.041],
        ],
        56,
    );
    p.rubber
        .tube(a + n * 0.0012, a + n * 0.0016, 0.03834, 0.03834, 56);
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
                [0.006, 0.],
                [0.006, 0.006],
                [0.011, 0.006],
                [0.013, 0.005],
                [0.017, 0.005],
                [0.017, 0.],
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
    let plate = plane.at(0.129, 0.0785);
    p.rubber
        .casting(plate, X * 0.0708, v * 0.033, n * 0.0006, 0.002);
    for (i, x) in tray::SWITCHES.into_iter().enumerate() {
        let c = plane.at(x, tray::ROW) + n * 0.0006;
        if i == 2 {
            p.tin.tube(c, c + n * 0.005, 0.006, 0.006, 6);
            p.lettering
                .ellipsoid(c + n * 0.005, Vec3::splat(0.004), 14, 8);
        } else {
            p.metal.toggle(c, n, v * 0.22, 0.94);
        }
        p.tin
            .screw(plane.at(x, 0.050) + n * 0.0006, n, 0.00145, x * 47.);
    }
    for x in [0.062, 0.196] {
        p.metal
            .screw(plane.at(x, 0.107) + n * 0.0006, n, 0.00165, x * 93.);
    }
    let [x, h] = tray::PAIR;
    let twin = plane.at(x, h);
    p.tin.casting(twin, X * 0.022, v * 0.024, n * 0.001, 0.002);
    p.black
        .casting(twin + n * 0.001, X * 0.021, v * 0.023, n * 0.0006, 0.0015);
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
    for (i, x) in tray::FRONT.into_iter().enumerate() {
        let c = plane.at(x, tray::AXIS);
        p.metal
            .toggle(c, n, -v * 0.39, if i < 2 { 1.12 } else { 0.91 });
        if i >= 4 {
            p.lettering
                .slab(c + v * 0.012, X * 0.006, v * 0.00066, n * 0.00025);
        }
        p.lettering
            .slab(c - v * 0.013, X * 0.0035, v * 0.00062, n * 0.00025);
    }
    for x in tray::RHEOSTATS {
        let c = plane.at(x, tray::DIMMER);
        p.tin.revolve(
            c,
            n,
            &[
                [0., 0.021],
                [0.0036, 0.021],
                [0.00476, 0.0205],
                [0.0052, 0.01955],
                [0.0052, 0.0189],
                [0.00478, 0.01845],
                [0., 0.01845],
                [0., 0.021],
            ],
            32,
        );
        p.rubber.fluted(c, n, 0.018, 0.019, 36);
        let front = c + n * 0.019;
        p.lettering.revolve(
            front,
            n,
            &[
                [0., 0.011],
                [0.0006, 0.010],
                [0.0006, 0.008],
                [0., 0.0075],
                [0., 0.011],
            ],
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
        .casting(face + Y * 0.024, X * 0.041, Z * 0.032, Y * 0.024, 0.004);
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
        p.tin.tube(a - X * 0.031, a + X * 0.031, 0.0011, 0.0011, 16);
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
