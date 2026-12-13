//! Shoreline segment extraction and point-to-shoreline distance field (metres).

use std::collections::BTreeMap;

use super::super::mvt::WaterPolygon;
const CLIP_EPS: f64 = 1.0e-5;
const SEARCH_M: f32 = 128.0;
// Retain the vector source's buffered geometry. A beach on the far
// side of a tile edge still shapes the waves on this side.
const HALO: f64 = 1.0 / 64.0;

type Edge = [f32; 4];
type Sample = ([f64; 2], f32);

fn midpoint([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> [f64; 2] {
    [(ax + bx) * 0.5, (ay + by) * 0.5]
}

/// Spatial bins keep small inlets and secondary island edges. Skipping
/// every nth segment produces gaps on exactly the most detailed coasts.
pub(in crate::water) struct Shore {
    bins: BTreeMap<(i32, i32), Vec<Edge>>,
    tile_m: f32,
}

impl Shore {
    pub(in crate::water) fn new(tile_m: f64, polygons: &[WaterPolygon]) -> Self {
        Self::from_rings(
            tile_m,
            polygons.iter().flat_map(|poly| {
                std::iter::once(&poly.exterior)
                    .chain(&poly.holes)
                    .map(|ring| (ring.as_slice(), poly.extent))
            }),
        )
    }

    pub(in crate::water) fn from_rings<'a>(
        tile_m: f64,
        rings: impl Iterator<Item = (&'a [[f64; 2]], f64)>,
    ) -> Self {
        let mut grid = Self {
            bins: BTreeMap::new(),
            tile_m: tile_m as f32,
        };
        let mut raw = Vec::new();
        for (ring, extent) in rings {
            collect_ring_segments(ring, extent.max(1.0).recip(), &mut raw);
        }
        for [[ax, ay], [bx, by]] in raw {
            let edge = [ax, ay, bx, by].map(|v| v as f32 * grid.tile_m);
            let [x0, y0, x1, y1] = edge.map(cell);
            for y in y0.min(y1) - 1..=y0.max(y1) + 1 {
                for x in x0.min(x1) - 1..=x0.max(x1) + 1 {
                    grid.bins.entry((x, y)).or_default().push(edge);
                }
            }
        }
        grid
    }

    pub(in crate::water) fn distance(&self, uv: [f64; 2]) -> f32 {
        let [x, y] = uv.map(|v| v as f32 * self.tile_m);
        self.bins
            .get(&(cell(x), cell(y)))
            .map_or(SEARCH_M, |edges| min_shore_dist_m(x, y, edges))
    }

    /// Resolve distance changes near shore without subdividing the ocean.
    /// A long, thin ear from triangulation can otherwise stretch a two-metre
    /// surf band hundreds of metres across a bay.
    pub(super) fn refine(&self, tri: [[f64; 2]; 3], out: &mut Vec<[[f64; 2]; 3]>) {
        if self.bins.is_empty() {
            out.push(tri);
            return;
        }
        self.split(tri.map(|p| (p, self.distance(p))), 6, out);
    }

    fn split(&self, tri: [Sample; 3], depth: u8, out: &mut Vec<[[f64; 2]; 3]>) {
        let [a, b, c] = tri;
        if depth == 0 || a.1.min(b.1).min(c.1) >= SEARCH_M {
            out.push(tri.map(|v| v.0));
            return;
        }
        // Split the worst interpolated edge. The same error test on
        // either side keeps adjacent facets aligned at the waterline.
        let mut candidate = None;
        let mut score = 1.0;
        for (u, v, opposite) in [(a, b, c), (b, c, a), (c, a, b)] {
            let mid = midpoint(u.0, v.0);
            let distance = self.distance(mid);
            let near = u.1.min(v.1).min(distance);
            if near > 55.0 {
                continue;
            }
            let error = (distance - 0.5 * (u.1 + v.1)).abs() / (1.4 + 0.20 * near);
            if error > score {
                candidate = Some((u, v, opposite, (mid, distance)));
                score = error;
            }
        }
        if let Some((u, v, opposite, mid)) = candidate {
            self.split([u, mid, opposite], depth - 1, out);
            self.split([mid, v, opposite], depth - 1, out);
        } else if a.1.max(b.1).max(c.1) < 3.0 {
            // A triangular pond has no interior edge to bisect.
            let [[ax, ay], [bx, by], [cx, cy]] = tri.map(|v| v.0);
            let p = [(ax + bx + cx) / 3.0, (ay + by + cy) / 3.0];
            let d = self.distance(p);
            if d > 2.0 {
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    self.split([u, v, (p, d)], depth - 1, out);
                }
            } else {
                out.push(tri.map(|v| v.0));
            }
        } else {
            out.push(tri.map(|v| v.0));
        }
    }
}

fn cell(p: f32) -> i32 {
    (p / SEARCH_M).floor() as i32
}

pub(super) fn collect_ring_segments(ring: &[[f64; 2]], inv: f64, out: &mut Vec<[[f64; 2]; 2]>) {
    let n = ring.len();
    if n < 2 {
        return;
    }
    for i in 0..n {
        let j = i.wrapping_add(1) % n;
        let (Some(&a_raw), Some(&b_raw)) = (ring.get(i), ring.get(j)) else {
            continue;
        };
        let a = a_raw.map(|v| v * inv);
        let b = b_raw.map(|v| v * inv);
        if let Some([ca @ [ax, ay], cb @ [bx, by]]) = clip_to_buffer(a, b)
            && !is_tile_clip_edge(ca, cb)
            && (ax - bx).hypot(ay - by) > 1e-6
        {
            out.push([ca, cb]);
        }
    }
}

fn is_tile_clip_edge(a: [f64; 2], b: [f64; 2]) -> bool {
    a.into_iter()
        .zip(b)
        .any(|(x, y)| (x - y).abs() <= CLIP_EPS && (x <= CLIP_EPS || x >= 1.0 - CLIP_EPS))
}

fn clip_to_buffer([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> Option<[[f64; 2]; 2]> {
    let dx = bx - ax;
    let dy = by - ay;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in [
        (-dx, ax + HALO),
        (dx, 1.0 + HALO - ax),
        (-dy, ay + HALO),
        (dy, 1.0 + HALO - ay),
    ] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    Some([[ax + t0 * dx, ay + t0 * dy], [ax + t1 * dx, ay + t1 * dy]])
}

/// Distance in metres to the nearest segment in a single spatial bin.
fn min_shore_dist_m(px: f32, py: f32, segs: &[Edge]) -> f32 {
    let mut best_d2 = SEARCH_M * SEARCH_M;
    for &[x0, y0, x1, y1] in segs {
        let vx = x1 - x0;
        let vy = y1 - y0;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 1e-6 {
            (((px - x0) * vx + (py - y0) * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = px - (x0 + vx * t);
        let dy = py - (y0 + vy * t);
        let d2 = dx * dx + dy * dy;
        if d2 < best_d2 {
            best_d2 = d2;
        }
    }
    best_d2.sqrt().min(SEARCH_M)
}

pub(super) fn clip_triangle_to_unit_box(tri: [[f64; 2]; 3]) -> Vec<[f64; 2]> {
    let mut poly = tri.to_vec();
    for edge in 0..4_u8 {
        poly = clip_against_box_edge(&poly, edge);
        if poly.is_empty() {
            break;
        }
    }
    poly
}

fn clip_against_box_edge(poly: &[[f64; 2]], edge: u8) -> Vec<[f64; 2]> {
    let inside = |p: [f64; 2]| -> bool {
        match edge {
            0 => p[0] >= 0.0,
            1 => p[0] <= 1.0,
            2 => p[1] >= 0.0,
            _ => p[1] <= 1.0,
        }
    };
    let intersect = |a: [f64; 2], b: [f64; 2]| -> [f64; 2] {
        match edge {
            0 | 1 => {
                let x = if edge == 0 { 0.0 } else { 1.0 };
                let dx = b[0] - a[0];
                let t = if dx.abs() > 1e-12 {
                    (x - a[0]) / dx
                } else {
                    0.0
                };
                [x, a[1] + t * (b[1] - a[1])]
            }
            _ => {
                let y = if edge == 2 { 0.0 } else { 1.0 };
                let dy = b[1] - a[1];
                let t = if dy.abs() > 1e-12 {
                    (y - a[1]) / dy
                } else {
                    0.0
                };
                [a[0] + t * (b[0] - a[0]), y]
            }
        }
    };

    let n = poly.len();
    let mut out = Vec::with_capacity(n.saturating_add(1));
    for i in 0..n {
        let Some(&curr) = poly.get(i) else {
            continue;
        };
        let prev_i = if i == 0 {
            n.wrapping_sub(1)
        } else {
            i.wrapping_sub(1)
        };
        let Some(&prev) = poly.get(prev_i) else {
            continue;
        };
        let curr_in = inside(curr);
        let prev_in = inside(prev);
        if curr_in {
            if !prev_in {
                out.push(intersect(prev, curr));
            }
            out.push(curr);
        } else if prev_in {
            out.push(intersect(prev, curr));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_shore_continues_across_a_tile_edge() {
        // Both sides of the seam see the same headland extending south-west.
        let segment = [[0.91, 0.46], [1.012, 0.505]];
        let adjacent = segment.map(|[x, y]| [x - 1.0, y]);
        let west = Shore::from_rings(4000.0, std::iter::once((segment.as_slice(), 1.0)));
        let east = Shore::from_rings(4000.0, std::iter::once((adjacent.as_slice(), 1.0)));
        let left = west.distance([1.0, 0.514]);
        let right = east.distance([0.0, 0.514]);
        assert!((40.0..56.0).contains(&left));
        assert!((left - right).abs() < 0.001);
    }

    #[test]
    fn buffered_open_sea_has_no_invented_shore() {
        let sea = [
            [-64.0, -64.0],
            [4160.0, -64.0],
            [4160.0, 4160.0],
            [-64.0, 4160.0],
        ];
        let shore = Shore::from_rings(4000.0, std::iter::once((sea.as_slice(), 4096.0)));
        assert_eq!(shore.distance([1.0, 0.5]), SEARCH_M);
        assert_eq!(shore.distance([0.0, 0.0]), SEARCH_M);
    }

    #[test]
    fn long_triangles_keep_the_surf_at_the_shoreline() {
        let sea = WaterPolygon {
            ocean: true,
            exterior: vec![[10.0, -2.0], [101.0, -2.0], [101.0, 102.0], [10.0, 102.0]],
            holes: Vec::new(),
            extent: 100.0,
        };
        let shore = Shore::new(4000.0, &[sea]);
        let mut faces = Vec::new();
        shore.refine([[0.1, 0.25], [0.35, 0.26], [0.1, 0.27]], &mut faces);
        assert!(!faces.is_empty());
        for [a, b, c] in faces {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                if shore.distance(u).min(shore.distance(v)) < 2.0 {
                    let d = shore.distance(midpoint(u, v));
                    let linear = 0.5 * (shore.distance(u) + shore.distance(v));
                    assert!(
                        (d - linear).abs() <= 1.5,
                        "interpolated {linear} instead of {d}"
                    );
                }
            }
        }
    }
}
