//! Panel breaks as line sets in drawing units, with a grid for finding the
//! nearest break to a point of the skin quickly.

use std::collections::BTreeMap;

use glam::Vec2;

/// The nearest break to a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    /// Distance to the break, inches.
    pub(crate) distance_in: f32,
    /// Distance along the break's polyline from its start, inches; rivets
    /// are spaced on it.
    pub(crate) along_in: f32,
    /// Direction of increasing path length, independent of which side the point is on.
    pub(crate) along: Vec2,
    /// Unit direction in the table's axes (scaled to inches) from the break
    /// toward the point.
    pub(crate) away: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    line: u32,
    a: Vec2,
    b: Vec2,
    /// Length of the polyline before `a`, inches.
    start: f32,
}

/// The breaks of one table, bucketed by grid cell.
#[derive(Clone, Debug)]
pub(crate) struct LineSet {
    segments: Vec<Segment>,
    cell: Vec2,
    grid: BTreeMap<(i32, i32), Vec<u32>>,
}

impl LineSet {
    /// The breaks of `table`, bucketed in cells of `cell` table units (each
    /// at least the reach of a break's seam and rivet rows).
    pub(crate) fn new(table: &[&[[f32; 2]]], cell: Vec2) -> Self {
        Self::projected(table, cell, |p| Some(Vec2::from(p)))
    }

    /// Map into physical inches before accumulating rivet pitch along each polyline.
    pub(crate) fn projected(
        table: &[&[[f32; 2]]],
        cell: Vec2,
        project: impl Fn([f32; 2]) -> Option<Vec2>,
    ) -> Self {
        let mut segments = Vec::new();
        for (index, line) in table.iter().enumerate() {
            let id = u32::try_from(index).unwrap_or(u32::MAX);
            let mut start = 0.0;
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
        for (index, s) in segments.iter().enumerate() {
            let lo = (s.a.min(s.b) / cell).floor();
            let hi = (s.a.max(s.b) / cell).floor();
            for x in lo.x as i32..=hi.x as i32 {
                for y in lo.y as i32..=hi.y as i32 {
                    grid.entry((x, y))
                        .or_default()
                        .push(u32::try_from(index).unwrap_or(0));
                }
            }
        }
        Self {
            segments,
            cell,
            grid,
        }
    }

    /// The first break a ray from `p` along the axis direction `dir` (unit
    /// `±x` or `±y`) crosses within `cells` grid cells, if any.
    pub(crate) fn bound(&self, p: Vec2, dir: Vec2, cells: i32) -> Option<u32> {
        let c = (p / self.cell).floor();
        let step = (
            dir.x.signum() * f32::from(dir.x != 0.0),
            dir.y.signum() * f32::from(dir.y != 0.0),
        );
        let mut best: Option<(f32, u32)> = None;
        for k in 0..=cells {
            let key = (
                c.x as i32 + step.0 as i32 * k,
                c.y as i32 + step.1 as i32 * k,
            );
            for &index in self.grid.get(&key).into_iter().flatten() {
                let Some(s) = self.segments.get(index as usize) else {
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

    /// The nearest break within one neighbouring cell, in inches.
    pub(crate) fn nearest(&self, p: Vec2) -> Option<Hit> {
        let c = (p / self.cell).floor();
        let mut best: Option<Hit> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let key = (c.x as i32 + dx, c.y as i32 + dy);
                for &index in self.grid.get(&key).into_iter().flatten() {
                    let Some(s) = self.segments.get(index as usize) else {
                        continue;
                    };
                    let (a, b) = (s.a, s.b);
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    let closest = a + ab * t;
                    let distance = p.distance(closest);
                    if best.is_none_or(|h| distance < h.distance_in) {
                        best = Some(Hit {
                            distance_in: distance,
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
