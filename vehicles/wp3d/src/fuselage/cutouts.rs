//! Parametric curved-surface `earcut` triangulation for true geometric fuselage window
//! and eyebrow cutouts with zero T-junctions and exact analytical outward surface normals.
//!
//! The ear-cut triangles span whole patches, so their chords would cut inside the round hull;
//! each patch is then split along its inner edges until it follows the surface.

use std::collections::HashMap;

use glam::{Vec2, Vec3};

use crate::mesh::MeshBuilder;

/// Triangulates a rectangular `(u, v)` surface patch `[u0, u1] x [v0, v1]` containing one
/// or more polygonal cutout holes, subdividing all four outer edges to match surrounding
/// loft grid vertices bit-for-bit, and projecting every vertex onto `surface(u, v)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn triangulate_curved_patch(
    mesh: &mut MeshBuilder,
    u_range: (f32, f32),
    v_range: (f32, f32),
    u_steps: usize,
    v_steps: usize,
    holes: &[Vec<Vec2>],
    surface: &impl Fn(f32, f32) -> Vec3,
    normal: &impl Fn(f32, f32) -> Vec3,
) {
    let (u0, u1) = u_range;
    let (v0, v1) = v_range;
    let u_span = (u1 - u0).abs().max(1e-4);
    let v_span = (v1 - v0).abs().max(1e-4);

    let mut ring_2d = build_outer_perimeter(u0, u1, v0, v1, u_steps, v_steps);
    ensure_ccw(&mut ring_2d);
    let mut flat: Vec<Vec2> = ring_2d;
    let mut hole_starts: Vec<usize> = Vec::with_capacity(holes.len());
    for hole in holes {
        if hole.len() < 3 {
            continue;
        }
        let mut h = hole.clone();
        ensure_cw(&mut h);
        hole_starts.push(flat.len());
        flat.extend(h);
    }

    let norm_pts: Vec<[f64; 2]> = flat
        .iter()
        .map(|p| {
            [
                f64::from((p.x - u0) / u_span),
                f64::from((p.y - v0) / v_span),
            ]
        })
        .collect();
    let mut indices: Vec<usize> = Vec::new();
    earcut::Earcut::new().earcut(norm_pts, &hole_starts, &mut indices);

    let mut patch = Patch::new(flat, &hole_starts, &indices);
    patch.refine(surface);
    patch.emit(mesh, Vec2::new(u0, v0), surface, normal);
}

/// Triangulates a general curved polygon in `(u, v)` space with optional cutout holes
/// (used for the stepped cockpit roof brow with eyebrow window cutouts).
pub(crate) fn triangulate_polygon_patch(
    mesh: &mut MeshBuilder,
    outer_uv: &[Vec2],
    holes: &[Vec<Vec2>],
    surface: &impl Fn(f32, f32) -> Vec3,
    normal: &impl Fn(f32, f32) -> Vec3,
) {
    if outer_uv.len() < 3 {
        return;
    }
    let mut flat = outer_uv.to_vec();
    ensure_ccw(&mut flat);
    let (u_min, u_max, v_min, v_max) = uv_bounds(&flat);
    let u_span = (u_max - u_min).max(1e-4);
    let v_span = (v_max - v_min).max(1e-4);

    let mut hole_starts = Vec::with_capacity(holes.len());
    for hole in holes {
        if hole.len() < 3 {
            continue;
        }
        let mut h = hole.clone();
        ensure_cw(&mut h);
        hole_starts.push(flat.len());
        flat.extend(h);
    }

    let norm_pts: Vec<[f64; 2]> = flat
        .iter()
        .map(|p| {
            [
                f64::from((p.x - u_min) / u_span),
                f64::from((p.y - v_min) / v_span),
            ]
        })
        .collect();
    let mut indices: Vec<usize> = Vec::new();
    earcut::Earcut::new().earcut(norm_pts, &hole_starts, &mut indices);
    let mut patch = Patch::new(flat, &hole_starts, &indices);
    patch.refine(surface);
    patch.emit(mesh, Vec2::new(u_min, v_min), surface, normal);
}

fn build_outer_perimeter(
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    u_steps: usize,
    v_steps: usize,
) -> Vec<Vec2> {
    let us = u_steps.max(2);
    let vs = v_steps.max(2);
    let mut ring = Vec::with_capacity(2 * (us + vs));
    for i in 0..us {
        let t = i as f32 / us as f32;
        ring.push(Vec2::new(u0 + (u1 - u0) * t, v0));
    }
    for j in 0..vs {
        let t = j as f32 / vs as f32;
        ring.push(Vec2::new(u1, v0 + (v1 - v0) * t));
    }
    for i in 0..us {
        let t = i as f32 / us as f32;
        ring.push(Vec2::new(u1 + (u0 - u1) * t, v1));
    }
    for j in 0..vs {
        let t = j as f32 / vs as f32;
        ring.push(Vec2::new(u0, v1 + (v0 - v1) * t));
    }
    ring
}

/// Largest gap allowed between a patch edge and the surface, metres.
const CHORD_TOLERANCE_M: f32 = 0.0013;

/// Triangulated patch in `(u, v)`; rim edges stay whole so neighbouring meshes still meet it.
struct Patch {
    points: Vec<Vec2>,
    triangles: Vec<[usize; 3]>,
    /// Next point round the rim each original point lies on.
    next_on_rim: Vec<usize>,
}

