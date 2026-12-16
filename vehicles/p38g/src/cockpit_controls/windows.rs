//! Winding handles in T.O. 01-75FB-1 figs. 9–11. The handle lying
//! crosswise in fig. 9 constrains the throw and grip projection. The
//! starboard escutcheon and downward handle use the oblique photo of
//! the reconnaissance cockpit (33rd PRS, Kent Ramsey, KAR023) as a proxy.

mod reveal;

use super::{
    CADMIUM, GRIP_WORN, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, control, fixed,
    mat, turn,
};
use crate::mesh::Inside;
use std::f32::consts::TAU;

const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut out = Vec::new();
    for (side, name, channel, rest, phase) in [
        (-1., "Left", "window_left", 0.751, 3.554_f32),
        (1., "Right", "window_right", 0.630, -1.547_f32),
    ] {
        let a = Vec3::new(side * 0.362, 0.033, 0.2395);
        let n = -side * Vec3::X;
        let d = Y * phase.cos() + Z * phase.sin();
        let path = format!("/P38g/CockpitInterior/Window{name}");
        out.extend(reveal::prims(a, n, &path));
        // Neither view establishes the reduction or the glass height.
        // Assume three turns over the full travel and index the two
        // handles at the respective far-side sash settings.
        let joint = turn(channel, a, n, TAU * 3., rest);
        let pin = a + d * 0.0535;
        let mut web = arm(a, n, d);
        let mut grip = MeshBuilder::new();
        let mut trim = MeshBuilder::new();
        journal(&mut web, &mut trim, a, n);
        spinner(&mut web, &mut trim, &mut grip, pin, n);
        let finish = if side < 0. { WORN_STEEL } else { GRIP_WORN };
        for (suffix, material, mesh) in [
            ("Arm", mat([0.41, 0.389, 0.33], 0.76, 0.274), web),
            ("Pin", WORN_STEEL, trim),
            ("Grip", finish, grip),
        ] {
            out.push(control(
                &format!("{path}/{suffix}"),
                material,
                mesh,
                &[joint],
            ));
        }
    }
    out
}

fn arm(a: Vec3, n: Vec3, d: Vec3) -> MeshBuilder {
    let across = n.cross(d);
    let mut metal = MeshBuilder::new();
    let at = |s: f32| a + d * (s * 0.001);
    let rows = [
        (-9.4, 3.4, 2.35),
        (-8.2, 6.2, 3.61),
        (-5.4, 8.52, 4.3),
        (-1., 9.9, 5.1),
        (4., 9.81, 5.04),
        (10., 8.64, 4.1),
        (16., 7.76, 3.66),
        (38., 6.1, 3.48),
        (49., 6.1, 3.85),
        (53.5, 6.65, 4.3),
        (56., 6.3, 4.1),
        (58.3, 5.38, 3.78),
        (59.6, 3.87, 3.17),
        (60.25, 2.5, 2.2),
    ]
    .map(|(s, r, h)| {
        (0..32)
            .map(|i| {
                let (sn, cs) = (TAU * i as f32 / 32.).sin_cos();
                let curve = |q: f32| q.signum() * q.abs().powf(0.68);
                at(s) + (across * (r * curve(cs)) + n * (h * curve(sn))) * 0.001
            })
            .collect::<Vec<_>>()
    });
    metal.loft(&rows, false, Inside::Axis);
    if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
        metal.cast_face(first, at(-9.4), -d);
        metal.cast_face(last, at(60.25), d);
    }
    metal
}

fn journal(web: &mut MeshBuilder, trim: &mut MeshBuilder, a: Vec3, n: Vec3) {
    web.revolve(
        a,
        n,
        &[
            [-0.029, 0.],
            [-0.029, 0.0046],
            [-0.006, 0.0046],
            [-0.006, 0.0082],
            [-0.0055, 0.0088],
            [-0.003, 0.0088],
            [0.002, 0.0072],
            [0.005, 0.0063],
            [0.0057, 0.0056],
            [0.0057, 0.],
        ],
        32,
    );
    trim.screw(a + n * 0.0058, n, 0.00395, 1.05);
}

fn spinner(
    web: &mut MeshBuilder,
    trim: &mut MeshBuilder,
    grip: &mut MeshBuilder,
    a: Vec3,
    n: Vec3,
) {
    web.revolve(
        a,
        n,
        &[
            [-0.003, 0.],
            [-0.003, 0.0054],
            [0.0045, 0.0054],
            [0.0051, 0.0061],
            [0.0065, 0.0061],
            [0.0069, 0.0054],
            [0.0069, 0.0027],
            [0.0307, 0.0027],
            [0.0307, 0.],
        ],
        24,
    );
    grip.revolve(
        a,
        n,
        &[
            [0.0073, 0.003],
            [0.0073, 0.0052],
            [0.0084, 0.006],
            [0.0098, 0.0062],
            [0.0115, 0.0058],
            [0.015, 0.0051],
            [0.0185, 0.0052],
            [0.022, 0.006],
            [0.0257, 0.0074],
            [0.0284, 0.0078],
            [0.0301, 0.00755],
            [0.0313, 0.00684],
            [0.032, 0.0055],
            [0.032, 0.0047],
            [0.03045, 0.0047],
            [0.03045, 0.003],
            [0.0073, 0.003],
        ],
        40,
    );
    trim.screw(a + n * 0.0307, n, 0.004, 0.23);
}
