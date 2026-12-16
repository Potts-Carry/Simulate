//! Face furniture and pressure-setting knob of the sensitive altimeter.
//! The 43-2285 board constrains the projecting end of the knob. Its
//! depth and the details behind the split rim are estimates.

use std::f32::consts::{PI, TAU};

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, FACE_RECESS_M, Opening};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

const OUT: Vec3 = Vec3::NEG_Y;

pub(super) fn fittings(frame: DMat4, o: &Opening) -> [P38MeshPrim; 2] {
    let mut black = MeshBuilder::new();
    let mut edge = MeshBuilder::new();
    let c = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
    recess(&mut black, c);
    for (x, angle) in [(-0.00955, 1.405), (0.00955, 0.368)] {
        head(&mut black, c + Vec3::X * x, angle);
    }
    knob(
        &mut black,
        &mut edge,
        o.at(0.) - Vec3::new(0.03134, 0., 0.02848),
    );
    let piece = |name: &str, finish, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Altimeter/{name}"),
            P38PartRole::CabinInterior,
            finish,
            frame,
            mesh,
        )
    };
    [
        piece("Enamel", mat([0.011, 0.011, 0.012], 0.3, 0.374), black),
        piece("Ferrule", mat([0.275, 0.26, 0.226], 0.77, 0.266), edge),
    ]
}

// A dark well backs the aperture when there is no pressure reading.
// The rim sits inside the window and below the lowest hand carrier.
fn recess(mesh: &mut MeshBuilder, c: Vec3) {
    mesh.revolve(
        c,
        OUT,
        &[
            [-0.00126, 0.03015],
            [-0.00105, 0.03015],
            [-0.00105, 0.01846],
            [-0.00126, 0.01846],
            [-0.00126, 0.03015],
        ],
        72,
    );
    mesh.revolve(
        c,
        OUT,
        &[
            [0., 0.01989],
            [0.00013, 0.01972],
            [0.00016, 0.01908],
            [0., 0.01889],
            [0., 0.01989],
        ],
        80,
    );
}

// The heads are nearly flush. A full-height panel screw would cross
// both the ten-thousands hand and its counterweight.
fn head(mesh: &mut MeshBuilder, centre: Vec3, angle: f32) {
    let (s, c) = angle.sin_cos();
    let u = Vec3::new(c, 0., s);
    let v = OUT.cross(u);
    mesh.revolve(
        centre,
        OUT,
        &[[0., 0.], [0., 0.00146], [0.00017, 0.00151], [0.00017, 0.]],
        12,
    );
    for sign in [-1., 1.] {
        let row = |z: f32, radius: f32| {
            (0..=6)
                .map(|i| {
                    let step = (0.000168 / radius).asin();
                    let (s, c) = (step + (PI - 2. * step) * i as f32 / 6.).sin_cos();
                    centre + OUT * z + (u * c + v * s * sign) * radius
                })
                .collect()
        };
        mesh.loft(
            &[row(0.00017, 0.00149), row(0.000366, 0.00121)],
            true,
            Inside::Axis,
        );
    }
}

fn knob(black: &mut MeshBuilder, edge: &mut MeshBuilder, p: Vec3) {
    black.revolve(
        p,
        OUT,
        &[
            [0.00394, 0.],
            [0.00394, 0.0068],
            [0.00435, 0.00686],
            [0.00521, 0.00652],
            [0.00598, 0.0037],
            [0.00614, 0.0029],
            [0.00791, 0.0029],
            [0.00791, 0.00568],
            [0.00847, 0.00564],
            [0.01312, 0.00564],
            [0.01312, 0.00499],
            [0.01372, 0.00499],
            [0.01381, 0.00464],
            [0.01381, 0.],
        ],
        40,
    );
    let flutes = |d: f32, r: f32, height: f32| {
        (0..64)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 64.).sin_cos();
                p + OUT * d + Vec3::new(c, 0., s) * if i % 2 == 0 { r } else { r + height }
            })
            .collect()
    };
    black.loft(
        &[
            flutes(0.00847, 0.00606, 0.),
            flutes(0.009, 0.00606, 0.0004),
            flutes(0.01274, 0.00606, 0.0004),
            flutes(0.01312, 0.00606, 0.),
            flutes(0.01312, 0.005614, 0.),
            flutes(0.00847, 0.005614, 0.),
            flutes(0.00847, 0.00606, 0.),
        ],
        false,
        Inside::Winding,
    );
    edge.revolve(
        p,
        OUT,
        &[
            [0.01312, 0.00605],
            [0.0135, 0.00617],
            [0.01397, 0.00581],
            [0.01401, 0.00521],
            [0.0137, 0.00499],
            [0.01312, 0.00499],
            [0.01312, 0.00605],
        ],
        40,
    );
}
