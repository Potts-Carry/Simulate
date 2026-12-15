//! Faceplates inside the two drum instruments. The centre of each case
//! is the origin of the dimensions below, in millimetres. Apertures come
//! from the rectified board of 43-2285. Relief and finishes are estimates.

use glam::{DMat4, Vec3};

use super::{Opening, ring};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

const N: Vec3 = Vec3::NEG_Y;
const MM: f32 = 0.001;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;

#[derive(Default)]
struct Trim {
    enamel: MeshBuilder,
    bright: MeshBuilder,
    recess: MeshBuilder,
    amber: MeshBuilder,
    ivory: MeshBuilder,
}

pub(super) fn drums(frame: DMat4, openings: &[Opening]) -> Vec<P38MeshPrim> {
    let mut trim = Trim::default();
    for o in openings {
        match o.slot.as_str() {
            "directional_gyro" => {
                throat(&mut trim, o, 26.9, 19.65, 0.4);
                gyro(&mut trim, o);
            }
            "magnetic_compass" => {
                throat(&mut trim, o, 23.3, 10.7, 1.8);
                compass(&mut trim, o);
            }
            _ => {}
        }
    }
    [
        ("Seats", mat([0.036, 0.039, 0.042], 0.36, 0.45), trim.enamel),
        ("Edges", mat([0.38, 0.38, 0.36], 0.82, 0.29), trim.bright),
        (
            "Returns",
            mat([0.007, 0.008, 0.008], 0.18, 0.59),
            trim.recess,
        ),
        (
            "Compensator",
            mat([0.29, 0.157, 0.054], 0.35, 0.22),
            trim.amber,
        ),
        ("Index", mat([0.72, 0.62, 0.42], 0.02, 0.58), trim.ivory),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        let mut p = part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Drums/{name}"),
            P38PartRole::CabinInterior,
            material,
            frame,
            mesh,
        );
        p.double_sided = true;
        p
    })
    .collect()
}

// Match directions across both contours so the web stays flat even at
// the rounded corners. A single solid casting would blank the moving card.
fn throat(t: &mut Trim, o: &Opening, a: f32, b: f32, z: f32) {
    let aperture = |depth: f32, offset: f32| {
        let c = o.at(depth * MM) + Z * (z * MM);
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| {
                let d = (v.x / (a + offset)).powi(6) + (v.z / (b + offset)).powi(6);
                c + v * (MM / d.powf(1. / 6.))
            })
            .collect()
    };
    let inner = Inside::Point(o.at(-0.12));
    t.enamel.loft_open(
        &[
            ring(o.at(-0.0013), o.dial_radius()),
            ring(o.at(-0.0009), o.dial_radius() - 0.0008),
            aperture(-0.9, 1.3),
            aperture(-0.65, 0.8),
            aperture(-0.62, 0.39),
        ],
        inner,
    );
    t.recess.loft_open(
        &[
            aperture(-0.62, 0.39),
            aperture(-1.12, 0.),
            aperture(-3.97, 0.1),
        ],
        inner,
    );
}

fn gyro(t: &mut Trim, o: &Opening) {
    let p = |x: f32, z: f32, d: f32| o.at(d * MM) + (X * x + Z * z) * MM;
    // Bridge, raised circular blank and paired screws above the drum.
    let top = p(0., 32., -0.9);
    t.recess.revolve(
        top,
        N,
        &[
            [0., 0.0068],
            [0.001, 0.0067],
            [0.00135, 0.0062],
            [0.00135, 0.0057],
            [0., 0.0051],
        ],
        36,
    );
    t.enamel.tube(top, top + N * 0.00065, 0.0052, 0.0052, 32);
    t.bright.casting(
        p(0., 21.1, -0.16),
        X * 0.023,
        Z * 0.00097,
        N * 0.00062,
        0.00048,
    );
    for s in [-1., 1.] {
        for (x, z) in [(15.6, 29.1), (13.3, 23.9)] {
            t.bright.screw(
                p(x * s, z, -0.84),
                N,
                if z > 28. { 0.0025 } else { 0.00115 },
                s * 0.67,
            );
        }
        for z in [-10.9, 13.2] {
            t.recess.screw(p(s * 34.2, z, -0.83), N, 0.0021, s * z);
        }
    }
    // The lower data plate ends in an arc following the cast case.
    let arc = |d, radius: f32| {
        (0..=32)
            .map(|i| {
                let x = (i as f32 - 16.) * 1.19;
                p(x, -(radius * radius - x * x).sqrt(), d)
            })
            .collect()
    };
    let upper = |d| {
        (0..=32)
            .map(|i| p((i as f32 - 16.) * 1.19, -20.7, d))
            .collect()
    };
    let inner = Inside::Point(o.at(-0.06));
    t.enamel.loft_open(
        &[upper(-0.88), upper(0.), arc(0., 38.1), arc(-0.88, 38.1)],
        inner,
    );
    t.bright
        .loft_open(&[arc(0., 37.2), arc(0.24, 37.7), arc(0., 38.4)], inner);
    for side in [-1., 1.] {
        t.bright.tube(
            p(side * 19., -20.7, 0.),
            p(side * 19., -33., 0.),
            0.0004,
            0.0004,
            8,
        );
        t.recess
            .screw(p(side * 15.3, -27., 0.), N, 0.0024, side * 0.85);
    }
}

fn compass(t: &mut Trim, o: &Opening) {
    let p = |x: f32, z: f32, d: f32| o.at(d * MM) + (X * x + Z * z) * MM;
    for s in [-1., 1.] {
        t.bright.screw(p(s * 16., 24., -0.84), N, 0.00245, s * 0.46);
    }
    t.enamel.casting(
        p(0., 16.4, -0.21),
        X * 0.0228,
        Z * 0.0036,
        N * 0.00091,
        0.0012,
    );
    t.bright.casting(
        p(0., 19.4, 0.35),
        X * 0.023,
        Z * 0.00072,
        N * 0.00074,
        0.00038,
    );
    // The narrow lower window has a bowed sill and a stationary triangular
    // index. Keep the separate recess well clear of the heading card.
    let rail = |w: f32, z, d, bow| {
        (0..=40)
            .map(|i| {
                let u = (i as f32 - 20.) * 0.05;
                p(w * u, z + u * u * bow, d)
            })
            .collect()
    };
    let inner = Inside::Point(o.at(-0.1));
    t.recess.loft_open(
        &[
            rail(19., -12.8, -0.75, 0.3),
            rail(22., -15.2, -0.53, 0.5),
            rail(22., -25.7, -0.53, 2.8),
            rail(18., -28.1, -0.75, 2.5),
        ],
        inner,
    );
    t.amber.loft_open(
        &[
            rail(17.5, -15.4, -0.46, 0.2),
            rail(20.8, -17., 0.13, 0.7),
            rail(21.3, -22., 0.29, 1.9),
            rail(20.2, -25.3, -0.45, 2.5),
        ],
        inner,
    );
    t.bright.loft_open(
        &[
            rail(20.7, -24.7, 0.04, 2.5),
            rail(20., -26., 0.36, 2.55),
            rail(18., -26.8, -0.4, 2.5),
        ],
        inner,
    );
    t.ivory.polygon(
        &[p(-3.4, -32.7, 0.), p(0., -27.6, 0.), p(3.4, -32.7, 0.)],
        N,
    );
}
