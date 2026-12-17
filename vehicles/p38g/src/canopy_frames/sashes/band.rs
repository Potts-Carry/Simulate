//! Upper channel on a winding side light. Z-4972 and the opposite
//! exposure give the two lips independently. The inside spans about
//! 55 mm in both. The stencil and the line of screws are on the short
//! outer flange, as in the Freeman collection at the American Air Museum:
//! <https://assets.americanairmuseum.com/s3fs-public/freeman/media-376979.jpg>.

use super::{Inside, MeshBuilder, SASH_EDGE, Vec3, bow_section, stations};
use glam::Vec2;

// Millimetres down the glass and normal to it, positive outboard.
// The angular extent varies over the taper even for a constant-width strip.
fn section(y: f32, side: f32, h: f32, offset: f32) -> Vec3 {
    let edge = |t| bow_section(y, side * (SASH_EDGE + t));
    let angle = 0.06;
    let width = (edge(angle).0 - edge(0.).0).length();
    let (p, _, n) = edge(angle * (h * 0.001 / width));
    p - n * (offset * 0.001)
}

// The skin and glazing span chords between stations. Follow those
// chords also between the surveyed rings, including beneath each letter.
fn point(y: f32, side: f32, h: f32, offset: f32) -> Vec3 {
    let mut prev = None;
    for end in stations() {
        if let Some(start) = prev
            && y >= end
        {
            let t = (y - start) / (end - start);
            return section(start, side, h, offset).lerp(section(end, side, h, offset), t);
        }
        prev = Some(end);
    }
    section(y, side, h, offset)
}

fn strip(mesh: &mut MeshBuilder, side: f32, path: &[[f32; 2]]) {
    let rims: Vec<_> = stations()
        .map(|y| path.iter().map(|&[h, d]| section(y, side, h, d)).collect())
        .collect();
    mesh.folded_channel(&rims);
}

pub(super) fn form(
    side: f32,
    cap: &mut MeshBuilder,
    bright: &mut MeshBuilder,
    liner: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
) {
    // Each leg returns against the pane. The rolled top bridges
    // the two, inside the clearance to the closed hatch.
    strip(
        bright,
        side,
        &[
            [2.6, -2.2],
            [1.2, -2.2],
            [0.2, -1.8],
            [-0.3, -1.1],
            [-0.4, 0.8],
            [0., 1.65],
            [0.8, 2.0],
            [2.3, 2.0],
            [2.7, 1.65],
            [2.7, -1.8],
        ],
    );
    strip(
        liner,
        side,
        &[
            [1.9, -1.9],
            [2.7, -2.38],
            [8., -2.43],
            [27., -2.4],
            [53.9, -2.4],
            [54.9, -2.15],
            [55., -1.44],
            [54.2, -1.15],
            [27., -1.15],
            [3., -1.15],
        ],
    );
    strip(
        cap,
        side,
        &[
            [1.7, 1.1],
            [2.2, 1.47],
            [3.3, 1.5],
            [21., 1.5],
            [38.5, 1.5],
            [40., 1.3],
            [41., 0.87],
            [40.9, 0.14],
            [21., 0.14],
            [2., 0.14],
        ],
    );
    strip(
        hardware,
        side,
        &[
            [39., 0.2],
            [39.4, 1.2],
            [40.5, 1.73],
            [41.8, 1.42],
            [42.3, 0.64],
            [42., 0.14],
        ],
    );
    fasteners(hardware, side);
}

fn fasteners(mesh: &mut MeshBuilder, side: f32) {
    // The four visible intervals on the rectified outer flange
    // are consistent with a 1¾ inch pitch. End counts are inferred.
    for i in -8..=7 {
        let y = side * (0.015 + i as f32 * 0.04445);
        if !(-0.340..0.316).contains(&y) {
            continue;
        }
        let p = point(y, side, 31.5, 1.41);
        let normal = (point(y, side, 31.5, 2.41) - p).normalize_or(Vec3::X * side);
        mesh.revolve(
            p,
            normal,
            &[
                [-0.0005, 0.0026],
                [-0.0005, 0.0051],
                [0.0003, 0.0051],
                [0.00056, 0.00445],
                [0.00055, 0.0034],
                [0.00028, 0.0026],
                [-0.0005, 0.0026],
            ],
            18,
        );
        mesh.screw(p, normal, 0.0031, 176. * y);
    }
}

