//! Visible spindles over the rotating hands. Dimensions are estimates
//! from the concentric highlights and shadows in Lockheed Z-4986.

use std::f32::consts::PI;

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, FACE_RECESS_M, Opening};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part, row_centroid};

const OUT: Vec3 = Vec3::NEG_Y;

pub(super) fn details(frame: DMat4, openings: &[Opening]) -> [P38MeshPrim; 2] {
    let mut shields = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    for o in openings {
        let centre = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
        let angle = match o.slot.as_str() {
            "engine_rpm_left" => 0.146,
            "engine_rpm_right" => -0.33,
            "engine_mp_left" | "engine_mp_right" => {
                manifold(&mut shields, &mut screws, centre);
                continue;
            }
            _ => continue,
        };
        tachometer(&mut shields, &mut screws, centre, angle);
    }
    let piece = |name: &str, finish, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Spindles/{name}"),
            P38PartRole::CabinInterior,
            finish,
            frame,
            mesh,
        )
    };
    [
        piece("Shields", mat([0.013, 0.013, 0.014], 0.25, 0.38), shields),
        piece("Caps", mat([0.154, 0.15, 0.14], 0.76, 0.285), screws),
    ]
}

// The pressed disc obscures the hand root but doesn't rotate with it.
// TM 1-413 fig. 18 shows two ears. The slot and diamond hand agree
// better with the Weston 545. Neither establishes the maker of this pair.
fn tachometer(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3, angle: f32) {
    black.revolve(
        c,
        OUT,
        &[
            [0.00220, 0.],
            [0.00220, 0.0041],
            [0.00226, 0.00437],
            [0.00226, 0.01195],
            [0.00246, 0.01205],
            [0.00263, 0.01195],
            [0.00269, 0.01161],
            [0.00269, 0.00657],
            [0.00283, 0.00632],
            [0.00297, 0.00622],
            [0.00297, 0.],
        ],
        40,
    );
    for sign in [-1., 1.] {
        let eye = c + Vec3::X * sign * 0.01435;
        black.casting(
            eye - Vec3::X * sign * 0.00141 + OUT * 0.00253,
            Vec3::X * 0.00352,
            Vec3::Z * 0.00259,
            OUT * 0.00038,
            0.00207,
        );
        black.revolve(
            eye,
            OUT,
            &[
                [0.00291, 0.],
                [0.00291, 0.00155],
                [0.00308, 0.0014],
                [0.00314, 0.00109],
                [0.00321, 0.],
            ],
            14,
        );
    }
    metal.revolve(
        c,
        OUT,
        &[
            [0.00297, 0.],
            [0.00297, 0.00539],
            [0.00335, 0.00555],
            [0.00358, 0.00555],
            [0.00358, 0.],
        ],
        32,
    );
    crown(metal, c, angle);
}

// Splitting the dome down a chord on either side leaves a real slot.
// A dark line painted on the head would disappear in the reflection.
fn crown(mesh: &mut MeshBuilder, c: Vec3, angle: f32) {
    let (sn, cs) = angle.sin_cos();
    let axis = Vec3::Z * cs - Vec3::X * sn;
    for side in [-1., 1.] {
        let across = OUT.cross(axis) * side;
        let cheek = |height: f32, r: f32| {
            let offset = (0.35 / r).asin();
            (0..=14)
                .map(|i| {
                    let a = offset + (PI - 2. * offset) * i as f32 / 14.;
                    let (s, t) = a.sin_cos();
                    c + (OUT * height + (axis * t + across * s) * r) * 0.001
                })
                .collect()
        };
        let rows = [
            cheek(3.58, 5.55),
            cheek(3.95, 5.46),
            cheek(4.32, 5.03),
            cheek(4.71, 4.12),
            cheek(5.04, 2.9),
            cheek(5.22, 1.69),
        ];
        mesh.loft(&rows, false, Inside::Axis);
        for (row, sign) in [(rows.first(), -1.), (rows.last(), 1.)] {
            if let Some(rim) = row
                && let Some(at) = row_centroid(row)
            {
                mesh.cast_face(rim, at, OUT * sign);
            }
        }
    }
}

// The D-9 illustration shows a round boss with a bright centre.
// Both rolled diameters are estimated against the 68 mm scale.
fn manifold(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3) {
    black.revolve(
        c,
        OUT,
        &[
            [0.00184, 0.],
            [0.00184, 0.00304],
            [0.00207, 0.0031],
            [0.00232, 0.00294],
            [0.00251, 0.00249],
            [0.00251, 0.00202],
            [0.00225, 0.0018],
            [0.00225, 0.],
        ],
        18,
    );
    metal.revolve(
        c,
        OUT,
        &[
            [0.00221, 0.],
            [0.00221, 0.00169],
            [0.00255, 0.00177],
            [0.00284, 0.00148],
            [0.00298, 0.00108],
            [0.00304, 0.],
        ],
        16,
    );
}
