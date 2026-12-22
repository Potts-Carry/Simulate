//! Parametric solid primitives (tubes, chamfered plates, lofts, ellipsoids,
//! aerofoils, tori, and discs) for `MeshBuilder`.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::MeshBuilder;

/// Orientation hint for lofted rings.
#[derive(Clone, Copy)]
pub(crate) enum Inside {
    /// Outward points radially away from each ring's centroid.
    Axis,
    /// Outward points radially away from a fixed center.
    Point(Vec3),
}

impl MeshBuilder {
    /// Lofts a closed tube through equal-length `rings`, optionally capping ends.
    pub(crate) fn loft(&mut self, rings: &[Vec<Vec3>], cap_ends: bool, inside: Inside) {
        let Some(ring_len) = rings.first().map(Vec::len) else {
            return;
        };
        if rings.len() < 2 || ring_len < 3 || rings.iter().any(|r| r.len() != ring_len) {
            return;
        }
        let closed: Vec<Vec<Vec3>> = rings
            .iter()
            .map(|r| r.iter().chain(r.first()).copied().collect())
            .collect();
        let uvs = sheet_uvs(&closed);
        self.loft_grid(&closed, &uvs, true, inside);
        if cap_ends
            && let (Some(first), Some(last)) = (rings.first(), rings.last())
            && let (Some(c0), Some(c1)) = (ring_centroid(first), ring_centroid(last))
        {
            let axis = (c1 - c0).normalize_or(Vec3::Z);
            self.polygon(first, -axis);
            self.polygon(last, axis);
        }
    }

    fn loft_grid(&mut self, rows: &[Vec<Vec3>], uvs: &[Vec<Vec2>], seam: bool, inside: Inside) {
        let cols = rows.first().map_or(0, Vec::len);
        let base = u32::try_from(self.vertices.len()).unwrap_or(0);
        for (row, row_uv) in rows.iter().zip(uvs) {
            for (&p, &uv) in row.iter().zip(row_uv) {
                self.push_vertex(p, Vec3::Z, uv);
            }
        }
        let mut normals = vec![Vec3::ZERO; rows.len().saturating_mul(cols)];
        let cols_u32 = u32::try_from(cols).unwrap_or(0);
        let canonical = |c: u32| {
            if seam && c.wrapping_add(1) == cols_u32 {
                0
            } else {
                c
            }
        };
        let distinct = if seam { cols.saturating_sub(1) } else { cols };
        for r in 0..rows.len().saturating_sub(1) {
            let r_u32 = u32::try_from(r).unwrap_or(0);
            let centroid = match inside {
                Inside::Axis => {
                    let c0 = rows
                        .get(r)
                        .and_then(|row| row.get(..distinct))
                        .and_then(ring_centroid);
                    let c1 = rows
                        .get(r.wrapping_add(1))
                        .and_then(|row| row.get(..distinct))
                        .and_then(ring_centroid);
                    c0.zip(c1).map_or(Vec3::ZERO, |(a, b)| (a + b) * 0.5)
                }
                Inside::Point(p) => p,
            };
            self.loft_band(base, r_u32, cols_u32, centroid, canonical, &mut normals);
        }
        for (offset, n_sum) in normals.iter().enumerate() {
            let offset_u32 = u32::try_from(offset).unwrap_or(0);
            let denom = cols_u32.max(1);
            let key = offset_u32 - offset_u32 % denom + canonical(offset_u32 % denom);
            let n = normals.get(key as usize).copied().unwrap_or(*n_sum);
            if let Some(v) = self.vertices.get_mut((base as usize).wrapping_add(offset)) {
                v.normal = n.normalize_or(Vec3::Z).to_array();
            }
        }
    }

