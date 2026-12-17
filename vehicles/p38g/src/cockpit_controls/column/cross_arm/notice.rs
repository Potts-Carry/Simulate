//! Shoulder stencil, USAF 061019-F-1234P-004 (public domain).
//! The title resolves on the cylinder in both Z-4972 and Z-4986. The
//! other rows only resolve into strokes. Record their measured extents
//! across the arc so the casting can be read from either side without
//! guessing a transcription or projecting a photograph onto the arm.

use super::{Inside, MeshBuilder, Pressing, Vec3};
use crate::cockpit_placards::P38Placard;

pub(crate) const TITLE: &str = "ColumnNotice";
pub(super) const RADIUS: f32 = 0.0548;
pub(crate) const PRINT_RADIUS: f32 = 0.05516;

// Signed upper and lower ink limits in half millimetres. Each pair
// of samples spans one millimetre of arc on the developed surface.
struct Line {
    start_mm: f32,
    depth_mm: f32,
    upper: &'static [i8],
    lower: &'static [i8],
}

const LINES: [Line; 3] = [
    Line {
        start_mm: -77.,
        depth_mm: -56.4,
        upper: &[
            0, -6, -7, -7, -7, -4, -6, -7, -4, -3, -7, -7, -2, 0, 0, -6, -7, -4, -2, -7, -7, -6,
            -7, -7, -7, 0, -5, -7, -7, 0, 0, 0, -7, -6, -6, -4, 0, -4, -7, -6, 0, 0, 0, -5, -7, -5,
            -3, -6, -6, -5, -4, -6, -6, -7, -7, -7, -6, -7, -7, -7, -7, -7, -5, -6, -7, -7, -7, -7,
            -7, -7, -7, -7, 0,
        ],
        lower: &[
            0, 1, 3, 3, 2, 1, 4, 3, 1, 4, 4, 3, 3, 0, 0, 4, 4, 1, 3, 3, 0, 4, 4, 4, 2, 0, 1, 3, 0,
            0, 0, 0, 4, 4, 5, 2, 0, 3, 3, 1, 0, 0, 0, 5, 4, 1, 3, 3, 3, 2, 3, 4, 3, 4, 3, 2, 2, 3,
            3, 2, 0, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    },
    Line {
        start_mm: -73.,
        depth_mm: -47.8,
        upper: &[
            -7, -5, -6, -7, -7, -6, -4, -7, -7, -6, -7, -7, 0, 0, 0, -7, -7, -7, -7, -5, -6, -7,
            -6, -7, -6, -6, -7, -3, -7, -7, -5, -7, -7, -7, -7, 0, -7, -7, 0, -3, -6, -7, -7, -5,
            -5, -7, -7, -7, -7, -5, -6, -7, -7, 0, 0, -4, -7, -7, -7, -7, 0, 0, 0, 0, -7, -7, 0,
        ],
        lower: &[
            1, 0, 2, 2, 1, 1, 2, 3, 2, 5, 3, 0, 0, 0, 0, 2, 3, 3, 4, 0, 3, 1, 0, 2, 0, 6, 2, 5, 4,
            0, 1, 3, 4, 4, 0, 0, 4, 1, 0, 2, 3, 4, 4, 2, 4, 4, 3, 3, 1, 0, 3, 5, 4, 0, 0, 4, 4, 3,
            3, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    },
    Line {
        start_mm: -61.,
        depth_mm: -39.1,
        upper: &[
            -7, -7, -7, -7, -6, -6, -7, -7, -7, -4, -7, -7, -7, -7, 0, 0, 0, -5, -7, -5, -6, -2,
            -1, -4, -7, -7, -3, -2, -5, -7, -7, -7, 0, 0, -6, -7, -7, -2, 0,
        ],
        lower: &[
            0, 1, 2, 1, 2, 2, 2, 3, 2, 3, 2, 0, 0, 0, 0, 0, 0, 5, 3, 3, 5, 3, 5, 4, 3, 4, 4, 3, 5,
            4, 4, 5, 0, 5, 5, 4, 5, 2, 0,
        ],
    },
];

pub(super) fn offset(case: &Pressing, depth: f32) -> Vec3 {
    case.at(0.003366, 0.001427, depth)
}

fn radial(case: &Pressing, theta: f32) -> Vec3 {
    let (s, c) = theta.sin_cos();
    case.up * c + case.along * s
}

pub(crate) fn column_notice() -> P38Placard {
    let case = Pressing::frame();
    let a = -0.744;
    let centre = offset(&case, -0.0652) + radial(&case, a) * PRINT_RADIUS;
    let right = case.along * a.cos() - case.up * a.sin();
    P38Placard {
        name: TITLE,
        text: "NOTICE",
        centre_m: centre.to_array(),
        right_m: (right * 0.0189).to_array(),
        up_m: (-case.normal * 0.0058).to_array(),
    }
}

pub(super) fn backing(case: &Pressing, black: &mut MeshBuilder) {
    let rows = (0..=48)
        .map(|i| {
            let t = -1.48 + i as f32 * 1.52 / 48.;
            let n = radial(case, t);
            let at = |d, r| offset(case, d) + n * (RADIUS + r);
            vec![
                at(-0.073, -0.00015),
                at(-0.032, -0.00015),
                at(-0.032, 0.00019),
                at(-0.073, 0.00019),
            ]
        })
        .collect::<Vec<_>>();
    black.folded_channel(&rows);
}

pub(crate) fn traces() -> MeshBuilder {
    let mut ink = MeshBuilder::new();
    let case = Pressing::frame();
    for line in LINES {
        let strokes = line
            .upper
            .iter()
            .zip(line.lower)
            .enumerate()
            .map(|(i, (&hi, &lo))| {
                let theta = (line.start_mm + i as f32) * 0.001 / PRINT_RADIUS;
                let at = offset(&case, line.depth_mm * 0.001) + radial(&case, theta) * PRINT_RADIUS;
                vec![
                    at + case.normal * f32::from(hi) * 0.0005,
                    at + case.normal * f32::from(lo) * 0.0005,
                ]
            })
            .collect::<Vec<_>>();
        ink.loft_open(&strokes, Inside::Point(case.origin));
    }
    ink
}
