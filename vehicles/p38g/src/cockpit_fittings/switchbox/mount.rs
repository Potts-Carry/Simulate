//! Z-4986 shows two upright ears inside the panel scallop and the
//! triangular flanges below them. The edge-on depth of this support is
//! estimated from its overlap with the sloping switch box.

use super::{MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed, mat};
use crate::mesh::Inside;

const CENTRE: Vec3 = Vec3::new(0.001, 0.790, 0.188);

pub(super) fn prims() -> [P38MeshPrim; 2] {
    let mut shell = MeshBuilder::new();
    let mut bright = MeshBuilder::new();
    bridge(&mut shell, &mut bright);
    for sign in [-1., 1.] {
        cheek(&mut shell, &mut bright, sign);
    }
    [
        fixed(
            "/P38g/CockpitInterior/PanelMount",
            P38PartRole::CabinInterior,
            mat([0.028, 0.027, 0.024], 0.36, 0.37),
            shell,
        ),
        fixed(
            "/P38g/CockpitInterior/PanelMount/Studs",
            P38PartRole::CabinInterior,
            mat([0.31, 0.30, 0.28], 0.79, 0.244),
            bright,
        ),
    ]
}

fn cheek(shell: &mut MeshBuilder, bright: &mut MeshBuilder, sign: f32) {
    let into = X * sign;
    let foot = CENTRE + into * 0.035 + Z * 0.006;
    let crest = foot + Z * 0.080;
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
    // The starboard foot continues under the lower edge of the board.
    let span = if sign > 0. { 0.039 } else { 0.030 };
    let web = [0., 0.0032].map(|offset| {
        let base = foot - Y * (0.010 + offset);
        vec![
            base,
            base + into * span,
            base + into * 0.004 + Z * 0.058,
            base + Z * 0.058,
        ]
    });
    shell.loft(&web, true, Inside::Axis);
    let toe = foot - Y * 0.013 + into * (span - 0.0018) + Z * 0.0028;
    let tip = foot - Y * 0.013 + into * 0.003 + Z * 0.058;
    shell.tube(toe, tip, 0.0021, 0.00135, 14);
    shell.casting(
        foot + into * (span * 0.5) - Y * 0.001,
        into * (span * 0.5),
        Y * 0.014,
        Z * 0.0025,
        0.0018,
    );
    bright.screw(
        foot + into * (span - 0.009) - Y * 0.006 + Z * 0.0025,
        Z,
        0.0031,
        sign * 0.86,
    );
    let end = crest - Y * 0.018;
    shell.revolve(
        crest,
        Y,
        &[
            [-0.018, 0.],
            [-0.018, 0.008],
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
        &[
            [0., 0.],
            [0., 0.0079],
            [0.005, 0.0079],
            [0.006, 0.0064],
            [0.006, 0.],
        ],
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

// A narrow return on the lid supports the stepped cross-member.
// Its forward reach is limited by the fold at the instrument board.
// The two dark washers are visible edge on. Their thickness and
// the portion of the bearer behind them are inferred.
fn bridge(shell: &mut MeshBuilder, bright: &mut MeshBuilder) {
    let c = CENTRE + X * 0.003;
    shell.casting(
        c + Y * 0.016 + Z * 0.012,
        X * 0.032,
        Y * 0.028,
        Z * 0.010,
        0.003,
    );
    shell.casting(
        c - Y * 0.009 - Z * 0.008,
        X * 0.0265,
        Y * 0.012,
        Z * 0.0052,
        0.003,
    );
    let face = super::upper();
    for sign in [-1., 1.] {
        let at = face.at(0.004 + sign * 0.018, 0.109);
        shell.revolve(
            at,
            face.normal,
            &[
                [0., 0.],
                [0., 0.009],
                [0.001, 0.0094],
                [0.0022, 0.0094],
                [0.0028, 0.0073],
                [0.0058, 0.0073],
                [0.0063, 0.0067],
                [0.0063, 0.],
            ],
            24,
        );
        let pin = at + face.normal * 0.0063;
        bright.tube(pin, pin + Z * 0.004, 0.006, 0.006, 6);
        shell.tube(pin + Z * 0.004, pin + Z * 0.032, 0.00575, 0.00575, 24);
        let foot = c + X * 0.016 * sign;
        shell.revolve(
            foot - Z * 0.005,
            Z,
            &[
                [0., 0.],
                [0., 0.008],
                [0.001, 0.0087],
                [0.0038, 0.0087],
                [0.0055, 0.0078],
                [0.007, 0.0078],
                [0.007, 0.],
            ],
            24,
        );
    }
    // The two narrow lips reflect separately across the dark seat.
    for (z, w) in [(-0.009, 0.027), (0.006, 0.025)] {
        let front = c - Y * 0.016 + Z * z;
        shell.casting(front, X * w, Y * 0.007, Z * 0.0032, 0.002);
        shell.tube(
            front - X * w - Y * 0.0065 + Z * 0.0014,
            front + X * w - Y * 0.0065 + Z * 0.0014,
            0.00094,
            0.00094,
            12,
        );
    }
}
