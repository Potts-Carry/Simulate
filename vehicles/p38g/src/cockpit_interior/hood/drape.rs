//! The flap-side edge rises steeply. Carrying the full change of
//! height through every longitudinal generator folds the surface
//! back over itself. Let the interior follow the neighbouring rows
//! while retaining the fitted perimeter and the board attachment.

use glam::Vec3;

fn blend(y: f32) -> f32 {
    let t = ((y - 0.502).min(0.782 - y) / 0.090).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn fair(rows: &mut [Vec<Vec3>]) {
    let source = rows.to_vec();
    let sigma = 4.0;
    let weights: Vec<_> = (-16..=16)
        .map(|i: i32| (i, (-0.5 * (i as f32 / sigma).powi(2)).exp()))
        .collect();
    for (i, row) in rows.iter_mut().enumerate() {
        let Some(&edge) = row.last() else {
            continue;
        };
        let weight = blend(edge.y);
        if weight <= 0. {
            continue;
        }
        let width = (row.len() - 1) as f32 * 0.254;
        for (j, p) in row.iter_mut().rev().enumerate() {
            let t = j as f32 / width;
            if t >= 1. {
                break;
            }
            if j == 0 {
                continue;
            }
            let mut total = Vec3::ZERO;
            let mut sum = 0.;
            for &(d, w) in &weights {
                if let Some(v) = i
                    .checked_add_signed(d as isize)
                    .and_then(|index| source.get(index))
                    .and_then(|r| r.iter().rev().nth(j))
                {
                    total += *v * w;
                    sum += w;
                }
            }
            let influence = (1. - t.powi(4)) * (1. - (1. - t).powi(3)) * weight;
            let longitudinal = (edge.y - p.y) * weight * (1. - t * t) * 0.80;
            let avg = total / sum;
            p.x += (avg.x - p.x) * influence;
            p.y += longitudinal;
            p.z += (avg.z - p.z) * influence;
        }
    }
}

// A shallow pleat opens out from the second port eyelet toward
// the board. Taper both ends so the binding stays on its datums.
pub(super) fn folds(rows: &mut [Vec<Vec3>]) {
    let depth = rows.len().saturating_sub(1) as f32;
    for (i, row) in rows.iter_mut().enumerate() {
        let t = i as f32 / depth;
        let start = ((t - 0.066) * 4.).clamp(0., 1.);
        let end = ((0.976 - t) * 6.).clamp(0., 1.);
        let width = row.len().saturating_sub(1) as f32;
        for (j, p) in row.iter_mut().enumerate() {
            let u = j as f32 / width;
            let d = u - 0.193 + t.powi(3) * 0.023;
            let narrow = (-(d / 0.012).powi(2)).exp();
            let pull = (-((d - t * 0.042) / 0.018).powi(2)).exp();
            let low = (-((d + 0.022) / 0.041).powi(2)).exp();
            let ridge = narrow * 0.0032 + pull * 0.004 - low * 0.0035;
            *p -= super::rad(*p) * start * end * ridge;
        }
    }
}
