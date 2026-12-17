//! The hub has independent polished lands and dark recessed bands.
//! In the two wing views the visible fastener pair spans about 49 mm
//! and sits about 28 mm aft of the spoke centre. The nearest lip is
//! another 11 mm towards the pilot. Return depths are inferred.

use super::{MeshBuilder, Vec3, axle, hub};
use std::f32::consts::FRAC_PI_2;

fn turn(mesh: &mut MeshBuilder, profile: &[[f32; 2]]) {
    let metres: Vec<_> = profile
        .iter()
        .map(|&[h, r]| [h * 0.001, r * 0.001])
        .collect();
    mesh.revolve(hub(), -axle(), &metres, 64);
}

pub(super) fn build(metal: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    turn(
        metal,
        &[
            [-13., 0.],
            [-13., 13.7],
            [-26., 13.7],
            [-27., 14.4],
            [-27., 30.],
            [-25.8, 32.],
            [-23., 34.],
            [-20., 35.],
            [-18., 35.],
            [-17.2, 33.4],
            [-16.1, 32.6],
            [5.2, 32.6],
            [6.5, 35.7],
            [7.7, 37.2],
            [9., 37.6],
            [16.7, 37.6],
            [18.3, 37.2],
            [19.7, 36.4],
            [20.55, 35.2],
            [20.8, 34.4],
            [20.8, 30.8],
            [21.1, 30.1],
            [23.8, 29.8],
            [24.2, 29.2],
            [26.8, 29.2],
            [27.1, 28.8],
            [27.4, 27.6],
            [27.4, 22.6],
            [26.95, 21.9],
            [25.8, 21.9],
            [25.3, 21.2],
            [25.3, 0.],
        ],
    );
    turn(
        enamel,
        &[
            [-17.3, 32.4],
            [-17.3, 34.],
            [-16.4, 35.8],
            [-14., 37.1],
            [-10., 37.8],
            [1.1, 37.8],
            [3.6, 37.2],
            [6.9, 35.7],
            [6.9, 32.4],
            [-17.3, 32.4],
        ],
    );
    turn(
        enamel,
        &[
            [21.34, 29.6],
            [21.45, 30.35],
            [23.42, 30.35],
            [24., 29.75],
            [24., 29.25],
            [21.9, 29.25],
            [21.34, 29.6],
        ],
    );
    inset(metal, enamel);
}

fn inset(metal: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    turn(
        metal,
        &[
            [25., 0.],
            [25., 20.7],
            [26.6, 20.7],
            [27.7, 20.2],
            [28.9, 18.4],
            [30., 17.75],
            [34.2, 17.75],
            [35.5, 17.3],
            [36.6, 16.7],
            [37., 15.2],
            [37., 14.45],
            [36.7, 13.94],
            [35.6, 13.94],
            [35.6, 0.],
        ],
    );
    turn(
        enamel,
        &[
            [25.2, 19.86],
            [25.2, 22.2],
            [27.47, 22.28],
            [27.81, 21.9],
            [27.81, 19.86],
            [25.2, 19.86],
        ],
    );
    face(metal, enamel);
}

fn face(metal: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    turn(
        enamel,
        &[
            [35.4, 0.],
            [35.4, 13.9],
            [37.4, 13.9],
            [38.1, 13.6],
            [38.55, 12.3],
            [38.9, 10.1],
            [39.1, 6.4],
            [39.17, 0.],
        ],
    );
    let aft = -axle();
    let horizontal = Vec3::X;
    let up = aft.cross(horizontal);
    let (s, c) = 0.147_f32.sin_cos();
    let direction = horizontal * c + up * s;
    let centre = hub() + aft * 0.03891 - up * 0.0013;
    metal.casting(
        centre,
        direction * 0.01224,
        aft.cross(direction) * 0.00185,
        aft * 0.00086,
        0.00148,
    );
    for i in 0..4 {
        let (sin, cos) = (i as f32 * FRAC_PI_2 + 0.053).sin_cos();
        let pad = hub() + aft * 0.02739 + (horizontal * cos + up * sin) * 0.02454;
        metal.screw(pad, aft, 0.00213, 0.31 + i as f32 * 0.91);
    }
}

// The shoulder remains on the pitching arm. Roll the stepped boss
// about a cylindrical recess with a short axial gap at the lands.
pub(super) fn spindle(metal: &mut MeshBuilder) {
    metal.revolve(
        hub(),
        axle(),
        &[
            [0.0138, 0.],
            [0.0138, 0.0121],
            [0.0146, 0.0129],
            [0.0278, 0.0129],
            [0.0278, 0.0285],
            [0.02845, 0.0294],
            [0.030, 0.02985],
            [0.0401, 0.02985],
            [0.0415, 0.029],
            [0.0427, 0.027],
            [0.056, 0.027],
            [0.056, 0.],
        ],
        64,
    );
}
