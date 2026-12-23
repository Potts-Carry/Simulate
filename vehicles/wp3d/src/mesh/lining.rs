//! An inner lining that follows an outer skin, with the skin's own openings and their reveals.

use std::collections::HashMap;

use glam::Vec3;

use super::MeshBuilder;

/// How far inside the skin a reveal starts, so it never shows through the outer face, metres.
const REVEAL_START_M: f32 = 0.003;

/// A position rounded to a tenth of a millimetre, so that touching triangles share corners.
type Corner = [i32; 3];

fn corner(p: Vec3) -> Corner {
    (p * 10_000.0).round().as_ivec3().to_array()
}

impl MeshBuilder {
    /// Copies the skin between the stations `[aft, fore]` (metres), moved `inset_m` along
    /// `inward` and facing in, and closes the edges of its openings back out to the skin.
    pub(crate) fn lining(
        &self,
        inset_m: f32,
        [aft, fore]: [f32; 2],
        inward: impl Fn(Vec3) -> Vec3,
    ) -> Self {
        let mut out = Self::new();
        let mut edges: HashMap<[Corner; 2], (usize, [Vec3; 2])> = HashMap::new();
        for ids in self.indices.as_chunks::<3>().0 {
            let mut at = ids.iter().filter_map(|&i| self.vertices.get(i as usize));
            let (Some(a), Some(b), Some(c)) = (at.next(), at.next(), at.next()) else {
                continue;
            };
            let stations = [a, b, c].map(|v| Vec3::from(v.position).y);
            if stations.iter().all(|&y| y >= fore) || stations.iter().all(|&y| y <= aft) {
                continue;
            }
            let corners = [a, b, c].map(|v| {
                let p = Vec3::from(v.position);
                Vec3::new(p.x, p.y.clamp(aft, fore), p.z)
            });
            let normals = [a, b, c].map(|v| Vec3::from(v.normal));
            let mut placed = corners.iter().zip(normals).map(|(&p, n)| {
                out.push_vertex(p + inward(p) * inset_m, -n, glam::Vec2::new(p.y, p.z))
            });
            let (Some(i), Some(j), Some(k)) = (placed.next(), placed.next(), placed.next()) else {
                continue;
            };
            drop(placed);
            out.push_oriented([i, j, k], -normals.iter().sum::<Vec3>());
            let [pa, pb, pc] = corners;
            for ends in [[pa, pb], [pb, pc], [pc, pa]] {
                let mut key = ends.map(corner);
                key.sort_unstable();
                let seen = edges.entry(key).or_insert((0, ends));
                seen.0 = seen.0.wrapping_add(1);
            }
        }
        let mut free: Vec<_> = edges.into_iter().filter(|(_, (n, _))| *n == 1).collect();
        free.sort_unstable_by_key(|&(key, _)| key);
        for (_, (_, [pa, pb])) in free {
            // The two ends butt against bulkheads.
            if pa.y.max(pb.y) <= aft || pa.y.min(pb.y) >= fore {
                continue;
            }
            let (ia, ib) = (inward(pa), inward(pb));
            let quad = [
                pa + ia * REVEAL_START_M,
                pb + ib * REVEAL_START_M,
                pb + ib * inset_m,
                pa + ia * inset_m,
            ];
            out.polygon(&quad, (pb - pa).cross(ia).normalize_or(Vec3::X));
        }
        out
    }
}
