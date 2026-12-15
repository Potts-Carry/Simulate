//! Turned profiles with returns, such as an inlet lip or a recessed wheel face.

use super::{MeshBuilder, TAU, Vec2, Vec3};

impl MeshBuilder {
    /// Sweep (axial distance, radius) pairs. The profile runs toward the
    /// positive axis on the outside, then back along any inside wall.
    /// A radial test against the axis would invert the return's winding.
    pub(crate) fn revolve(
        &mut self,
        centre: Vec3,
        axis: Vec3,
        profile: &[[f32; 2]],
        segments: u32,
    ) {
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let radial = |i: u32| {
            let (s, c) = (TAU * (i % segments) as f32 / segments as f32).sin_cos();
            u * c + v * s
        };
        let mut distance = 0.0;
        let mut previous = None;
        for (j, &point) in profile.iter().enumerate() {
            let p = Vec2::from(point);
            let before = j.checked_sub(1).and_then(|k| profile.get(k));
            let after = profile.get(j.wrapping_add(1));
            let incoming = before.map_or(Vec2::ZERO, |&a| p - Vec2::from(a));
            let outgoing = after.map_or(Vec2::ZERO, |&b| Vec2::from(b) - p);
            let tangent = incoming.normalize_or_zero() + outgoing.normalize_or_zero();
            distance += incoming.length();
            let start = u32::try_from(self.vertices.len()).unwrap_or(0);
            for i in 0..=segments {
                let r = radial(i);
                let uv = Vec2::new(distance, TAU * p.y * i as f32 / segments as f32);
                let normal = r * tangent.x - axis * tangent.y;
                self.push_vertex(centre + axis * p.x + r * p.y, normal, uv);
                if let Some(base) = previous
                    && i > 0
                {
                    let a = base + i;
                    let b = start + i;
                    let out = r * incoming.x - axis * incoming.y;
                    self.push_oriented([a - 1, a, b], out);
                    self.push_oriented([a - 1, b, b - 1], out);
                }
            }
            previous = Some(start);
        }
    }
}
