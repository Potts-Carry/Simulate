//! Bounding-volume hierarchy over an airframe's triangles for occlusion and window rays.

use glam::Vec3;

/// Triangles per leaf; small leaves keep the short rays' traversal shallow.
const LEAF_SIZE: usize = 4;
/// Slabs surveyed along each axis for the best splitting plane.
const BINS: usize = 16;
/// Depth past which nodes split at the median, so that no tree outgrows the stack.
const SURVEYED_DEPTH: usize = 40;
/// Traversal stack depth: the surveyed levels and the halvings of a `u32` count.
const STACK_DEPTH: usize = 80;

/// One triangle in the aircraft frame.
#[derive(Clone, Copy, Debug)]
pub(in crate::usd_aircraft) struct Triangle {
    pub(in crate::usd_aircraft) a: Vec3,
    pub(in crate::usd_aircraft) b: Vec3,
    pub(in crate::usd_aircraft) c: Vec3,
    /// The caller's own number for this triangle; the hierarchy reorders them.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the offline cabin-light bake")
    )]
    pub(in crate::usd_aircraft) id: u32,
}

impl Triangle {
    fn centroid(&self) -> Vec3 {
        (self.a + self.b + self.c) / 3.0
    }

    /// Two-sided Möller–Trumbore distance along `dir` to the triangle, when within `t_max`;
    /// airframe skins are open sheets, so either face occludes.
    fn hit(&self, origin: Vec3, dir: Vec3, t_max: f32) -> Option<f32> {
        let e1 = self.b - self.a;
        let e2 = self.c - self.a;
        let p = dir.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        let s = origin - self.a;
        let u = s.dot(p) * inv;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = s.cross(e1);
        let v = dir.dot(q) * inv;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let t = e2.dot(q) * inv;
        (t > 0.0 && t < t_max).then_some(t)
    }
}

#[derive(Clone, Copy, Debug)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first triangle; interior: index of the right child (the left follows).
    first: u32,
    /// Triangles in a leaf, `0` for an interior node.
    count: u32,
}

/// Flattened hierarchy; triangles are reordered so each leaf is a range.
pub(in crate::usd_aircraft) struct Bvh {
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
}

impl Bvh {
    pub(in crate::usd_aircraft) fn new(mut triangles: Vec<Triangle>) -> Self {
        let mut nodes = Vec::with_capacity(triangles.len() / LEAF_SIZE * 2 + 1);
        if !triangles.is_empty() {
            build(&mut nodes, &mut triangles, 0, 0);
        }
        Self { nodes, triangles }
    }

    /// Distance to the nearest triangle along `dir` within `t_max`, if any.
    pub(in crate::usd_aircraft) fn nearest_hit(
        &self,
        origin: Vec3,
        dir: Vec3,
        t_max: f32,
    ) -> Option<f32> {
        self.nearest(origin, dir, t_max).map(|(t, _)| t)
    }

    /// Distance to the nearest triangle along `dir` within `t_max`, and that triangle.
    pub(in crate::usd_aircraft) fn nearest(
        &self,
        origin: Vec3,
        dir: Vec3,
        t_max: f32,
    ) -> Option<(f32, &Triangle)> {
        let inv_dir = dir.recip();
        let mut best = t_max;
        let mut found = None;
        let mut stack = [0_u32; STACK_DEPTH];
        let mut depth = 1_usize;
        while let Some(next) = depth.checked_sub(1) {
            depth = next;
            let Some(&index) = stack.get(depth) else {
                continue;
            };
            let Some(node) = self.nodes.get(index as usize) else {
                continue;
            };
            if entry(node, origin, inv_dir, best).is_none() {
                continue;
            }
            if node.count > 0 {
                let start = node.first as usize;
                let end = start.saturating_add(node.count as usize);
                for triangle in self.triangles.get(start..end).unwrap_or(&[]) {
                    if let Some(t) = triangle.hit(origin, dir, best) {
                        best = t;
                        found = Some((t, triangle));
                    }
                }
                continue;
            }
            // The nearer child goes on top, so its hits cut the farther one short.
            let reached = |child: u32| {
                let node = self.nodes.get(child as usize)?;
                entry(node, origin, inv_dir, best).map(|near| (child, near))
            };
            let [a, b] = [node.first, index.wrapping_add(1)].map(reached);
            let nearer_first = matches!((a, b), (Some((_, a)), Some((_, b))) if a < b);
            let order = if nearer_first { [b, a] } else { [a, b] };
            for (child, _) in order.into_iter().flatten() {
                if let Some(slot) = stack.get_mut(depth) {
                    *slot = child;
                    depth = depth.wrapping_add(1);
                }
            }
        }
        found
    }
}

