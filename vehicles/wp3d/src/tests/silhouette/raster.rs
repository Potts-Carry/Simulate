//! Inch-grid rasterisation, boundary extraction, and Felzenszwalb-Huttenlocher exact
//! Euclidean distance transform for WP-3D 3-view silhouette verification.

use glam::Vec2;
use image::{Rgba, RgbaImage};

/// Square-cell raster over a view-plane rectangle (`right`, `up`) in Lockheed inches.
pub(super) struct Grid {
    origin: Vec2,
    res_in: f32,
    pub(super) width: usize,
    pub(super) height: usize,
}

impl Grid {
    /// Covers `min..max` with `res_in`-inch cells plus `margin_in` padding on all sides.
    pub(super) fn covering(min: Vec2, max: Vec2, res_in: f32, margin_in: f32) -> Self {
        let origin = min - Vec2::splat(margin_in);
        let span = max - min + Vec2::splat(2.0 * margin_in);
        Self {
            origin,
            res_in,
            width: (span.x / res_in).ceil() as usize + 1,
            height: (span.y / res_in).ceil() as usize + 1,
        }
    }

    fn to_px(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            (p.x - self.origin.x) / self.res_in,
            self.height as f32 - (p.y - self.origin.y) / self.res_in,
        )
    }

    fn cells(&self) -> usize {
        self.width * self.height
    }
}

/// Fills the union of closed polylines `rings` (each polygon filled independently via
/// even-odd rule so overlapping wing/fuselage/nacelle rings union cleanly without XOR holes).
pub(super) fn fill_rings_union(grid: &Grid, rings: &[Vec<Vec2>]) -> Vec<bool> {
    let mut mask = vec![false; grid.cells()];
    for ring in rings {
        fill_single_ring(grid, ring, &mut mask);
    }
    mask
}

