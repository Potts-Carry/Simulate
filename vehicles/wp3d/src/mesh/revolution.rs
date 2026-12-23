//! Turned profiles and tubes for radomes, intake lips, spinners, bezels, and wheels.

use super::{Inside, MeshBuilder, TAU, Vec2, Vec3};

impl MeshBuilder {
    pub(crate) fn tube(&mut self, start: Vec3, end: Vec3, r_start: f32, r_end: f32, sides: u32) {
        let axis = end - start;
        let Some(dir) = axis.try_normalize() else {
            return;
        };
        let (u, v) = orthonormal_basis(dir);
        let n = sides.max(3);
        let ring = |centre: Vec3, radius: f32| -> Vec<Vec3> {
            (0..n)
                .map(|i| {
                    let a = TAU * i as f32 / n as f32;
                    centre + (u * a.cos() + v * a.sin()) * radius
                })
                .collect()
        };
        let ends = [ring(start, r_start), ring(end, r_end)];
        let radius = r_start.min(r_end);
        let (sin, cos) = (TAU / n as f32).sin_cos();
        let area = radius * radius * sin;
        let min = super::MIN_NORMAL_SQUARED.sqrt();
        let centre_fan =
            area > min && area * 2.0 * (1.0 - cos) < min && axis.length() * radius * sin > min;
        self.loft(&ends, !centre_fan, Inside::Axis);
        if centre_fan {
            let [first, last] = ends;
            self.cast_face(&first, start, -dir);
            self.cast_face(&last, end, dir);
        }
    }

    /// Sweeps `(axial_distance, radius)` profile pairs around `axis` through `centre`.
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

fn orthonormal_basis(axis: Vec3) -> (Vec3, Vec3) {
    let seed = if axis.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let u = axis.cross(seed).normalize_or(Vec3::X);
    let v = axis.cross(u).normalize_or(Vec3::Y);
    (u, v)
}
