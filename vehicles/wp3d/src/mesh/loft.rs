//! Smooth lofting, metric UV parameterization, and symmetric NACA aerofoil rings.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::{Inside, MeshBuilder, row_centroid};

impl MeshBuilder {
    /// Lofts an open sheet through equal-length `rows` with metric `(u, v)` coordinates.
    pub(crate) fn loft_open(&mut self, rows: &[Vec<Vec3>], inside: Inside) {
        let Some(cols) = rows.first().map(Vec::len) else {
            return;
        };
        if rows.len() < 2 || cols < 2 || rows.iter().any(|r| r.len() != cols) {
            return;
        }
        let uvs = sheet_uvs(rows);
        self.loft_grid(rows, &uvs, false, inside);
    }

    /// Lofts a closed tube through equal-length `rings`, optionally capping both ends.
    pub(crate) fn loft(&mut self, rings: &[Vec<Vec3>], cap_ends: bool, inside: Inside) {
        let Some(ring_len) = rings.first().map(Vec::len) else {
            return;
        };
        if rings.len() < 2 || ring_len < 3 || rings.iter().any(|r| r.len() != ring_len) {
            return;
        }
        let closed: Vec<Vec<Vec3>> = rings
            .iter()
            .map(|ring| ring.iter().chain(ring.first()).copied().collect())
            .collect();
        let uvs = sheet_uvs(&closed);
        self.loft_grid(&closed, &uvs, true, inside);
        if cap_ends
            && let (Some(first), Some(last)) = (rings.first(), rings.last())
            && let (Some(c0), Some(c1)) = (row_centroid(Some(first)), row_centroid(Some(last)))
        {
            let axis = (c1 - c0).normalize_or(Vec3::Y);
            self.polygon(first, -axis);
            self.polygon(last, axis);
        }
    }

    fn loft_grid(&mut self, rows: &[Vec<Vec3>], uvs: &[Vec<Vec2>], seam: bool, inside: Inside) {
        let cols = rows.first().map_or(0, Vec::len);
        let base = u32::try_from(self.vertices.len()).unwrap_or(0);
        for (row, row_uv) in rows.iter().zip(uvs) {
            for (&point, &uv) in row.iter().zip(row_uv) {
                self.push_vertex(point, Vec3::Z, uv);
            }
        }
        let mut normals = vec![Vec3::ZERO; rows.len() * cols];
        let cols_u32 = u32::try_from(cols).unwrap_or(0);
        for r in 0..rows.len().saturating_sub(1) {
            let centroid = loft_row_centroid(rows, r, cols, seam, inside);
            self.loft_strip(base, cols_u32, r, seam, inside, centroid, &mut normals);
        }
        self.apply_loft_normals(base, cols_u32, seam, &normals);
    }

    #[allow(clippy::too_many_arguments)]
    fn loft_strip(
        &mut self,
        base: u32,
        cols_u32: u32,
        r: usize,
        seam: bool,
        inside: Inside,
        centroid: Vec3,
        normals: &mut [Vec3],
    ) {
        let r_u32 = u32::try_from(r).unwrap_or(0);
        let canonical = |c: u32| if seam && c + 1 == cols_u32 { 0 } else { c };
        for i in 0..cols_u32.saturating_sub(1) {
            let a = base + r_u32 * cols_u32 + i;
            let b = a + 1;
            let c = base + (r_u32 + 1) * cols_u32 + i;
            let d = c + 1;
            let quad_mid =
                (self.position(a) + self.position(b) + self.position(c) + self.position(d)) * 0.25;
            let out = if matches!(inside, Inside::Winding | Inside::ReverseWinding) {
                Vec3::ZERO
            } else {
                quad_mid - centroid
            };
            let faces = if matches!(inside, Inside::ReverseWinding) {
                [[a, d, b], [a, c, d]]
            } else {
                [[a, b, d], [a, d, c]]
            };
            for tri in faces {
                if let Some(fnrm) = self.push_oriented(tri, out) {
                    for v in tri {
                        let offset = v - base;
                        let key = offset - offset % cols_u32 + canonical(offset % cols_u32);
                        if let Some(slot) = normals.get_mut(key as usize) {
                            *slot += fnrm;
                        }
                    }
                }
            }
        }
    }

    fn apply_loft_normals(&mut self, base: u32, cols_u32: u32, seam: bool, normals: &[Vec3]) {
        let denom = cols_u32.max(1);
        let canonical = |c: u32| if seam && c + 1 == cols_u32 { 0 } else { c };
        for offset in 0..normals.len() {
            let offset_u32 = u32::try_from(offset).unwrap_or(0);
            let key = offset_u32 - offset_u32 % denom + canonical(offset_u32 % denom);
            let n = normals.get(key as usize).copied().unwrap_or(Vec3::Z);
            if let Some(v) = self.vertices.get_mut(base as usize + offset) {
                v.normal = n.normalize_or(Vec3::Z).to_array();
            }
        }
    }
}

fn loft_row_centroid(
    rows: &[Vec<Vec3>],
    r: usize,
    cols: usize,
    seam: bool,
    inside: Inside,
) -> Vec3 {
    let distinct = if seam { cols.saturating_sub(1) } else { cols };
    let pick = |idx: usize| {
        rows.get(idx)
            .map(|row| row.iter().take(distinct).copied().collect::<Vec<_>>())
    };
    match inside {
        Inside::Axis => row_centroid(pick(r).as_ref())
            .zip(row_centroid(pick(r.wrapping_add(1)).as_ref()))
            .map_or(Vec3::ZERO, |(a, b)| (a + b) * 0.5),
        Inside::Point(p) => p,
        Inside::Winding | Inside::ReverseWinding => Vec3::ZERO,
    }
}

/// Symmetric NACA 4-digit aerofoil ring for control surfaces, struts, and blades.
pub(crate) fn aerofoil(leading: Vec3, chord_vec: Vec3, half_thickness: Vec3) -> Vec<Vec3> {
    const SAMPLES: usize = 32;
    let thickness = |u: f32| -> f32 {
        let u = u.clamp(0.0, 1.0);
        5.0 * (0.2969 * u.sqrt() - 0.1260 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
            - 0.1015 * u.powi(4))
    };
    (0..SAMPLES)
        .map(|i| {
            let a = TAU * i as f32 / SAMPLES as f32;
            let u = 0.5 * (1.0 - a.cos());
            let side = a.sin().signum();
            leading + chord_vec * u + half_thickness * (side * thickness(u))
        })
        .collect()
}

fn sheet_uvs(rows: &[Vec<Vec3>]) -> Vec<Vec<Vec2>> {
    let cols = rows.first().map_or(0, Vec::len);
    let mut along = vec![0.0_f32; cols];
    let mut previous: Option<&Vec<Vec3>> = None;
    rows.iter()
        .map(|row| {
            if let Some(prev) = previous {
                for ((u, a), b) in along.iter_mut().zip(prev).zip(row) {
                    *u += a.distance(*b);
                }
            }
            previous = Some(row);
            let mut girth = 0.0_f32;
            let mut last = row.first().copied().unwrap_or(Vec3::ZERO);
            row.iter()
                .zip(&along)
                .map(|(&p, &u)| {
                    girth += p.distance(last);
                    last = p;
                    Vec2::new(u, girth)
                })
                .collect()
        })
        .collect()
}
