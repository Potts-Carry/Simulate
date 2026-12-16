//! Faceplates and curved glass of the two inclinometers. The centre of each case
//! is the origin of the dimensions below, in millimetres. Apertures come
//! from the rectified board of 43-2285. Relief and finishes are estimates.

use glam::{DMat4, Vec3};

use super::{COVER_GLASS, Opening, ring};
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
    glass: MeshBuilder,
    ivory: MeshBuilder,
}

pub(super) fn drums(frame: DMat4, openings: &[Opening]) -> Vec<P38MeshPrim> {
    let mut trim = Trim::default();
    for o in openings {
        if o.slot == "directional_gyro" {
            throat(&mut trim, o);
            gyro(&mut trim, o);
        } else if o.slot == "turn_and_bank" {
            turn(&mut trim, o);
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
        ("BallCoverGlass", COVER_GLASS, trim.glass),
        ("Index", mat([0.72, 0.62, 0.42], 0.02, 0.58), trim.ivory),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        let mut p = part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Drums/{name}"),
            if name == "BallCoverGlass" {
                P38PartRole::CabinGlass
            } else {
                P38PartRole::CabinInterior
            },
            material,
            frame,
            mesh,
        );
        p.double_sided = true;
        p
    })
    .collect()
}

// Form one continuous web between the openings. The inclinometer is in
// the shallow space in front of the backing but behind the rolled lip.
fn throat(t: &mut Trim, o: &Opening) {
    let centre = o.at(-0.00089);
    let outer = ring(centre, o.dial_radius());
    let mut vertices: Vec<_> = outer.iter().copied().take(64).collect();
    let mut holes = vec![];
    for lower in [false, true] {
        let aperture = |depth: f32, offset: f32| {
            ring(Vec3::ZERO, 1.)
                .into_iter()
                .map(|v| {
                    let (a, b, z) = if lower {
                        (21.4, 5.55, -20.2)
                    } else {
                        (23.3, 10.7, 1.8)
                    };
                    let d = (v.x / (a + offset)).powi(6) + (v.z / (b + offset)).powi(6);
                    let q = v * (1. / d.powf(1. / 6.));
                    let bow = if lower {
                        54.825 - (54.825_f32.powi(2) - q.x * q.x).sqrt()
                    } else {
                        0.
                    };
                    o.at(depth * MM) + (q + Z * (z + bow)) * MM
                })
                .collect::<Vec<_>>()
        };
        let mouth = aperture(-0.89, 1.05);
        holes.push(vertices.len());
        vertices.extend(mouth.iter().take(64).copied());
        let top = aperture(-0.44, 0.37);
        let inside = Inside::Point(o.at(-0.1));
        t.enamel
            .loft_open(&[mouth, aperture(-0.57, 0.76), top.clone()], inside);
        let back = if lower { -2.57 } else { -3.97 };
        t.recess
            .loft_open(&[top, aperture(-1., 0.), aperture(back, 0.07)], inside);
    }
    face(&mut t.enamel, vertices, &holes);
}

fn face(mesh: &mut MeshBuilder, vertices: Vec<Vec3>, holes: &[usize]) {
    let mut indices = Vec::new();
    let input = vertices.iter().map(|v| [f64::from(v.x), f64::from(v.z)]);
    earcut::Earcut::new().earcut(input, holes, &mut indices);
    for &[i, j, k] in indices.as_chunks::<3>().0 {
        if let (Some(&a), Some(&b), Some(&c)) = (vertices.get(i), vertices.get(j), vertices.get(k))
        {
            mesh.polygon(&[a, b, c], N);
        }
    }
}