    fn loft_band(
        &mut self,
        base: u32,
        r: u32,
        cols: u32,
        centroid: Vec3,
        canonical: impl Fn(u32) -> u32,
        normals: &mut [Vec3],
    ) {
        for i in 0..cols.saturating_sub(1) {
            let a = base.wrapping_add(r.wrapping_mul(cols)).wrapping_add(i);
            let b = a.wrapping_add(1);
            let c = base
                .wrapping_add(r.wrapping_add(1).wrapping_mul(cols))
                .wrapping_add(i);
            let d = c.wrapping_add(1);
            let mid =
                (self.position(a) + self.position(b) + self.position(c) + self.position(d)) * 0.25;
            let out = mid - centroid;
            for tri in [[a, b, d], [a, d, c]] {
                if let Some(fnrm) = self.push_oriented(tri, out) {
                    for v in tri {
                        let off = v.wrapping_sub(base);
                        let key = off - off % cols + canonical(off % cols);
                        if let Some(slot) = normals.get_mut(key as usize) {
                            *slot += fnrm;
                        }
                    }
                }
            }
        }
    }

    /// Extrudes a flat 2D convex/star polygon ring along `+Z` from `z0` to `z1`
    /// with crisp flat side faces and caps.
    pub(crate) fn extrude_prism(&mut self, xy: &[Vec2], z0: f32, z1: f32) {
        let n = xy.len();
        if n < 3 {
            return;
        }
        let center: Vec2 = xy.iter().copied().sum::<Vec2>() / n as f32;
        let bottom: Vec<Vec3> = xy.iter().map(|p| Vec3::new(p.x, p.y, z0)).collect();
        let top: Vec<Vec3> = xy.iter().map(|p| Vec3::new(p.x, p.y, z1)).collect();
        self.polygon(&bottom, Vec3::NEG_Z);
        self.polygon(&top, Vec3::Z);
        for i in 0..n {
            let j = i.wrapping_add(1) % n;
            let (Some(&p0), Some(&p1)) = (xy.get(i), xy.get(j)) else {
                continue;
            };
            let edge = p1 - p0;
            let mut n2 = Vec2::new(edge.y, -edge.x);
            let mid = (p0 + p1) * 0.5 - center;
            if n2.dot(mid) < 0.0 {
                n2 = -n2;
            }
            let outward = Vec3::new(n2.x, n2.y, 0.0).normalize_or(Vec3::X);
            self.polygon(
                &[
                    Vec3::new(p0.x, p0.y, z0),
                    Vec3::new(p1.x, p1.y, z0),
                    Vec3::new(p1.x, p1.y, z1),
                    Vec3::new(p0.x, p0.y, z1),
                ],
                outward,
            );
        }
    }

    /// Extrudes a 2D polygon along `+Z` with beveled top/bottom edges.
    pub(crate) fn beveled_plate(&mut self, xy: &[Vec2], z0: f32, z1: f32, bevel: f32) {
        let n = xy.len();
        if n < 3 {
            return;
        }
        let b = bevel.min((z1 - z0) * 0.4).max(0.0);
        if b < 1e-5 {
            self.extrude_prism(xy, z0, z1);
            return;
        }
        let center: Vec2 = xy.iter().copied().sum::<Vec2>() / n as f32;
        let inset: Vec<Vec2> = xy
            .iter()
            .map(|&p| {
                let d = p - center;
                let len = d.length().max(1e-5);
                p - d * (b / len).min(0.4)
            })
            .collect();
        let ring_at = |pts: &[Vec2], z: f32| pts.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
        let r0: Vec<Vec3> = ring_at(&inset, z0);
        let r1: Vec<Vec3> = ring_at(xy, z0 + b);
        let r2: Vec<Vec3> = ring_at(xy, z1 - b);
        let r3: Vec<Vec3> = ring_at(&inset, z1);
        self.polygon(&r0, Vec3::NEG_Z);
        self.polygon(&r3, Vec3::Z);
        self.flat_band(&r0, &r1, Vec3::new(center.x, center.y, z0 + b));
        self.flat_band(&r1, &r2, Vec3::new(center.x, center.y, (z0 + z1) * 0.5));
        self.flat_band(&r2, &r3, Vec3::new(center.x, center.y, z1 - b));
    }