impl Patch {
    fn new(points: Vec<Vec2>, hole_starts: &[usize], indices: &[usize]) -> Self {
        let mut next_on_rim: Vec<usize> = (0..points.len()).map(|i| i.wrapping_add(1)).collect();
        let mut start = 0;
        for &end in hole_starts.iter().chain([&points.len()]) {
            if let Some(last) = end.checked_sub(1).and_then(|k| next_on_rim.get_mut(k)) {
                *last = start;
            }
            start = end;
        }
        Self {
            points,
            triangles: indices.as_chunks::<3>().0.to_vec(),
            next_on_rim,
        }
    }

    fn on_rim(&self, a: usize, b: usize) -> bool {
        self.next_on_rim.get(a) == Some(&b) || self.next_on_rim.get(b) == Some(&a)
    }

    /// Splits every inner edge lying further than the tolerance from `surface`.
    fn refine(&mut self, surface: &impl Fn(f32, f32) -> Vec3) {
        const PASSES: u32 = 8;
        for _ in 0..PASSES {
            let mut middles: HashMap<(usize, usize), Option<usize>> = HashMap::new();
            let mut finer = Vec::with_capacity(self.triangles.len().wrapping_mul(2));
            for corners in std::mem::take(&mut self.triangles) {
                let [a, b, c] = corners;
                let cuts = [(a, b), (b, c), (c, a)].map(|(p, q)| {
                    let key = (p.min(q), p.max(q));
                    if let Some(&known) = middles.get(&key) {
                        return known;
                    }
                    let cut = self.cut(p, q, surface);
                    middles.insert(key, cut);
                    cut
                });
                split(corners, cuts, &mut finer);
            }
            self.triangles = finer;
            if middles.values().all(Option::is_none) {
                break;
            }
        }
    }

    /// Adds the middle of edge `a`..`b` when its chord strays from the surface.
    fn cut(&mut self, a: usize, b: usize, surface: &impl Fn(f32, f32) -> Vec3) -> Option<usize> {
        let (&p, &q) = (self.points.get(a)?, self.points.get(b)?);
        let middle = 0.5 * (p + q);
        let chord = 0.5 * (surface(p.x, p.y) + surface(q.x, q.y));
        let gap = chord.distance(surface(middle.x, middle.y));
        if gap <= CHORD_TOLERANCE_M || self.on_rim(a, b) {
            return None;
        }
        let index = self.points.len();
        self.points.push(middle);
        Some(index)
    }

    fn emit(
        &self,
        mesh: &mut MeshBuilder,
        reference: Vec2,
        surface: &impl Fn(f32, f32) -> Vec3,
        normal: &impl Fn(f32, f32) -> Vec3,
    ) {
        let ids: Vec<u32> = self
            .points
            .iter()
            .map(|p| {
                let uv = (*p - reference) * Vec2::new(0.0254, 1.7272);
                mesh.push_vertex(surface(p.x, p.y), normal(p.x, p.y), uv)
            })
            .collect();
        for &[ia, ib, ic] in &self.triangles {
            let corner = |i: usize| Some((*ids.get(i)?, *self.points.get(i)?));
            if let (Some((a, pa)), Some((b, pb)), Some((c, pc))) =
                (corner(ia), corner(ib), corner(ic))
            {
                let mid = (pa + pb + pc) / 3.0;
                mesh.push_oriented([a, b, c], normal(mid.x, mid.y));
            }
        }
    }
}

/// Pieces of a triangle whose edges `ab`, `bc`, `ca` are cut at the given points.
fn split([a, b, c]: [usize; 3], cuts: [Option<usize>; 3], out: &mut Vec<[usize; 3]>) {
    match cuts {
        [None, None, None] => out.push([a, b, c]),
        [Some(m), None, None] => out.extend([[a, m, c], [m, b, c]]),
        [None, Some(m), None] => out.extend([[b, m, a], [m, c, a]]),
        [None, None, Some(m)] => out.extend([[c, m, b], [m, a, b]]),
        [Some(m), Some(n), None] => out.extend([[m, b, n], [a, m, n], [a, n, c]]),
        [None, Some(m), Some(n)] => out.extend([[m, c, n], [b, m, n], [b, n, a]]),
        [Some(n), None, Some(m)] => out.extend([[m, a, n], [c, m, n], [c, n, b]]),
        [Some(m), Some(n), Some(o)] => {
            out.extend([[a, m, o], [m, b, n], [o, n, c], [m, n, o]]);
        }
    }
}

fn signed_area(pts: &[Vec2]) -> f32 {
    let mut sum = 0.0_f32;
    for (i, &a) in pts.iter().enumerate() {
        let b = pts
            .get((i.wrapping_add(1)) % pts.len().max(1))
            .copied()
            .unwrap_or(a);
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

fn ensure_ccw(pts: &mut [Vec2]) {
    if signed_area(pts) < 0.0 {
        pts.reverse();
    }
}

fn ensure_cw(pts: &mut [Vec2]) {
    if signed_area(pts) > 0.0 {
        pts.reverse();
    }
}

fn uv_bounds(pts: &[Vec2]) -> (f32, f32, f32, f32) {
    pts.iter().fold(
        (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ),
        |(u0, u1, v0, v1), p| (u0.min(p.x), u1.max(p.x), v0.min(p.y), v1.max(p.y)),
    )
}
