//! Folded sections. A re-entrant lip can face the section centroid,
//! so use the winding of the full profile rather than testing each
//! triangle against a point in the middle of the extrusion.

use super::{Inside, MeshBuilder, row_centroid};
use glam::Vec3;

fn normal(row: &[Vec3]) -> Vec3 {
    let Some(&origin) = row.first() else {
        return Vec3::ZERO;
    };
    row.windows(2)
        .filter_map(|pts| {
            let &[a, b] = pts else { return None };
            Some((a - origin).cross(b - origin))
        })
        .sum::<Vec3>()
        .normalize_or_zero()
}

impl MeshBuilder {
    /// Sweep a concave profile along a curved member. Each longitudinal
    /// face has its own normals, continuous along the bend but split at
    /// the fold. All sections must start at the same corner and wind alike.
    pub(crate) fn folded_channel(&mut self, rows: &[Vec<Vec3>]) {
        let [first, next, ..] = rows else { return };
        let Some(last) = rows.last() else { return };
        let Some((a, b)) = row_centroid(Some(first)).zip(row_centroid(Some(next))) else {
            return;
        };
        let outside = normal(first).dot(b - a) > 0.;
        let sign = if outside { 1. } else { -1. };
        self.section_end(first, -sign * normal(first));
        self.section_end(last, sign * normal(last));
        for i in 0..first.len() {
            let j = if i + 1 == first.len() { 0 } else { i + 1 };
            let strip = rows
                .iter()
                .filter_map(|r| {
                    let (u, v) = (*r.get(i)?, *r.get(j)?);
                    Some(if outside { vec![u, v] } else { vec![v, u] })
                })
                .collect::<Vec<_>>();
            self.loft_open(&strip, Inside::Winding);
        }
    }

    fn section_end(&mut self, points: &[Vec3], out: Vec3) {
        let Some(&origin) = points.first() else {
            return;
        };
        let Some(n) = out.try_normalize() else { return };
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let xy = points.iter().map(|&p| {
            let d = p - origin;
            [f64::from(d.dot(u)), f64::from(d.dot(v))]
        });
        let mut indices: Vec<usize> = Vec::new();
        earcut::Earcut::new().earcut(xy, &[], &mut indices);
        for &[i, j, k] in indices.as_chunks::<3>().0 {
            if let (Some(&p), Some(&q), Some(&r)) = (points.get(i), points.get(j), points.get(k)) {
                self.polygon(&[p, q, r], out);
            }
        }
    }
}