    fn flat_band(&mut self, a: &[Vec3], b: &[Vec3], ref_center: Vec3) {
        let n = a.len().min(b.len());
        for i in 0..n {
            let j = i.wrapping_add(1) % n;
            let (Some(&a0), Some(&a1), Some(&b1), Some(&b0)) =
                (a.get(i), a.get(j), b.get(j), b.get(i))
            else {
                continue;
            };
            let mid = (a0 + a1 + b1 + b0) * 0.25;
            let raw = (a1 - a0).cross(b0 - a0);
            let out = if raw.dot(mid - ref_center) < 0.0 {
                -raw
            } else {
                raw
            };
            self.polygon(&[a0, a1, b1, b0], out.normalize_or(Vec3::X));
        }
    }

    /// Smooth frustum/cylinder between `p0` and `p1`.
    pub(crate) fn tube(&mut self, p0: Vec3, p1: Vec3, r0: f32, r1: f32, segments: u32) {
        let segs = segments.max(6);
        let axis = p1 - p0;
        let len = axis.length();
        if len < 1e-6 {
            return;
        }
        let dir = axis / len;
        let (u, v) = dir.any_orthonormal_pair();
        let ring = |c: Vec3, r: f32| -> Vec<Vec3> {
            (0..segs)
                .map(|i| {
                    let a = TAU * i as f32 / segs as f32;
                    let (s, co) = a.sin_cos();
                    c + (u * co + v * s) * r
                })
                .collect()
        };
        self.loft(&[ring(p0, r0), ring(p1, r1)], true, Inside::Axis);
    }

    /// Open-ended hollow cylinder/ring collar between `p0` and `p1` with inner/outer radii.
    pub(crate) fn collar(&mut self, p0: Vec3, p1: Vec3, r_inner: f32, r_outer: f32, segments: u32) {
        let segs = segments.max(8);
        let axis = (p1 - p0).normalize_or(Vec3::Z);
        let (u, v) = axis.any_orthonormal_pair();
        let ring = |c: Vec3, r: f32| -> Vec<Vec3> {
            (0..segs)
                .map(|i| {
                    let a = TAU * i as f32 / segs as f32;
                    let (s, co) = a.sin_cos();
                    c + (u * co + v * s) * r
                })
                .collect()
        };
        let o0 = ring(p0, r_outer);
        let o1 = ring(p1, r_outer);
        let i0 = ring(p0, r_inner);
        let i1 = ring(p1, r_inner);
        self.loft(&[o0.clone(), o1.clone()], false, Inside::Axis);
        self.flat_band_inward(&i0, &i1, p0);
        self.annulus_cap(&o0, &i0, -axis);
        self.annulus_cap(&o1, &i1, axis);
    }

    fn flat_band_inward(&mut self, a: &[Vec3], b: &[Vec3], axis_pt: Vec3) {
        let n = a.len().min(b.len());
        for i in 0..n {
            let j = i.wrapping_add(1) % n;
            let (Some(&a0), Some(&a1), Some(&b1), Some(&b0)) =
                (a.get(i), a.get(j), b.get(j), b.get(i))
            else {
                continue;
            };
            let mid = (a0 + a1 + b1 + b0) * 0.25;
            let inward = (axis_pt - mid).normalize_or(Vec3::X);
            let mut raw = (a1 - a0).cross(b0 - a0);
            if raw.dot(inward) < 0.0 {
                raw = -raw;
            }
            self.polygon(&[a0, a1, b1, b0], raw.normalize_or(inward));
        }
    }

