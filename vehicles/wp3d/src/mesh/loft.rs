//! Smooth lofting, metric UV parameterization, and symmetric NACA aerofoil rings.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::{Inside, MeshBuilder, Wp3dMeshVertex, row_centroid};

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
        let reverse = self.loft_grid(&closed, &uvs, true, inside);
        if cap_ends && let (Some(first), Some(last)) = (rings.first(), rings.last()) {
            // A ring's own winding tells which way its cap faces, however the tube bends or
            // its rim folds back into it.
            let turn = if reverse { -1.0 } else { 1.0 };
            self.polygon(first, ring_area(first) * -turn);
            self.polygon(last, ring_area(last) * turn);
        }
    }

    /// Number of vertices so far.
    pub(crate) fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Shades the first and the last row of `columns` vertices since `first` as one surface.
    pub(crate) fn weld_ends(&mut self, first: usize, columns: usize) {
        let lofted = self.vertices.get_mut(first..).unwrap_or_default();
        let Some(rest) = lofted.len().checked_sub(columns) else {
            return;
        };
        let (head, tail) = lofted.split_at_mut(rest);
        for (a, b) in head.iter_mut().zip(tail) {
            let (na, nb) = (Vec3::from_array(a.normal), Vec3::from_array(b.normal));
            let shared = (na + nb).normalize_or(na).to_array();
            a.normal = shared;
            b.normal = shared;
        }
    }

    /// Measures `v` from the middle of each of the `rows` rows of `columns` vertices from
    /// `first` on, instead of from their start.
    pub(crate) fn centre_girth(&mut self, first: usize, rows: usize, columns: usize) {
        let lofted = self.vertices.get_mut(first..).unwrap_or_default();
        for row in lofted.chunks_exact_mut(columns.max(1)).take(rows) {
            let middle = row.last().map_or(0.0, |vertex| 0.5 * vertex.uv[1]);
            for Wp3dMeshVertex { uv: [_, v], .. } in row {
                *v -= middle;
            }
        }
    }

    /// Skins the grid of points and returns whether its winding had to be reversed.
    fn loft_grid(
        &mut self,
        rows: &[Vec<Vec3>],
        uvs: &[Vec<Vec2>],
        seam: bool,
        inside: Inside,
    ) -> bool {
        let cols = rows.first().map_or(0, Vec::len);
        let base = u32::try_from(self.vertices.len()).unwrap_or(0);
        for (row, row_uv) in rows.iter().zip(uvs) {
            for (&point, &uv) in row.iter().zip(row_uv) {
                self.push_vertex(point, Vec3::Z, uv);
            }
        }
        let cols_u32 = u32::try_from(cols).unwrap_or(0);
        let mut normals = vec![Vec3::ZERO; rows.len() * cols];
        let reverse = self.runs_inward(rows, base, cols_u32, seam, inside);
        for r in 0..rows.len().saturating_sub(1) {
            self.loft_strip(base, cols_u32, r, seam, reverse, &mut normals);
        }
        self.apply_loft_normals(base, cols_u32, seam, &normals);
        reverse
    }

    /// Whether the grid's winding faces away from where `inside` puts the outside. One answer
    /// serves the whole sheet: judged face by face, a fold beyond the axis turns inside out.
    fn runs_inward(
        &self,
        rows: &[Vec<Vec3>],
        base: u32,
        cols_u32: u32,
        seam: bool,
        inside: Inside,
    ) -> bool {
        if matches!(inside, Inside::Winding | Inside::ReverseWinding) {
            return matches!(inside, Inside::ReverseWinding);
        }
        let mut outward = 0.0_f32;
        for r in 0..rows.len().saturating_sub(1) {
            let centroid = loft_row_centroid(rows, r, cols_u32 as usize, seam, inside);
            let row = base + u32::try_from(r).unwrap_or(0) * cols_u32;
            for a in row..row + cols_u32.saturating_sub(1) {
                let [a, b, c, d] =
                    [a, a + 1, a + cols_u32, a + cols_u32 + 1].map(|i| self.position(i));
                let out = ((a + b + c + d) * 0.25 - centroid).normalize_or_zero();
                outward += (d - a).cross(c - b).dot(out);
            }
        }
        outward < 0.0
    }

    fn loft_strip(
        &mut self,
        base: u32,
        cols_u32: u32,
        r: usize,
        seam: bool,
        reverse: bool,
        normals: &mut [Vec3],
    ) {
        let r_u32 = u32::try_from(r).unwrap_or(0);
        let canonical = |c: u32| if seam && c + 1 == cols_u32 { 0 } else { c };
        for i in 0..cols_u32.saturating_sub(1) {
            let a = base + r_u32 * cols_u32 + i;
            let b = a + 1;
            let c = base + (r_u32 + 1) * cols_u32 + i;
            let d = c + 1;
            let faces = if reverse {
                [[a, d, b], [a, c, d]]
            } else {
                [[a, b, d], [a, d, c]]
            };
            for tri in faces {
                if let Some(fnrm) = self.push_oriented(tri, Vec3::ZERO) {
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

/// Twice the area `ring` encloses, along the axis it runs counter-clockwise about.
fn ring_area(ring: &[Vec3]) -> Vec3 {
    let origin = ring.first().copied().unwrap_or(Vec3::ZERO);
    ring.windows(2)
        .filter_map(|pair| {
            let &[a, b] = pair else { return None };
            Some((a - origin).cross(b - origin))
        })
        .sum()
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
