//! Z-4986 shows two upright ears inside the panel scallop and the
//! triangular flanges below them. The edge-on depth of this support is
//! estimated from its overlap with the sloping switch box.

use super::{MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed, mat};
use crate::mesh::Inside;

const CENTRE: Vec3 = Vec3::new(0.001, 0.790, 0.188);

pub(super) fn prims() -> [P38MeshPrim; 2] {
    let mut shell = MeshBuilder::new();
    let mut bright = MeshBuilder::new();
    // The front lip falls back to leave space for the adjacent plate.
    shell.casting(
        CENTRE + Y * 0.014 + Z * 0.014,
        X * 0.035,
        Y * 0.038,
        Z * 0.010,
        0.003,
    );
    shell.casting(
        CENTRE - Y * 0.020 - Z * 0.006,
        X * 0.037,
        Y * 0.010,
        Z * 0.012,
        0.003,
    );
    shell.casting(
        CENTRE - Y * 0.018 + Z * 0.003,
        X * 0.030,
        Z * 0.0027,
        Y * 0.013,
        0.0018,
    );
    for sign in [-1., 1.] {
        cheek(&mut shell, &mut bright, sign);
    }
    [
        fixed(
            "/P38g/CockpitInterior/PanelMount",
            P38PartRole::CabinInterior,
            mat([0.021, 0.021, 0.019], 0.22, 0.52),
            shell,
        ),
        fixed(
            "/P38g/CockpitInterior/PanelMount/Studs",
            P38PartRole::CabinInterior,
            mat([0.34, 0.32, 0.27], 0.72, 0.32),
            bright,
        ),
    ]
}

fn cheek(shell: &mut MeshBuilder, bright: &mut MeshBuilder, sign: f32) {
    let into = X * sign;
    let foot = CENTRE + into * 0.035;
    let crest = foot + Z * 0.086;
    shell.casting(foot + Z * 0.040, Y * 0.022, Z * 0.044, into * 0.004, 0.003);
    // The return under the panel is visible in the gap between the two lugs.
    let side = foot - into * 0.016;
    shell.casting(
        side + Y * 0.020 + Z * 0.035,
        X * 0.0158,
        Z * 0.035,
        Y * 0.023,
        0.0075,
    );
    let web = [0., 0.0032].map(|offset| {
        let base = foot - Y * (0.010 + offset);
        vec![
            base,
            base + into * 0.032,
            base + into * 0.004 + Z * 0.064,
            base + Z * 0.064,
        ]
    });
    shell.loft(&web, true, Inside::Axis);
    shell.casting(
        foot + into * 0.014 - Y * 0.007,
        into * 0.016,
        Y * 0.013,
        Z * 0.0025,
        0.0018,
    );
    bright.screw(
        foot + into * 0.020 - Y * 0.008 + Z * 0.0025,
        Z,
        0.0031,
        sign * 0.86,
    );
    let end = crest - Y * 0.018;
    shell.revolve(
        crest,
        Y,
        &[
            [-0.017, 0.009],
            [-0.013, 0.010],
            [0.012, 0.010],
            [0.015, 0.008],
            [0.015, 0.],
        ],
        28,
    );
    bright.revolve(
        end,
        -Y,
        &[[0., 0.0079], [0.005, 0.0079], [0.006, 0.0064], [0.006, 0.]],
        24,
    );
    bright.casting(
        end + Z * 0.001 - Y * 0.006,
        Z * 0.0145,
        X * 0.0042,
        Y * 0.0024,
        0.0026,
    );
    bright.screw(end + Z * 0.001 - Y * 0.0085, -Y, 0.0028, 1.34 + sign * 0.34);
}