    fn annulus_cap(&mut self, outer: &[Vec3], inner: &[Vec3], outward: Vec3) {
        let n = outer.len().min(inner.len());
        for i in 0..n {
            let j = i.wrapping_add(1) % n;
            let (Some(&o0), Some(&o1), Some(&i1), Some(&i0)) =
                (outer.get(i), outer.get(j), inner.get(j), inner.get(i))
            else {
                continue;
            };
            self.polygon(&[o0, o1, i1, i0], outward);
        }
    }

    /// Axis-aligned cuboid with flat face normals.
    pub(crate) fn cuboid(&mut self, min: Vec3, max: Vec3) {
        let [x0, y0, z0] = min.to_array();
        let [x1, y1, z1] = max.to_array();
        let p = [
            Vec3::new(x0, y0, z0),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
        ];
        for ([a, b, c, d], n) in [
            ([1, 2, 6, 5], Vec3::X),
            ([3, 0, 4, 7], Vec3::NEG_X),
            ([2, 3, 7, 6], Vec3::Y),
            ([0, 1, 5, 4], Vec3::NEG_Y),
            ([4, 5, 6, 7], Vec3::Z),
            ([3, 2, 1, 0], Vec3::NEG_Z),
        ] {
            if let (Some(&va), Some(&vb), Some(&vc), Some(&vd)) =
                (p.get(a), p.get(b), p.get(c), p.get(d))
            {
                self.polygon(&[va, vb, vc, vd], n);
            }
        }
    }

    /// Smooth ellipsoid centered at `centre` with semi-axes `radii`.
    pub(crate) fn ellipsoid(&mut self, centre: Vec3, radii: Vec3, slices: u32, stacks: u32) {
        let slices = slices.max(6);
        let stacks = stacks.max(4);
        let start = self.vertices.len();
        let rings: Vec<Vec<Vec3>> = (0..=stacks)
            .map(|st| {
                let t = st as f32 / stacks as f32;
                let phi = PI * (t - 0.5);
                let (sp, cp) = if st == 0 || st == stacks {
                    (phi.signum(), 0.0)
                } else {
                    phi.sin_cos()
                };
                (0..slices)
                    .map(|sl| {
                        let th = TAU * sl as f32 / slices as f32;
                        let (sth, cth) = th.sin_cos();
                        centre + Vec3::new(cp * cth, sp, cp * sth) * radii
                    })
                    .collect()
            })
            .collect();
        self.loft(&rings, false, Inside::Point(centre));
        for v in self.vertices.iter_mut().skip(start) {
            let local = Vec3::from_array(v.position) - centre;
            v.normal = (local / (radii * radii)).normalize_or(Vec3::Z).to_array();
        }
    }

    /// Oriented rectangular box centered at `centre` with half-extent vectors `u`, `v`, `w`.
    pub(crate) fn slab(&mut self, centre: Vec3, u: Vec3, v: Vec3, w: Vec3) {
        let face_ring = |half| {
            let b = centre + half;
            [b - u - v, b + u - v, b + u + v, b - u + v]
        };
        let [a, b, c, d] = face_ring(-w);
        let [e, f, g, h] = face_ring(w);
        for (axis, pts) in [
            (-u, [a, d, h, e]),
            (u, [b, c, g, f]),
            (-v, [a, e, f, b]),
            (v, [d, h, g, c]),
            (-w, [a, b, c, d]),
            (w, [e, f, g, h]),
        ] {
            self.polygon(&pts, axis);
        }
    }

    /// Circular unit-UV disc in the local `XZ` plane (normal along `-Y`).
    pub(crate) fn disc_xz(&mut self, radius: f32, segments: u32) {
        let segs = segments.max(12);
        let center = self.push_vertex(Vec3::ZERO, Vec3::NEG_Y, Vec2::ZERO);
        let rim = u32::try_from(self.vertices.len()).unwrap_or(0);
        for i in 0..segs {
            let a = TAU * i as f32 / segs as f32;
            let (s, c) = a.sin_cos();
            self.push_vertex(
                Vec3::new(c * radius, 0.0, s * radius),
                Vec3::NEG_Y,
                Vec2::new(c, s),
            );
        }
        for i in 0..segs {
            let cur = rim.wrapping_add(i);
            let next = rim.wrapping_add(i.wrapping_add(1) % segs);
            self.push_oriented([center, cur, next], Vec3::NEG_Y);
        }
    }
}

