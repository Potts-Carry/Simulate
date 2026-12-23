//! Spatial-hashed panel seam polylines in drawing inches for O(1) nearest-seam
//! distance queries and enclosed-panel raycast identification.

use std::collections::BTreeMap;

use glam::Vec2;

/// Nearest panel break to a queried surface point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    /// Shortest distance to the seam, inches.
    pub(crate) distance_in: f32,
    /// Cumulative arc-length along the polyline from its start, inches.
    pub(crate) along_in: f32,
    /// Unit tangent along the polyline.
    pub(crate) along: Vec2,
    /// Unit direction from the seam toward the queried point.
    pub(crate) away: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    line: u32,
    a: Vec2,
    b: Vec2,
    start: f32,
}

/// Grid-accelerated collection of 2D panel break polylines in drawing inches.
#[derive(Clone, Debug)]
pub(crate) struct LineSet {
    segments: Vec<Segment>,
    cell: Vec2,
    grid: BTreeMap<(i32, i32), Vec<u32>>,
}

impl LineSet {
    /// Builds a [`LineSet`] directly from 2D inch polylines.
    pub(crate) fn new(table: &[&[[f32; 2]]], cell: Vec2) -> Self {
        Self::projected(table, cell, |p| Some(Vec2::from(p)))
    }

    /// Projects polylines into physical inches before accumulating arc length
    /// and inserting segments into the spatial hash grid.
    pub(crate) fn projected(
        table: &[&[[f32; 2]]],
        cell: Vec2,
        project: impl Fn([f32; 2]) -> Option<Vec2>,
    ) -> Self {
        let mut segments = Vec::new();
        for (index, line) in table.iter().enumerate() {
            let id = u32::try_from(index).unwrap_or(u32::MAX);
            let mut start = 0.0_f32;
            for pair in line.windows(2) {
                let (Some(&a), Some(&b)) = (pair.first(), pair.get(1)) else {
                    continue;
                };
                let (Some(a), Some(b)) = (project(a), project(b)) else {
                    continue;
                };
                if a == b {
                    continue;
                }
                segments.push(Segment {
                    line: id,
                    a,
                    b,
                    start,
                });
                start += a.distance(b);
            }
        }
        let mut grid: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for (index, seg) in segments.iter().enumerate() {
            let lo = (seg.a.min(seg.b) / cell).floor();
            let hi = (seg.a.max(seg.b) / cell).floor();
            let seg_idx = u32::try_from(index).unwrap_or(0);
            for gx in lo.x as i32..=hi.x as i32 {
                for gy in lo.y as i32..=hi.y as i32 {
                    grid.entry((gx, gy)).or_default().push(seg_idx);
                }
            }
        }
        Self {
            segments,
            cell,
            grid,
        }
    }

    /// Finds the first break hit by a ray from `p` along axis direction `dir`
    /// (`±X` or `±Y`) within `cells` grid steps.
    pub(crate) fn bound(&self, p: Vec2, dir: Vec2, cells: i32) -> Option<u32> {
        let c = (p / self.cell).floor();
        let step_x = if dir.x == 0.0 {
            0
        } else {
            dir.x.signum() as i32
        };
        let step_y = if dir.y == 0.0 {
            0
        } else {
            dir.y.signum() as i32
        };
        let mut best: Option<(f32, u32)> = None;
        for k in 0..=cells {
            let key = (c.x as i32 + step_x * k, c.y as i32 + step_y * k);
            for &idx in self.grid.get(&key).into_iter().flatten() {
                let Some(s) = self.segments.get(idx as usize) else {
                    continue;
                };
                let ab = s.b - s.a;
                let denom = dir.perp_dot(ab);
                if denom.abs() < 1e-9 {
                    continue;
                }
                let ap = s.a - p;
                let t = ap.perp_dot(ab) / denom;
                let u = ap.perp_dot(dir) / denom;
                if t > 0.0 && (0.0..=1.0).contains(&u) && best.is_none_or(|(bt, _)| t < bt) {
                    best = Some((t, s.line));
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(_, line)| line)
    }

    /// Finds the nearest seam segment within the 3x3 neighbourhood of cells around `p`.
    pub(crate) fn nearest(&self, p: Vec2) -> Option<Hit> {
        let c = (p / self.cell).floor();
        let mut best: Option<Hit> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let key = (c.x as i32 + dx, c.y as i32 + dy);
                for &idx in self.grid.get(&key).into_iter().flatten() {
                    let Some(s) = self.segments.get(idx as usize) else {
                        continue;
                    };
                    let ab = s.b - s.a;
                    let t = ((p - s.a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    let closest = s.a + ab * t;
                    let dist = p.distance(closest);
                    if best.is_none_or(|h| dist < h.distance_in) {
                        best = Some(Hit {
                            distance_in: dist,
                            along_in: s.start + t * ab.length(),
                            along: ab.normalize_or_zero(),
                            away: (p - closest)
                                .try_normalize()
                                .unwrap_or(ab.perp().normalize_or_zero()),
                        });
                    }
                }
            }
        }
        best
    }
}
