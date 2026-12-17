//! Transverse offsets in the two fixed quarter lights. The reflected
//! engine dials in Z-4986 constrain the slope between the post and
//! the sill. These are photogrammetric estimates, in millimetres.
//!
//! Both lights share a cubic tensor spline. The omitted boundary
//! controls are zero so the frame, post and skin remain registration
//! features independent of the measured reflection.

// Interior controls run aft, then down from the post within a section.
const ROWS: usize = 12;
const COLUMNS: usize = 9;
const OFFSETS_MM: [[f32; COLUMNS]; ROWS] = [
    [
        -0.53, -1.38, -2.67, -4.28, -5.73, -6.39, -5.89, -4.31, -2.19,
    ],
    [
        -0.23, -0.47, -1.75, -3.90, -6.07, -7.07, -6.37, -4.79, -2.70,
    ],
    [-0.48, 0.49, -0.89, -3.44, -5.37, -6.41, -5.01, -4.94, -4.04],
    [0.89, 1.09, -1.18, -3.99, -1.43, -0.41, 1.28, -2.70, -4.91],
    [13.26, -2.63, -3.02, 6.35, 5.98, 6.59, 3.64, 3.49, 1.84],
    [2.15, -6.36, 9.66, 8.45, 9.53, 10.03, 7.66, 6.03, 2.09],
    [-2.69, 5.39, 11.09, 9.45, 14.25, 11.98, 11.13, 5.52, 1.92],
    [9.33, 6.29, 12.42, 13.55, 12.37, 11.17, 8.50, 1.75, 0.60],
    [9.96, 11.61, 16.75, 11.89, 13.30, 9.72, 5.08, 1.41, 0.19],
    [5.96, 11.32, 16.57, 14.82, 16.50, 11.58, 5.12, 1.41, 0.10],
    [7.69, 13.90, 17.93, 13.86, 11.64, 8.48, 4.06, 1.14, 0.08],
    [6.11, 13.03, 12.48, 8.46, 5.66, 3.96, 1.99, 0.57, 0.05],
];

// Uniform cubic basis with clamped ends. The first and last two
// spans have shorter supports where the end knots coincide.
fn active(t: f32, count: usize) -> [(usize, f32); 4] {
    let last = count - 2;
    let u = t * (count - 1) as f32;
    let left = (u as usize).min(last);
    let right = last - left;
    let f = u - left as f32;
    let g = 1. - f;
    let l = left.min(1) as f32;
    let r = right.min(1) as f32;
    let first = g * g / (1. + l);
    let third = f * f / (1. + r);
    let middle = 1. - first - third;
    let a = first * g / (1. + left.min(2) as f32);
    let b = first - a + middle * (g + r) / (1. + l + r);
    let d = third * f / (1. + right.min(2) as f32);
    [
        (left, a),
        (left + 1, b),
        (left + 2, 1. - a - b - d),
        (left + 3, d),
    ]
}

pub(super) fn offset_in(station: f32, down: f32) -> f32 {
    if station <= 0. || station >= 1. || down <= 0. || down >= 1. {
        return 0.;
    }
    let columns = active(down, COLUMNS);
    let mut mm = 0.;
    for (i, s) in active(station, ROWS) {
        if let Some(row) = i.checked_sub(1).and_then(|k| OFFSETS_MM.get(k)) {
            for (j, v) in columns {
                if let Some(point) = j.checked_sub(1).and_then(|k| row.get(k)) {
                    mm += point * s * v;
                }
            }
        }
    }
    mm / 25.4
}