fn fill_single_ring(grid: &Grid, ring: &[Vec2], mask: &mut [bool]) {
    if ring.len() < 3 {
        return;
    }
    let px: Vec<Vec2> = ring.iter().map(|&p| grid.to_px(p)).collect();
    let n = px.len();
    let mut crossings = Vec::new();
    for row in 0..grid.height {
        let yc = row as f32 + 0.5;
        crossings.clear();
        for i in 0..n {
            if let (Some(&a), Some(&b)) = (px.get(i), px.get((i + 1) % n))
                && (a.y <= yc) != (b.y <= yc)
            {
                crossings.push(a.x + (yc - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        crossings.sort_by(f32::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            let x0 = (pair[0] - 0.5).ceil().max(0.0) as usize;
            let x1 = (pair[1] - 0.5).floor();
            if x1 < 0.0 {
                continue;
            }
            let hi = (x1 as usize).min(grid.width.saturating_sub(1));
            for col in x0..=hi {
                if let Some(cell) = mask.get_mut(row * grid.width + col) {
                    *cell = true;
                }
            }
        }
    }
}

/// Marks every cell covered by `tris` plus edge segments so thin silhouettes leave a trace.
pub(super) fn fill_triangles(grid: &Grid, tris: &[[Vec2; 3]]) -> Vec<bool> {
    let mut mask = vec![false; grid.cells()];
    for tri in tris {
        let [a, b, c] = tri.map(|p| grid.to_px(p));
        fill_one_triangle(grid, &mut mask, a, b, c);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            mark_segment(grid, &mut mask, p, q);
        }
    }
    mask
}

fn fill_one_triangle(grid: &Grid, mask: &mut [bool], a: Vec2, b: Vec2, c: Vec2) {
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-9 {
        return;
    }
    let lo = a.min(b).min(c).floor().max(Vec2::ZERO);
    let hi = a.max(b).max(c).ceil();
    let x1 = (hi.x as usize).min(grid.width.saturating_sub(1));
    let y1 = (hi.y as usize).min(grid.height.saturating_sub(1));
    for row in lo.y as usize..=y1 {
        for col in lo.x as usize..=x1 {
            let p = Vec2::new(col as f32 + 0.5, row as f32 + 0.5);
            let w0 = (b - p).perp_dot(c - p) / area;
            let w1 = (c - p).perp_dot(a - p) / area;
            if w0 >= 0.0
                && w1 >= 0.0
                && w0 + w1 <= 1.0
                && let Some(cell) = mask.get_mut(row * grid.width + col)
            {
                *cell = true;
            }
        }
    }
}

fn mark_segment(grid: &Grid, mask: &mut [bool], p: Vec2, q: Vec2) {
    let steps = ((q - p).length() * 2.0).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let s = p.lerp(q, i as f32 / steps as f32);
        if s.x >= 0.0 && s.y >= 0.0 {
            let (cx, cy) = (s.x as usize, s.y as usize);
            if cx < grid.width
                && cy < grid.height
                && let Some(cell) = mask.get_mut(cy * grid.width + cx)
            {
                *cell = true;
            }
        }
    }
}

fn is_set(mask: &[bool], idx: usize) -> bool {
    mask.get(idx).copied().unwrap_or(false)
}

fn boundary(grid: &Grid, mask: &[bool]) -> Vec<bool> {
    let (w, h) = (grid.width, grid.height);
    let mut out = vec![false; mask.len()];
    for row in 0..h {
        for col in 0..w {
            let i = row * w + col;
            let on_edge = col == 0 || row == 0 || col + 1 == w || row + 1 == h;
            let has_empty_nb = !is_set(mask, i.saturating_sub(1))
                || !is_set(mask, i + 1)
                || !is_set(mask, i.saturating_sub(w))
                || !is_set(mask, i + w);
            if is_set(mask, i)
                && (on_edge || has_empty_nb)
                && let Some(cell) = out.get_mut(i)
            {
                *cell = true;
            }
        }
    }
    out
}

fn distance_transform(grid: &Grid, seeds: &[bool]) -> Vec<f64> {
    const FAR: f64 = 1e20;
    let (w, h) = (grid.width, grid.height);
    let mut d: Vec<f64> = seeds.iter().map(|&s| if s { 0.0 } else { FAR }).collect();
    for col in 0..w {
        let column: Vec<f64> = (0..h)
            .map(|row| d.get(row * w + col).copied().unwrap_or(FAR))
            .collect();
        for (row, v) in lower_envelope(&column).into_iter().enumerate() {
            if let Some(cell) = d.get_mut(row * w + col) {
                *cell = v;
            }
        }
    }
    for row in 0..h {
        let start = row * w;
        let end = start + w;
        if let Some(slice) = d.get_mut(start..end) {
            let line = lower_envelope(slice);
            slice.copy_from_slice(&line);
        }
    }
    d
}

fn lower_envelope(f: &[f64]) -> Vec<f64> {
    let n = f.len();
    if n == 0 {
        return Vec::new();
    }
    let (mut v, mut z) = (vec![0_usize; n], vec![0.0_f64; n + 1]);
    let mut k = 0_usize;
    if let Some([z0, z1, ..]) = z.get_mut(..) {
        *z0 = f64::NEG_INFINITY;
        *z1 = f64::INFINITY;
    }
    let cut = |q: usize, p: usize| -> f64 {
        let (qf, pf) = (q as f64, p as f64);
        let fq = f.get(q).copied().unwrap_or(0.0);
        let fp = f.get(p).copied().unwrap_or(0.0);
        ((fq + qf * qf) - (fp + pf * pf)) / (2.0 * (qf - pf))
    };
    for q in 1..n {
        let mut s = cut(q, v.get(k).copied().unwrap_or(0));
        while s <= z.get(k).copied().unwrap_or(f64::NEG_INFINITY) {
            k = k.saturating_sub(1);
            s = cut(q, v.get(k).copied().unwrap_or(0));
        }
        k = k.wrapping_add(1);
        if let Some(vk) = v.get_mut(k) {
            *vk = q;
        }
        if let Some(zk) = z.get_mut(k) {
            *zk = s;
        }
        if let Some(zk1) = z.get_mut(k + 1) {
            *zk1 = f64::INFINITY;
        }
    }
    k = 0;
    (0..n)
        .map(|q| {
            while z.get(k + 1).copied().unwrap_or(f64::INFINITY) < q as f64 {
                k = k.wrapping_add(1);
            }
            let vk = v.get(k).copied().unwrap_or(0);
            let dq = q as f64 - vk as f64;
            dq * dq + f.get(vk).copied().unwrap_or(0.0)
        })
        .collect()
}

/// Overlap and bidirectional Hausdorff / p95 boundary metrics between two silhouettes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Metrics {
    /// Intersection over union of the reference and model silhouettes.
    pub(super) iou: f32,
    /// Maximum boundary-to-boundary deviation, inches.
    pub(super) max_dev_in: f32,
    /// 95th percentile boundary-to-boundary deviation, inches.
    pub(super) p95_dev_in: f32,
}

/// Compares `reference` and `model` binary masks on `grid`.
pub(super) fn compare(grid: &Grid, reference: &[bool], model: &[bool]) -> Metrics {
    let (mut inter, mut union) = (0_usize, 0_usize);
    for (&r, &m) in reference.iter().zip(model) {
        if r && m {
            inter = inter.wrapping_add(1);
        }
        if r || m {
            union = union.wrapping_add(1);
        }
    }
    let (b_ref, b_mod) = (boundary(grid, reference), boundary(grid, model));
    let (d_ref, d_mod) = (
        distance_transform(grid, &b_ref),
        distance_transform(grid, &b_mod),
    );
    let mut devs: Vec<f32> = b_ref
        .iter()
        .zip(&d_mod)
        .chain(b_mod.iter().zip(&d_ref))
        .filter(|&(b, _)| *b)
        .map(|(_, d)| d.sqrt() as f32 * grid.res_in)
        .collect();
    devs.sort_by(f32::total_cmp);
    let pick = |q: f32| {
        if devs.is_empty() {
            return f32::INFINITY;
        }
        let idx = ((devs.len() - 1) as f32 * q).round() as usize;
        devs.get(idx).copied().unwrap_or(f32::INFINITY)
    };
    Metrics {
        iou: inter as f32 / union.max(1) as f32,
        max_dev_in: pick(1.0),
        p95_dev_in: pick(0.95),
    }
}

/// Diagnostic diff PNG: shared grey, reference-only red, model-only blue, reference edge black.
pub(super) fn diff_image(grid: &Grid, reference: &[bool], model: &[bool]) -> RgbaImage {
    let edge = boundary(grid, reference);
    let mut img = RgbaImage::from_pixel(
        grid.width as u32,
        grid.height as u32,
        Rgba([255, 255, 255, 255]),
    );
    for (i, px) in img.pixels_mut().enumerate() {
        *px = match (is_set(reference, i), is_set(model, i), is_set(&edge, i)) {
            (_, _, true) => Rgba([0, 0, 0, 255]),
            (true, true, _) => Rgba([170, 170, 170, 255]),
            (true, false, _) => Rgba([230, 40, 40, 255]),
            (false, true, _) => Rgba([40, 90, 230, 255]),
            (false, false, false) => Rgba([255, 255, 255, 255]),
        };
    }
    img
}