/// Chamfered octagonal 2D footprint of half-extent `(hx, hy)` with corner cut `c`.
pub(crate) fn chamfered_rect(hx: f32, hy: f32, c: f32) -> Vec<Vec2> {
    let cx = (hx - c).max(0.0);
    let cy = (hy - c).max(0.0);
    vec![
        Vec2::new(-cx, -hy),
        Vec2::new(cx, -hy),
        Vec2::new(hx, -cy),
        Vec2::new(hx, cy),
        Vec2::new(cx, hy),
        Vec2::new(-cx, hy),
        Vec2::new(-hx, cy),
        Vec2::new(-hx, -cy),
    ]
}

/// 2D rounded rectangle outline for sleek molded housings.
pub(crate) fn rounded_rect(hx: f32, hy: f32, radius: f32, corner_segs: u32) -> Vec<Vec2> {
    let r = radius.min(hx * 0.9).min(hy * 0.9).max(0.0005);
    let segs = corner_segs.max(2);
    let corners = [
        (Vec2::new(hx - r, -hy + r), -PI * 0.5),
        (Vec2::new(hx - r, hy - r), 0.0),
        (Vec2::new(-hx + r, hy - r), PI * 0.5),
        (Vec2::new(-hx + r, -hy + r), PI),
    ];
    let mut out = Vec::with_capacity((segs as usize).saturating_mul(4));
    for (c, start) in corners {
        for i in 0..=segs {
            let a = start + (PI * 0.5) * (i as f32 / segs as f32);
            let (s, co) = a.sin_cos();
            out.push(c + Vec2::new(co * r, s * r));
        }
    }
    out
}

/// NACA-style symmetric/cambered 2D aerofoil cross-section ring.
pub(crate) fn aerofoil(leading: Vec3, chord_vec: Vec3, half_thickness: Vec3) -> Vec<Vec3> {
    const SAMPLES: usize = 24;
    let thick = |u: f32| -> f32 {
        let u = u.clamp(0.0, 1.0);
        5.0 * (0.2969 * u.sqrt() - 0.1260 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
            - 0.1015 * u.powi(4))
    };
    let camber = |u: f32| -> f32 { 0.045 * (1.0 - (2.0 * u - 1.0).powi(2)) };
    (0..SAMPLES)
        .map(|i| {
            let a = TAU * i as f32 / SAMPLES as f32;
            let u = 0.5 * (1.0 - a.cos());
            let side = a.sin().signum();
            leading + chord_vec * u + half_thickness * (camber(u) + side * thick(u))
        })
        .collect()
}

fn sheet_uvs(rows: &[Vec<Vec3>]) -> Vec<Vec<Vec2>> {
    let cols = rows.first().map_or(0, Vec::len);
    let mut along = vec![0.0_f32; cols];
    let mut prev: Option<&Vec<Vec3>> = None;
    rows.iter()
        .map(|row| {
            if let Some(p) = prev {
                for ((u, a), b) in along.iter_mut().zip(p).zip(row) {
                    *u += a.distance(*b);
                }
            }
            prev = Some(row);
            let mut girth = 0.0_f32;
            let mut last = row.first().copied().unwrap_or(Vec3::ZERO);
            row.iter()
                .zip(&along)
                .map(|(&pt, &u)| {
                    girth += pt.distance(last);
                    last = pt;
                    Vec2::new(u, girth)
                })
                .collect()
        })
        .collect()
}

fn ring_centroid(ring: &[Vec3]) -> Option<Vec3> {
    if ring.is_empty() {
        return None;
    }
    Some(ring.iter().copied().sum::<Vec3>() / ring.len() as f32)
}