fn gyro(t: &mut Trim, o: &Opening) {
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
    // The upper port belongs to the lamp, the lower port to the
    // indicator ball. The pilot-side glass over the latter is convex.
    let socket = p(0., 29., -0.89);
    t.bright.revolve(
        socket,
        N,
        &[
            [0., 0.0046],
            [0.0008, 0.0043],
            [0.001, 0.0035],
            [0.001, 0.0021],
            [0., 0.00198],
        ],
        32,
    );
    t.recess
        .tube(socket, socket + N * 0.0004, 0.00205, 0.002, 24);
    let rows = (0..=14)
        .map(|i| {
            let angle = (i as f32 - 7.) * 0.194;
            (0..=44)
                .map(|j| {
                    let x = (j as f32 - 22.) * 1.015;
                    let bow = 54.825 - (54.825_f32.powi(2) - x * x).sqrt();
                    p(
                        x,
                        -20.2 + 5.68 * angle.sin() + bow,
                        -2.45 + 2.53 * angle.cos(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    t.glass.loft_open(&rows, Inside::Point(o.at(-0.1)));
    if let Some(rail) = rows.first() {
        t.bright.conduit(rail, 0.00027, 8);
    }
    t.ivory.polygon(
        &[p(-3.4, -32.7, 0.), p(0., -27.6, 0.), p(3.4, -32.7, 0.)],
        N,
    );
}

pub(super) fn heading_knob(black: &mut MeshBuilder, metal: &mut MeshBuilder, o: &Opening) {
    // The protruding boss and shoulder below the round face are visible
    // even between the two arms of the wheel in the wing plates.
    let at = o.at(0.) - Z * 0.0515;
    let turned = |mesh: &mut MeshBuilder, row: &[[f32; 2]]| {
        let profile = row
            .iter()
            .map(|&[d, r]| [d * MM, r * MM])
            .collect::<Vec<_>>();
        mesh.revolve(at, N, &profile, 48);
    };
    turned(
        metal,
        &[
            [0., 0.],
            [0., 6.8],
            [1., 7.03],
            [2., 6.7],
            [3., 6.1],
            [3.3, 4.7],
            [6., 4.7],
            [6., 0.],
        ],
    );
    turned(
        black,
        &[
            [5., 0.],
            [5., 5.1],
            [6., 7.65],
            [7.6, 7.65],
            [7.95, 7.3],
            [7.95, 5.7],
            [11., 5.7],
            [11., 8.8],
            [12.1, 9.56],
            [12.1, 0.],
        ],
    );
    super::fittings::knurl(black, at + N * 0.012, 9.58, 0.612, 48, 12);
    turned(
        metal,
        &[
            [26.51, 9.47],
            [26.86, 9.79],
            [27.36, 9.69],
            [27.7, 9.16],
            [27.7, 8.74],
            [26.51, 8.74],
            [26.51, 9.47],
        ],
    );
    turned(
        black,
        &[
            [26.55, 0.],
            [26.55, 8.84],
            [27.59, 8.84],
            [28.13, 8.2],
            [28.76, 6.3],
            [28.76, 3.3],
            [28.41, 2.8],
            [28.27, 0.],
        ],
    );
}

// The ball runs below a convex clear cover. Sweep the aperture around
// the same centre as the ball so its edges remain parallel in projection.
fn turn(t: &mut Trim, o: &Opening) {
    let r = o.dial_radius();
    let c = o.at(-0.004);
    let p = |x: f32, z: f32, d: f32| {
        let lift = 2. - (4. - x * x).sqrt();
        c + r * (X * x + Z * (z - 0.227 + lift)) + d * MM * N
    };
    let frame = |d: f32, pad: f32| {
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| {
                let k = (v.x.powi(12) + v.z.powi(12)).powf(-1. / 12.);
                p((0.819 + pad) * v.x * k, (0.177 + pad) * v.z * k, d)
            })
            .collect::<Vec<_>>()
    };
    let inside = Inside::Point(o.at(-0.1));
    mask(t, o, frame(0.58, -0.002));
    let inner = frame(2.29, 0.);
    let bead = frame(2.82, 0.015);
    let rolled = frame(2.64, 0.063);
    t.recess
        .loft_open(&[frame(0.58, -0.002), inner.clone()], inside);
    t.enamel.loft_open(
        &[
            inner,
            bead.clone(),
            frame(2.91, 0.028),
            rolled,
            frame(1., 0.074),
        ],
        inside,
    );
    t.bright.conduit(&bead, 0.00013, 6);
    for sign in [-1., 1.] {
        t.enamel.casting(
            p(sign * 0.881, 0., 1.78),
            X * 0.00207,
            Z * 0.0047,
            N * 0.0014,
            0.00063,
        );
        t.bright
            .screw(p(sign * 0.897, 0., 3.13), N, 0.00154, sign * 0.84);
    }
    let rows = (0..=20)
        .map(|i| {
            let a = (i as f32 - 10.) * 0.142;
            (0..=50)
                .map(|j| {
                    let x = (j as f32 - 25.) * 0.0332;
                    p(x, 0.184 * a.sin(), 1.18 + 1.91 * a.cos())
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    t.glass.loft_open(&rows, inside);
}

// Punch a single slot in the dark mask. The luminous liquid sits on a
// recessed backing so that the ball can travel behind the dial plane.
fn mask(t: &mut Trim, o: &Opening, aperture: Vec<Vec3>) {
    let centre = o.at(-0.00342);
    let r = o.dial_radius();
    let flank = |i: i32| {
        let sign = if i <= 24 { 1. } else { -1. };
        let j = if i <= 24 { i } else { 49 - i };
        let z = -0.503 + 0.654 * j as f32 / 24.;
        centre + r * (X * (sign * (1. - z * z).sqrt()) + Z * z)
    };
    let mut vertices: Vec<_> = (0..50).map(flank).collect();
    let holes = [vertices.len()];
    vertices.extend(aperture.iter().take(64).copied());
    face(&mut t.recess, vertices, &holes);
}
