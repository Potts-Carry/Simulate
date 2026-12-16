//! C-5 pattern flight indicator. The recovered panel shows the four
//! ears, lamp, lower stud and offset knob. The turned sections and
//! depth of the hardware are inferred from the freestanding instrument.

use super::Opening;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part};
use glam::{DMat4, Vec3};

const MM: f32 = 0.001;
const N: Vec3 = Vec3::NEG_Y;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;

#[derive(Default)]
struct Case {
    enamel: MeshBuilder,
    rubber: MeshBuilder,
    alloy: MeshBuilder,
    paint: MeshBuilder,
}

pub(super) fn fittings(frame: DMat4, o: &Opening) -> Vec<P38MeshPrim> {
    let mut case = Case::default();
    let centre = o.at(0.);
    mounts(&mut case, centre);
    knob(&mut case, centre + offset(52.2, -48.3, 0.));
    [
        (
            "Housing",
            mat([0.022, 0.023, 0.024], 0.35, 0.42),
            case.enamel,
        ),
        (
            "Knurl",
            mat([0.012, 0.013, 0.014], 0.025, 0.51),
            case.rubber,
        ),
        ("Rims", mat([0.33, 0.306, 0.269], 0.77, 0.31), case.alloy),
        ("Legend", mat([0.52, 0.384, 0.219], 0.05, 0.63), case.paint),
    ]
    .into_iter()
    .map(|(name, m, mesh)| {
        let mut prim = part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Horizon/{name}"),
            P38PartRole::CabinInterior,
            m,
            frame,
            mesh,
        );
        prim.double_sided = true;
        prim
    })
    .collect()
}

fn offset(x: f32, z: f32, d: f32) -> Vec3 {
    (X * x + Z * z + N * d) * MM
}

fn turned(mesh: &mut MeshBuilder, at: Vec3, mm: &[[f32; 2]]) {
    let profile = mm.iter().map(|q| q.map(|f| f * MM)).collect::<Vec<_>>();
    mesh.revolve(at, N, &profile, 56);
}

fn mounts(c: &mut Case, centre: Vec3) {
    for side in [-1., 1.] {
        for (x, z) in [(44.6, 0.), (31.5, 31.5), (31.5, -31.5)] {
            if side > 0. && z < 0. {
                continue;
            }
            c.enamel.screw(
                centre + offset(side * x, z, 3.98),
                N,
                0.00275,
                side * (x - z) * 0.087,
            );
        }
    }
    for z in [-45.6, 45.9] {
        let p = centre + offset(-0.5, z, 0.);
        turned(
            &mut c.enamel,
            p,
            &[
                [3.91, 4.29],
                [3.91, 5.79],
                [4.31, 6.06],
                [4.57, 6.06],
                [4.92, 5.25],
                [4.92, 4.27],
                [3.91, 4.29],
            ],
        );
        if z > 0. {
            turned(
                &mut c.alloy,
                p,
                &[
                    [4.6, 4.48],
                    [6., 4.58],
                    [7.7, 4.45],
                    [8.3, 3.71],
                    [8.3, 2.95],
                ],
            );
            c.rubber.screw(p + offset(0., 0., 7.98), N, 0.00298, 0.96);
        } else {
            turned(
                &mut c.rubber,
                p,
                &[
                    [4.7, 4.62],
                    [7.6, 4.69],
                    [7.94, 4.2],
                    [8.18, 2.9],
                    [8.28, 0.04],
                ],
            );
        }
    }
    // The mounting ears are outside the case bore.
    for x in [-43.3, 40.7] {
        for z in [-42.4, 42.4] {
            let p = centre + offset(x, z, 0.);
            let edge = super::ring(Vec3::ZERO, 1.)
                .into_iter()
                .map(|v| p + v * (0.00748 / (v.x.powi(8) + v.z.powi(8)).powf(0.125)))
                .collect::<Vec<_>>();
            let face = edge.iter().map(|v| *v + N * 0.00092).collect();
            c.enamel.loft_open(
                &[
                    edge,
                    face,
                    super::ring(p + N * 0.00092, 0.00521),
                    super::ring(p, 0.00519),
                ],
                Inside::Point(p + Z * 0.001 - N * 0.001),
            );
        }
    }
}

