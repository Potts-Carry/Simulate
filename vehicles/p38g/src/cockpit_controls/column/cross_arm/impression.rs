//! Shallow lettering in the crossarm casting. Only fragments of the
//! ridges are legible. The USAF left view gives the three baselines
//! and their lengths. The stroke sections and draft are estimates.

use super::{Inside, MeshBuilder, Pressing};
use glam::Vec2;

// Samples along the high spots, in tenths of a millimetre from the
// upper left of the impression. Interruptions represent missing relief.
type Ridge = &'static [[u16; 2]];
const TOP: &[Ridge] = &[
    &[[4, 31], [13, 20], [11, 8]],
    &[[6, 38], [21, 37]],
    &[[43, 5], [39, 18], [38, 34]],
    &[[65, 9], [77, 6], [85, 14], [75, 22]],
    &[[86, 26], [80, 37], [71, 36]],
    &[[104, 5], [119, 8], [124, 18], [114, 24]],
    &[[121, 32], [118, 40], [105, 41]],
    &[[140, 10], [151, 5], [164, 9], [166, 19], [155, 23]],
    &[[165, 29], [162, 37], [152, 41], [143, 37]],
    &[[183, 6], [197, 6], [206, 14]],
    &[[197, 23], [204, 31], [198, 40], [187, 36]],
    &[[213, 6], [244, 7], [232, 18], [224, 38]],
    &[[273, 37], [273, 6], [265, 10], [252, 30], [282, 30]],
    &[
        [316, 6],
        [291, 6],
        [291, 19],
        [306, 18],
        [315, 24],
        [313, 35],
        [302, 41],
        [290, 37],
    ],
    &[[325, 24], [344, 24]],
    &[[364, 12], [372, 6], [370, 26]],
    &[[365, 41], [374, 39]],
];

const MIDDLE: &[Ridge] = &[
    &[[3, 19], [13, 6], [17, 25]],
    &[[28, 31], [36, 14], [47, 8]],
    &[[53, 37], [67, 35], [75, 11]],
    &[[98, 6], [87, 18], [86, 39]],
    &[[101, 22], [107, 33]],
    &[[122, 9], [128, 19], [121, 38]],
    &[[135, 17], [146, 3], [154, 16]],
    &[[148, 33], [159, 36], [171, 34]],
    &[[194, 6], [180, 8], [184, 17], [194, 24]],
    &[[206, 11], [227, 8], [231, 17]],
    &[[222, 23], [229, 36], [203, 37]],
    &[[239, 36], [249, 8], [268, 10], [275, 24]],
    &[[267, 25], [249, 22]],
    &[[271, 31], [278, 38]],
];

const LOWER: &[Ridge] = &[
    &[[3, 22], [10, 6], [12, 16]],
    &[[7, 35], [23, 36]],
    &[[38, 37], [48, 6]],
    &[[53, 10], [61, 21]],
    &[[74, 37], [81, 25], [77, 9]],
    &[[115, 11], [104, 5], [90, 12], [89, 30], [98, 39], [113, 37]],
    &[[120, 25], [107, 27]],
    &[
        [145, 7],
        [131, 8],
        [129, 20],
        [144, 19],
        [151, 29],
        [141, 39],
        [128, 35],
    ],
    &[
        [163, 36],
        [175, 38],
        [184, 24],
        [183, 10],
        [172, 5],
        [162, 10],
        [162, 21],
        [172, 25],
        [182, 22],
    ],
    &[[201, 11], [214, 6], [226, 14]],
    &[[225, 32], [212, 39], [201, 34]],
];

fn stroke(p: Vec2, segment: &[[u16; 2]; 2]) -> f32 {
    let [a, b] = segment.map(|[x, y]| Vec2::new(f32::from(x), f32::from(y)) * 0.1);
    let v = b - a;
    let t = ((p - a).dot(v) / v.length_squared()).clamp(0., 1.);
    p.distance_squared(a + v * t)
}

fn relief(x: f32, y: f32) -> f32 {
    let mut h: f32 = -0.24;
    for (start, top, ridges) in [(0., 0., TOP), (0.7, 6.35, MIDDLE), (1.6, 12.7, LOWER)] {
        let v = y - top;
        if !(-1.2..5.2).contains(&v) {
            continue;
        }
        let p = Vec2::new(x - start, v);
        let d2 = ridges
            .iter()
            .flat_map(|r| r.array_windows::<2>())
            .map(|seg| stroke(p, seg))
            .fold(f32::INFINITY, f32::min);
        let peak = 0.84 + 0.065 * (x * 1.52 + y * 2.33).sin();
        h = h.max(-0.24 + peak * (-d2 / 0.43).exp());
    }
    h
}

// A continuous rolled section keeps the intersections between strokes
// closed. Put the return inside the parent casting.
pub(super) fn emboss(plate: &Pressing, mesh: &mut MeshBuilder) {
    let at = |x: f32, y: f32, h: f32| {
        plate.at(
            (114.3 + x) * 0.001,
            (44. - y - x * 0.062) * 0.001,
            h * 0.001,
        )
    };
    let mut rows = Vec::with_capacity(55);
    for i in 0..=54 {
        let y = 18.4 - i as f32 * 0.37;
        let mut section = Vec::with_capacity(113);
        for j in 0..=110 {
            let x = -1.5 + j as f32 * 0.37;
            section.push(at(x, y, relief(x, y)));
        }
        section.push(at(39.2, y, -1.22));
        section.push(at(-1.5, y, -1.22));
        rows.push(section);
    }
    mesh.loft(&rows, false, Inside::Winding);
    for (section, y, n) in [
        (rows.first(), 18.4, -plate.up),
        (rows.last(), 18.4 - 54. * 0.37, plate.up),
    ] {
        if let Some(section) = section {
            mesh.cast_face(section, at(18.85, y, -0.73), n);
        }
    }
}
