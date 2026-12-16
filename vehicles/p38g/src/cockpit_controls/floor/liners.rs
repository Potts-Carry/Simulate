//! Inner cheeks beside the pedal hangers. The floor junction and
//! the rivet rows in the two wing views put the second upright near
//! FS 110, about 13 in off centre. The return folds, the attachment
//! behind each console and the obscured forward ends are inferred.

use super::{MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, deck, fixed, mat};
use std::f32::consts::FRAC_PI_2;

const INNER: f32 = 0.333375;
const LIP: f32 = 0.0016;
const AFT: f32 = 0.704;
const FWD: f32 = 1.111;
const TOP: f32 = 0.061;
const BASE: f32 = deck::LEVEL + 0.0001;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut pressed = MeshBuilder::new();
    let mut heads = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut pipe = MeshBuilder::new();
    for side in [-1., 1.] {
        cheek(&mut pressed, side);
        rivets(&mut heads, side);
    }
    transition(&mut pressed);
    run(&mut pipe, &mut hardware);
    [
        ("", mat([0.157, 0.18, 0.132], 0.18, 0.473), pressed),
        ("/Rivets", mat([0.322, 0.332, 0.276], 0.37, 0.407), heads),
        ("/Clips", mat([0.386, 0.361, 0.294], 0.65, 0.359), hardware),
        ("/Line", mat([0.454, 0.44, 0.387], 0.29, 0.444), pipe),
    ]
    .into_iter()
    .map(|(part, finish, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/FootwellLiners{part}"),
            P38PartRole::CabinInterior,
            finish,
            mesh,
        )
    })
    .collect()
}

fn cheek(panel: &mut MeshBuilder, s: f32) {
    // The foot turns outboard. An inward flange would cover the
    // second run of flush heads on the walk.
    let section = |y| {
        [
            (0.020, BASE),
            (0.003, BASE),
            (0., BASE + 0.003),
            (0., TOP - 0.003),
            (0.003, TOP),
            (0.026, TOP),
            (0.026, TOP - LIP),
            (0.0037, TOP - LIP),
            (LIP, TOP - 0.0037),
            (LIP, BASE + 0.0037),
            (0.0037, BASE + LIP),
            (0.020, BASE + LIP),
        ]
        .map(|(dx, z)| Vec3::new((INNER + dx) * s, y, z))
        .to_vec()
    };
    panel.folded_channel(&[section(AFT), section(FWD)]);
    for y in [0.7578, 0.808, 0.967, 1.078] {
        let face = [-0.236, 0.058].map(|z| {
            let c = Vec3::new(s * (INNER + LIP), station(y, z), z);
            let normal = s * X;
            [
                (0., -0.013),
                (0.009, -0.013),
                (0.012, -0.01),
                (0.012, 0.01),
                (0.009, 0.013),
                (0., 0.013),
            ]
            .map(|(dx, dy)| c + normal * dx + Y * dy)
            .to_vec()
        });
        panel.folded_channel(&face);
    }
}

// The two rows have a slight forward lean in both negatives.
fn station(y: f32, z: f32) -> f32 {
    y + 0.06 * (z + 0.194)
}

fn rivets(heads: &mut MeshBuilder, s: f32) {
    let pin = |heads: &mut MeshBuilder, y: f32, z: f32, r: f32| {
        let row = y - s * 0.0025;
        let p = Vec3::new(INNER * s, station(row, z), z);
        heads.revolve(
            p,
            -s * X,
            &[
                [-0.0003, 0.],
                [-0.0003, r],
                [0.00064, r],
                [0.00123, r * 0.76],
                [0.00169, r * 0.41],
                [0.00176, 0.],
            ],
            16,
        );
    };
    for y in [0.7578, 0.808, 0.967, 1.078] {
        // The port row starts about half an inch lower.
        let first = -0.2248 + s * 0.00635;
        for j in 0..8 {
            let z = if s < 0. && j == 5 {
                -0.056
            } else {
                first + j as f32 * 0.0365
            };
            // The shaft block takes the top of the second row.
            if (s > 0. && j == 3 && y < 0.9) || (y == 0.808 && j == 7) {
                continue;
            }
            pin(heads, y, z, 0.0037);
        }
        if y < 0.9 {
            let (step, rise) = if s > 0. {
                (0.0013, 0.0892)
            } else {
                (0., 0.09125)
            };
            pin(heads, y + step, first + rise, 0.0034);
        }
    }
    for z in [-0.152, -0.080, -0.004] {
        pin(heads, 0.719, z, 0.0035);
    }
}