/// An axis-aligned box that grows over what it is given.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    const EMPTY: Self = Self {
        min: Vec3::INFINITY,
        max: Vec3::NEG_INFINITY,
    };

    fn of(triangle: &Triangle) -> Self {
        let Triangle { a, b, c, .. } = triangle;
        Self {
            min: a.min(*b).min(*c),
            max: a.max(*b).max(*c),
        }
    }

    fn join(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Half the surface area: how likely a ray is to enter the box.
    fn half_area(self) -> f32 {
        let d = (self.max - self.min).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
}

/// Builds the subtree over `triangles`, which start at `start` in the whole list, and
/// returns its node index.
fn build(nodes: &mut Vec<Node>, triangles: &mut [Triangle], start: usize, depth: usize) -> u32 {
    let index = u32::try_from(nodes.len()).unwrap_or(u32::MAX);
    let bounds = triangles
        .iter()
        .map(Bounds::of)
        .fold(Bounds::EMPTY, Bounds::join);
    let count = triangles.len();
    nodes.push(Node {
        min: bounds.min,
        max: bounds.max,
        first: u32::try_from(start).unwrap_or(u32::MAX),
        count: u32::try_from(count).unwrap_or(u32::MAX),
    });
    if count <= LEAF_SIZE {
        return index;
    }
    let mid = Some(depth)
        .filter(|depth| *depth < SURVEYED_DEPTH)
        .and_then(|_| split_by_area(triangles))
        .unwrap_or_else(|| split_in_half(triangles));
    let (left, right) = triangles.split_at_mut(mid);
    build(nodes, left, start, depth.saturating_add(1));
    let right = build(
        nodes,
        right,
        start.saturating_add(mid),
        depth.saturating_add(1),
    );
    if let Some(node) = nodes.get_mut(index as usize) {
        node.first = right;
        node.count = 0;
    }
    index
}

/// Splits along the axis and plane that make a ray's visit cheapest (the surface-area
/// heuristic over [`BINS`] slabs), and returns the length of the first part. `None` when the
/// centroids coincide or no plane separates them.
fn split_by_area(triangles: &mut [Triangle]) -> Option<usize> {
    let centres = triangles
        .iter()
        .map(Triangle::centroid)
        .fold(Bounds::EMPTY, |b, c| b.join(Bounds { min: c, max: c }));
    let extent = centres.max - centres.min;
    let bin = |triangle: &Triangle, axis: u8| {
        let along = component(triangle.centroid() - centres.min, axis) / component(extent, axis);
        ((along * BINS as f32) as usize).min(BINS - 1)
    };
    let (_, axis, last) = (0..3_u8)
        .filter(|axis| component(extent, *axis) > 1e-6)
        .filter_map(|axis| {
            let mut slabs = [(Bounds::EMPTY, 0_usize); BINS];
            for triangle in triangles.iter() {
                if let Some((bounds, count)) = slabs.get_mut(bin(triangle, axis)) {
                    *bounds = bounds.join(Bounds::of(triangle));
                    *count = count.saturating_add(1);
                }
            }
            cheapest_plane(&slabs).map(|(cost, last)| (cost, axis, last))
        })
        .min_by(|(a, ..), (b, ..)| a.total_cmp(b))?;
    triangles.sort_unstable_by_key(|triangle| bin(triangle, axis) > last);
    let mid = triangles.partition_point(|triangle| bin(triangle, axis) <= last);
    (mid > 0 && mid < triangles.len()).then_some(mid)
}

/// Cost of the best plane between slabs, and the last slab before it.
fn cheapest_plane(slabs: &[(Bounds, usize); BINS]) -> Option<(f32, usize)> {
    let cost = |slabs: &[(Bounds, usize)]| {
        let (bounds, count) = slabs
            .iter()
            .fold((Bounds::EMPTY, 0_usize), |(b, n), (bounds, count)| {
                (b.join(*bounds), n.saturating_add(*count))
            });
        (count > 0).then(|| bounds.half_area() * count as f32)
    };
    (0..BINS.saturating_sub(1))
        .filter_map(|last| {
            let (before, after) = slabs.split_at_checked(last.saturating_add(1))?;
            Some((cost(before)? + cost(after)?, last))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
}

/// Splits at the median along the longest side.
fn split_in_half(triangles: &mut [Triangle]) -> usize {
    let bounds = triangles
        .iter()
        .map(Bounds::of)
        .fold(Bounds::EMPTY, Bounds::join);
    let extent = bounds.max - bounds.min;
    let axis: u8 = if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    };
    let mid = triangles.len() / 2;
    triangles.select_nth_unstable_by(mid, |p, q| {
        component(p.centroid(), axis).total_cmp(&component(q.centroid(), axis))
    });
    mid
}

fn component(v: Vec3, axis: u8) -> f32 {
    match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

/// Where the ray enters the node's box, if it does before `t_max`.
fn entry(node: &Node, origin: Vec3, inv_dir: Vec3, t_max: f32) -> Option<f32> {
    let t0 = (node.min - origin) * inv_dir;
    let t1 = (node.max - origin) * inv_dir;
    let near = t0.min(t1).max_element().max(0.0);
    let far = t0.max(t1).min_element().min(t_max);
    (near <= far).then_some(near)
}
