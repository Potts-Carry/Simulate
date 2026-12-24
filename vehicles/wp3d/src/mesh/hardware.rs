//! Small castings, switches, fasteners, conduits, and curved stencil plates.

use std::f32::consts::{FRAC_PI_2, PI};

use super::{Inside, MeshBuilder, Vec2, Vec3};

impl MeshBuilder {
    /// Low-domed machine screw head, slotted where it is large enough for the slot to show.
    pub(crate) fn screw(&mut self, base: Vec3, normal: Vec3, radius: f32, angle: f32) {
        if (0.0024..0.0036).contains(&radius) {
            let crown = base + normal * (0.4 * radius);
            self.tube(base, crown, radius, 0.72 * radius, 7);
            return;
        }
        let steps = if radius < 0.0014 {
            4
        } else if radius < 0.0016 {
            6
        } else {
            8
        };
        let (s, c) = angle.sin_cos();
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let along = (u * c + v * s) * radius;
        let across = normal.cross(along);
        let height = normal * radius;
        self.tube(
            base - height * 0.045,
            base + height * 0.18,
            radius,
            radius,
            14,
        );
        for side in [-1.0, 1.0] {
            let half = |z, r: f32| {
                let offset = (0.12 / r).asin();
                (0..=steps)
                    .map(|i| {
                        let (sn, cs) =
                            (offset + (PI - 2.0 * offset) * (i as f32 / steps as f32)).sin_cos();
                        base + height * z + (along * cs + across * sn * side) * r
                    })
                    .collect()
            };
            let rings = [half(0.18, 1.0), half(0.37, 0.89), half(0.47, 0.62)];
            self.loft(&rings, false, Inside::Axis);
            for (row, sign) in [(rings.first(), -1.0), (rings.last(), 1.0)] {
                if let Some(rim) = row
                    && let Some(mid) = super::row_centroid(row)
                {
                    self.cast_face(rim, mid, sign * normal);
                }
            }
        }
    }

    /// Beveled rounded-corner rectangular casting or rack bezel.
    pub(crate) fn casting(&mut self, centre: Vec3, u: Vec3, v: Vec3, w: Vec3, radius: f32) {
        let radius = radius.min(0.95 * u.length().min(v.length()));
        let bevel = (0.40 * radius).min(0.6 * w.length()).min(0.0025);
        let small = u.length().max(v.length()) < 0.012;
        let steps = (1..=if small { 1 } else { 4 })
            .rev()
            .find(|&count| {
                let t = FRAC_PI_2 / count as f32;
                let chord = 2.0 * (radius - 0.29 * bevel) * (t * 0.5).sin();
                0.39 * bevel * chord > super::MIN_NORMAL_SQUARED.sqrt()
            })
            .unwrap_or(1);
        let x = u.normalize_or(Vec3::X);
        let y = v.normalize_or(Vec3::Z);
        let normal = w.normalize_or(Vec3::Y);
        let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        let boundary = |along, inset| {
            let base = centre + normal * along;
            let mut row = Vec::with_capacity(20);
            for (j, (a, b)) in corners.into_iter().enumerate() {
                let p = base + a * (u - radius * x) + b * (v - radius * y);
                for i in 0..=steps {
                    let (s, c) = (FRAC_PI_2 * (j as f32 + i as f32 / steps as f32)).sin_cos();
                    row.push(p + (x * c + y * s) * (radius - inset));
                }
            }
            row
        };
        let d = w.length();
        let mut rings = vec![
            boundary(-d, bevel),
            boundary(-d + bevel, 0.0),
            boundary(d - bevel, 0.0),
            boundary(d, bevel),
        ];
        if !small {
            rings.insert(1, boundary(-d + bevel * 0.29, bevel * 0.29));
            rings.insert(4, boundary(d - bevel * 0.29, bevel * 0.29));
        }
        self.loft(&rings, false, Inside::Axis);
        for (row, side) in [(rings.first(), -1.0), (rings.last(), 1.0)] {
            if let Some(row) = row {
                let direction = u.cross(v).normalize_or(normal);
                let axis = if normal.dot(direction) < 0.0 {
                    -direction
                } else {
                    direction
                };
                self.cast_face(row, centre + side * w, side * axis);
            }
        }
    }

