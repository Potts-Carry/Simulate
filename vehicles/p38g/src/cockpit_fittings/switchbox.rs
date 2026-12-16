//! Electrical switch box. Three elliptical rims in Z-4986 and the
//! ignition surround in the wing photographs constrain the sloping
//! lid. The fold lies about 57 mm aft of the ignition centre. Treat
//! the inferred 20 by 5 inch lid and the lower rake as estimates.

mod deck;
mod ignition;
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

// Keep the black ground, marks and lettering together on the same
// stock. Floating quads cast little rectangular shadows in raking light.
fn printed(name: &str, centre: Vec3, radius: f32, mesh: MeshBuilder) -> P38MeshPrim {
    fixed(
        &format!("/P38g/CockpitInterior/SwitchBoxes/{name}/print"),
        P38PartRole::DisplaySurface,
        mat([0.009, 0.009, 0.008], 0.07, 0.61),
        mesh,
    )
    .printed(centre, X, upper().up, radius)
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
    let switches = ignition::build(&mut parts);
    let deck = deck::build(&mut parts);
    let gauges = meters::build(&mut parts);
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
    .chain(switches)
    .chain(gauges)
    .chain(deck)
    .chain(mount::prims())
    .collect()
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

// The exposed plate is about 3 by 2¼ inches. The short sides are
// foreshortened differently in the two wing views. Preserve the small
// skew and leave the hole in the adjacent support exposed from both.
fn lower_cover(p: &mut BoxParts) {
    let face = Vec3::new(0.0822, 0.64928, 0.0308);
    let r = glam::Quat::from_rotation_x(-0.08926)
        * glam::Quat::from_rotation_y(-0.039)
        * glam::Quat::from_rotation_z(-0.06074);
    let [x, y, z] = [X, Y, Z].map(|v| r * v);
    p.tin.casting(
        face + y * 0.00123,
        x * 0.0381,
        z * 0.028575,
        y * 0.00123,
        0.00485,
    );
    for dx in [-0.026, 0.026] {
        for dz in [-0.0184, 0.0184] {
            p.metal.screw(
                face + x * dx + z * dz,
                -y,
                0.00327,
                0.67 + dx * 87. + dz * 13.,
            );
        }
    }
    p.black.casting(
        face + y * 0.0074,
        x * 0.04083,
        z * 0.0325,
        y * 0.00504,
        0.00625,
    );
    p.black.casting(
        face + y * 0.04041,
        x * 0.04025,
        z * 0.03245,
        y * 0.028,
        0.006,
    );
    // A folded plate takes the top of the case to the tray. Keep the
    // return behind the lip so the joint reads even under the glare.
    p.black.casting(
        face + y * 0.01268,
        x * 0.0408,
        z * 0.03294,
        y * 0.00085,
        0.0064,
    );
    p.black.casting(
        Vec3::new(0.085, 0.705, 0.063),
        X * 0.033,
        Y * 0.012,
        Z * 0.006,
        0.0027,
    );
    let edge = face + x * 0.04025 + y * 0.028;
    p.rubber
        .casting(edge - y * 0.009, z * 0.026, y * 0.006, x * 0.0035, 0.004);
    p.tin
        .tube(edge - x * 0.0002, edge + x * 0.006, 0.007, 0.007, 6);
}