fn transition(panel: &mut MeshBuilder) {
    let extension = [BASE, TOP].map(|z| {
        [
            (0.355, 0.633),
            (0.355, 0.649),
            (0.354, 0.652),
            (INNER + 0.001, 0.673),
            (INNER, 0.677),
            (INNER, AFT),
            (INNER + LIP, AFT),
            (INNER + LIP, 0.6773),
            (INNER + 0.0025, 0.6737),
            (0.3555, 0.6527),
            (0.3566, 0.6492),
            (0.3566, 0.633),
        ]
        .map(|(x, y)| Vec3::new(x, y, z))
        .to_vec()
    });
    panel.folded_channel(&extension);
    let a = Vec3::new(INNER, AFT, -0.018);
    let b = Vec3::new(INNER, 0.902, -0.103);
    let h = (b - a).normalize().cross(X);
    let flange = [a, b].map(|c| {
        [
            (0., -0.001),
            (0.001, -0.001),
            (0.001, 0.008),
            (-0.005, 0.008),
            (-0.008, 0.005),
            (-0.008, -0.003),
            (-0.006, -0.003),
            (-0.006, 0.004),
            (-0.004, 0.006),
            (0., 0.006),
        ]
        .map(|(dx, d)| c + X * dx + h * d)
        .to_vec()
    });
    panel.folded_channel(&flange);
}

fn run(pipe: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let a = Vec3::new(0.321, 0.748, -0.100);
    let dir = (Y - Z * 0.212).normalize();
    // A radius smaller than the bore folds the inside of the bend
    // back on itself. Leave the run between both clips straight.
    let mut path = Vec::new();
    for (along, r, sign) in [(-0.070, 0.034, -1.), (0.194, INNER - a.x, 1.)] {
        for k in 0..=20 {
            let (s, c) = (FRAC_PI_2 * (k as f32 / 20. - (1. - sign) * 0.5)).sin_cos();
            path.push(a + dir * (along + r * s) + X * (r * (1. - c)));
        }
    }
    pipe.conduit(&path, 0.0078, 20);
    for offset in [0., 0.143] {
        clip(metal, a + dir * offset, dir);
    }
    for p in [path.first(), path.last()].into_iter().flatten() {
        metal.revolve(
            *p,
            -X,
            &[
                [-0.0005, 0.00925],
                [-0.0005, 0.012],
                [0.001, 0.012],
                [0.0016, 0.011],
                [0.0021, 0.01025],
                [0.0021, 0.00925],
                [-0.0005, 0.00925],
            ],
            24,
        );
    }
}

fn clip(metal: &mut MeshBuilder, p: Vec3, dir: Vec3) {
    let rise = X.cross(dir);
    let strap = [-0.00635, 0.00635].map(|dy| {
        let point = |x, h| p + X * x + rise * h + dir * dy;
        let arc = |r: f32, k: i32| {
            let t = (k as f32 * 0.5 / 18. + 0.25) * std::f32::consts::TAU;
            point(r * t.cos(), r * t.sin())
        };
        let mut strip = vec![
            point(0.0106, 0.033),
            point(0.0106, 0.012),
            point(0.0085, 0.0099),
        ];
        strip.extend((0..=18).map(|k| arc(0.0099, k)));
        strip.extend([
            point(0.0097, -0.0099),
            point(0.0124, -0.007),
            point(0.0124, -0.004),
            point(0.0106, -0.004),
            point(0.0106, -0.006),
            point(0.0085, -0.008),
        ]);
        strip.extend((0..=18).rev().map(|k| arc(0.008, k)));
        strip.extend([
            point(0.00945, 0.008),
            point(0.0124, 0.0109),
            point(0.0124, 0.033),
        ]);
        strip
    });
    metal.folded_channel(&strap);
    let bolt = p + X * 0.0106 + rise * 0.026;
    metal.tube(bolt, bolt - X * 0.0025, 0.006, 0.006, 18);
    metal.tube(bolt - X * 0.0025, bolt - X * 0.0061, 0.0049, 0.0049, 6);
    metal.screw(bolt - X * 0.0061, -X, 0.0032, 0.56);
}