fn knob(c: &mut Case, p: Vec3) {
    // Leave a relief beneath the crescent over the corner fastener.
    let sector = |d: f32, r: f32| {
        (0..=42)
            .map(|i| {
                let (s, k) = (-1.68 + i as f32 * 0.043).sin_cos();
                p + offset(s * r, k * r, d)
            })
            .collect::<Vec<_>>()
    };
    c.enamel.loft_open(
        &[
            sector(3., 21.6),
            sector(5.6, 21.6),
            sector(6., 21.2),
            sector(6., 13.1),
            sector(5.7, 12.7),
            sector(3., 12.7),
        ],
        Inside::Point(p + Z * 0.005),
    );
    turned(
        &mut c.enamel,
        p,
        &[
            [0., 6.85],
            [2.6, 6.85],
            [3., 12.8],
            [6.3, 12.8],
            [6.9, 12.1],
            [6.9, 6.3],
        ],
    );
    turned(
        &mut c.alloy,
        p,
        &[[6.7, 6.8], [12., 6.8], [12.6, 7.1], [13., 9.2]],
    );
    turned(
        &mut c.rubber,
        p,
        &[
            [12.8, 8.9],
            [12.8, 13.45],
            [13.94, 14.84],
            [15.16, 15.18],
            [21.9, 15.18],
            [23.01, 14.57],
            [23.9, 12.96],
            [24., 11.5],
            [23.65, 10.7],
            [23.65, 0.05],
        ],
    );
    for i in 0..60 {
        let (s, k) = (std::f32::consts::TAU * i as f32 / 60.).sin_cos();
        let top = p + offset(s * 15.16, k * 15.16, 15.12);
        c.rubber.tube(top, top + N * 0.00685, 0.00039, 0.00039, 7);
    }
    knob_legend(c, p);
}

// All three lines turn with the spindle. The arrow stays on the fixed quadrant.
fn knob_legend(c: &mut Case, p: Vec3) {
    inscription(&mut c.paint, p + N * 0.02371, b"PULL", 0., 7.1, 0.47, 3.36);
    inscription(&mut c.paint, p + N * 0.02371, b"TO", 0., 0., 0., 3.36);
    inscription(
        &mut c.paint,
        p + N * 0.02371,
        b"TURN",
        std::f32::consts::PI,
        7.4,
        0.47,
        3.36,
    );
    inscription(
        &mut c.paint,
        p + N * 0.00606,
        b"CAGE",
        -0.84,
        17.3,
        0.224,
        3.81,
    );
    for k in 0..2 {
        let end = p + offset(-0.6, 17.3, 6.18);
        c.paint.tube(
            end,
            end + offset(-3.4, 1.9 * (2 * k - 1) as f32, 0.),
            0.00031,
            0.00028,
            8,
        );
    }
}

fn inscription(
    mesh: &mut MeshBuilder,
    p: Vec3,
    letters: &[u8],
    angle: f32,
    r: f32,
    step: f32,
    h: f32,
) {
    for (i, letter) in letters.iter().enumerate() {
        let j = i as f32 - 0.5 * (letters.len() as f32 - 1.);
        let (s, k) = (angle + j * step).sin_cos();
        let flip = if k < 0. { -1. } else { 1. };
        let right = X * k - Z * s;
        let up = X * s + Z * k;
        let a = p + MM * if r > 0. { up * r } else { X * (j * h) };
        let at = |x: u8| {
            let col = f32::from(x % 5) * 0.172 - 0.344;
            let row = 0.5 - f32::from(x / 5) * 0.25;
            a + (right * col + up * row) * MM * h * flip
        };
        let symbol = if flip > 0. {
            *letter
        } else {
            letters.iter().rev().nth(i).copied().unwrap_or(*letter)
        };
        for stroke in glyph(symbol).split(|v| *v == 255) {
            for pair in stroke.windows(2) {
                if let &[a, b] = pair {
                    let radius = h * MM * 0.059;
                    mesh.tube(at(a), at(b), radius, radius, 7);
                }
            }
        }
    }
}

// Five-by-five centre-line grid for the embossed caps.
fn glyph(letter: u8) -> &'static [u8] {
    match letter {
        b'P' => &[20, 0, 3, 9, 13, 10],
        b'U' => &[0, 15, 21, 23, 19, 4],
        b'L' => &[0, 20, 24],
        b'T' => &[0, 4, 255, 2, 22],
        b'O' => &[1, 3, 9, 19, 23, 21, 15, 5, 1],
        b'R' => &[20, 0, 3, 9, 13, 10, 255, 12, 24],
        b'N' => &[20, 0, 24, 4],
        b'C' => &[9, 3, 1, 5, 15, 21, 23, 19],
        b'A' => &[20, 2, 24, 255, 16, 18],
        b'G' => &[9, 3, 1, 5, 15, 21, 23, 19, 14, 12],
        b'E' => &[4, 0, 20, 24, 255, 10, 13],
        _ => &[],
    }
}