// The wider leg presents its bedding to the outside through the
// glass. Z-4972 shows a narrow dark line below the legible warning.
pub(super) fn bedding(side: f32) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    strip(
        &mut mesh,
        side,
        &[
            [2.5, -1.31],
            [29., -1.31],
            [53.9, -1.31],
            [54.5, -1.01],
            [54.2, -0.47],
            [52., -0.35],
            [29., -0.25],
            [2.5, -0.25],
        ],
    );
    mesh
}

// The paint field stops short of the tracks. Its end margins are
// visible from outside the aircraft with the windows wound up.
pub(super) fn field(side: f32) -> MeshBuilder {
    let path = [
        [3., 1.43],
        [3., 1.64],
        [20., 1.64],
        [38.5, 1.64],
        [38.5, 1.43],
        [20., 1.43],
    ];
    let rims: Vec<_> = std::iter::once(0.252)
        .chain(stations().filter(|y| *y < 0.252 && *y > -0.265))
        .chain(std::iter::once(-0.265))
        .map(|y| path.map(|[h, d]| point(y, side, h, d)).to_vec())
        .collect();
    let mut mesh = MeshBuilder::new();
    mesh.folded_channel(&rims);
    mesh
}

// The two words have different spacing on the port and starboard panes.
pub(super) fn stencil(mesh: &mut MeshBuilder, side: f32) {
    let p = |x, y| Vec2::new(x, y);
    let line = |a, b, c, d| [p(a, b), p(c, d)];
    let letters: [&[[Vec2; 2]]; 6] = [
        &[
            line(-1., 1., -1., -1.),
            line(-1., -1., 1., 1.),
            line(1., 1., 1., -1.),
        ],
        &[
            line(-1., 1., -1., -1.),
            line(-1., -1., 1., -1.),
            line(1., -1., 1., 1.),
            line(1., 1., -1., 1.),
        ],
        &[
            line(1., -0.72, 1., -1.),
            line(1., -1., -1., -1.),
            line(-1., -1., -1., 0.),
            line(-1., 0., 1., 0.),
            line(1., 0., 1., 1.),
            line(1., 1., -1., 1.),
            line(-1., 1., -1., 0.72),
        ],
        &[line(-1., -1., 1., -1.), line(0., -1., 0., 1.)],
        &[
            line(1., -1., -1., -1.),
            line(-1., -1., -1., 1.),
            line(-1., 1., 1., 1.),
            line(-1., 0., 0.65, 0.),
        ],
        &[
            line(-1., 1., -1., -1.),
            line(-1., -1., 1., -1.),
            line(1., -1., 1., 0.),
            line(1., 0., -1., 0.),
        ],
    ];
    let at = if side < 0. {
        [-128., -85., 46.8, 91., 135., 179.]
    } else {
        [-128., -85., 4.8, 49.3, 92.7, 136.2]
    };
    for (glyph, x) in letters.into_iter().zip(at) {
        for pair in glyph {
            let [a, b] = pair.map(|q| Vec2::new(x, 20.4) + q * Vec2::new(11.25, 11.3));
            stroke(mesh, side, a, b);
        }
    }
}

fn stroke(mesh: &mut MeshBuilder, side: f32, a: Vec2, b: Vec2) {
    let d = (b - a).normalize_or_zero();
    let u = d * 2.35;
    let v = u.perp();
    let rows: Vec<_> = (0..=4)
        .map(|i| {
            let q = (a - u).lerp(b + u, i as f32 * 0.25);
            [q + v, q - v]
                .map(|st| point(st.x * side * 0.001, side, st.y, 1.83))
                .to_vec()
        })
        .collect();
    mesh.loft_open(&rows, Inside::Point(Vec3::ZERO));
}