    /// Caps a star-shaped ring around a visible interior centre.
    pub(crate) fn cast_face(&mut self, row: &[Vec3], centre: Vec3, outward: Vec3) {
        let mid = self.push_vertex(centre, outward, Vec2::ZERO);
        let rim = row
            .iter()
            .map(|&v| self.push_vertex(v, outward, Vec2::ZERO))
            .collect::<Vec<_>>();
        for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
            self.push_oriented([mid, a, b], outward);
        }
    }

    /// Sweeps a continuous round conduit along `points` using parallel-transport frames. One
    /// that ends where it began is a closed ring without a joint.
    pub(crate) fn conduit(&mut self, points: &[Vec3], r: f32, sides: u32) {
        let count = points.len();
        let closed = count > 3
            && points
                .first()
                .zip(points.last())
                .is_some_and(|(a, b)| a.distance(*b) < 1e-5);
        let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(count);
        for (i, &p) in points.iter().enumerate() {
            let (before, after) = match i {
                _ if closed && (i == 0 || i.wrapping_add(1) == count) => (count - 2, 1),
                _ => (i.saturating_sub(1), i.wrapping_add(1)),
            };
            let a = points.get(before).copied().unwrap_or(p);
            let b = points.get(after).copied().unwrap_or(p);
            let axis = (b - a).normalize_or(Vec3::Y);
            // Turned with the axis: projecting it instead loses it round a square corner.
            let side = frames.last().map_or_else(
                || axis.any_orthonormal_vector(),
                |&(was, side)| glam::Quat::from_rotation_arc(was, axis) * side,
            );
            frames.push((axis, side));
        }
        // Carried round a bent ring the frame comes back turned: spread that over the ring.
        let twist = match (frames.first(), frames.last()) {
            (Some(&(axis, from)), Some(&(_, to))) if closed => {
                axis.dot(to.cross(from)).atan2(to.dot(from))
            }
            _ => 0.0,
        };
        let rings: Vec<Vec<Vec3>> = points
            .iter()
            .zip(&frames)
            .enumerate()
            .map(|(i, (&p, &(axis, side)))| {
                let turned = twist * i as f32 / count.saturating_sub(1).max(1) as f32;
                let v = axis.cross(side);
                (0..sides)
                    .map(|j| {
                        let (s, c) = (2.0 * PI * j as f32 / sides as f32 + turned).sin_cos();
                        p + (side * c + v * s) * r
                    })
                    .collect()
            })
            .collect();
        let start = self.vertex_count();
        self.loft(&rings, false, Inside::Axis);
        if closed {
            self.weld_ends(start, sides as usize + 1);
        } else if let ([start, next, ..], [.., prev, end], Some(first), Some(last)) =
            (points, points, rings.first(), rings.last())
        {
            self.polygon(first, *start - *next);
            self.polygon(last, *end - *prev);
        }
    }

    /// Retaining nut, washer, and rounded bat of a panel toggle switch.
    pub(crate) fn toggle(&mut self, base: Vec3, n: Vec3, lean: Vec3, scale: f32) {
        let d = (n + lean).normalize_or(n);
        let z = n * scale;
        self.tube(
            base - z * 0.0008,
            base + z * 0.0013,
            0.008 * scale,
            0.008 * scale,
            12,
        );
        self.tube(
            base + z * 0.0013,
            base + z * 0.004,
            0.0068 * scale,
            0.0068 * scale,
            6,
        );
        let section = [
            [0.0, 0.0030],
            [0.002, 0.0018],
            [0.008, 0.0018],
            [0.018, 0.0029],
            [0.0198, 0.0019],
            [0.0203, 0.0],
        ]
        .map(|[h, r]| [h * scale, r * scale]);
        self.revolve(base + z * 0.004, d, &section, 9);
    }

    /// Straight knurled perimeter for trim wheels and autopilot turn knobs.
    pub(crate) fn fluted(&mut self, base: Vec3, n: Vec3, r: f32, depth: f32, count: usize) {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let h = (r * 0.09).min(depth * 0.28);
        let rings = [(0.0, 0.90), (h, 1.0), (depth - h, 1.0), (depth, 0.89)]
            .into_iter()
            .map(|(d, f)| {
                (0..2 * count)
                    .map(|i| {
                        let (s, c) = (PI * i as f32 / count as f32).sin_cos();
                        let k = if i % 2 == 0 { 0.942 } else { 1.0 };
                        base + n * d + (u * s + v * c) * (r * f * k)
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        self.loft(&rings, false, Inside::Axis);
        if let (Some(back), Some(front)) = (rings.first(), rings.last()) {
            self.cast_face(back, base, -n);
            self.cast_face(front, base + n * depth, n);
        }
    }
}

/// Smoothly interpolates surveyed 3D points without overshoot at tight bends.
pub(crate) fn fair_curve(points: &[Vec3], subdivisions: usize) -> Vec<Vec3> {
    let mut out = Vec::new();
    let slope = |i: usize, p: Vec3| {
        let a = points.get(i.saturating_sub(1)).copied().unwrap_or(p);
        let b = points.get(i.wrapping_add(1)).copied().unwrap_or(p);
        ((p - a).normalize_or_zero() + (b - p).normalize_or_zero()).normalize_or_zero()
    };
    for (i, pair) in points.windows(2).enumerate() {
        if let &[a, b] = pair {
            let m = slope(i, a);
            let n = slope(i.wrapping_add(1), b);
            for j in 0..subdivisions {
                let t = j as f32 / subdivisions as f32;
                let tangent = m * (1.0 - t) - n * t;
                out.push(
                    a.lerp(b, t * t * (3.0 - 2.0 * t)) + tangent * (a.distance(b) * t * (1.0 - t)),
                );
            }
        }
    }
    out.extend(points.last().copied());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ring bent out of its plane, as a window frame on a round hull is.
    #[test]
    fn a_closed_conduit_meets_itself_without_a_step() {
        const SIDES: u32 = 9;
        let ring: Vec<Vec3> = (0..=40_u32)
            .map(|i| {
                let a = 2.0 * PI * (i % 40) as f32 / 40.0;
                let bend = 0.07 * (2.0 * a + 0.4).sin() + 0.03 * (3.0 * a).cos();
                Vec3::new(bend, 0.2 * a.cos(), 0.3 * a.sin())
            })
            .collect();
        let mut mesh = MeshBuilder::new();
        mesh.conduit(&ring, 0.01, SIDES);
        let columns = SIDES as usize + 1;
        assert_eq!(mesh.vertices.len(), ring.len() * columns, "no end caps");
        let first = mesh.vertices.iter().take(columns);
        let last = mesh.vertices.iter().skip(40 * columns);
        for (a, b) in first.zip(last) {
            let apart = Vec3::from_array(a.position).distance(Vec3::from_array(b.position));
            assert!(apart < 2e-5, "{apart} m");
            assert_eq!(a.normal, b.normal);
        }
    }
}
