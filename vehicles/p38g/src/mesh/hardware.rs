//! Small castings and turned fittings. All half-axes are in aircraft metres.

use std::f32::consts::{FRAC_PI_2, PI};

use super::{Inside, MeshBuilder, Vec2, Vec3};

impl MeshBuilder {
    /// Slotted, low-domed screw. Each cheek returns to the slot floor so
    /// reflections break at the recess even when the head fills the frame.
    pub(crate) fn screw(&mut self, base: Vec3, normal: Vec3, radius: f32, angle: f32) {
        // Keep the little shoulder triangles above the triangle area cutoff.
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
                            (offset + (PI - 2. * offset) * (i as f32 / steps as f32)).sin_cos();
                        base + height * z + (along * cs + across * sn * side) * r
                    })
                    .collect()
            };
            let rings = [half(0.18, 1.), half(0.37, 0.89), half(0.47, 0.62)];
            self.loft(&rings, false, Inside::Axis);
            for (row, sign) in [(rings.first(), -1.), (rings.last(), 1.)] {
                if let Some(rim) = row
                    && let Some(mid) = super::row_centroid(row)
                {
                    self.cast_face(rim, mid, sign * normal);
                }
            }
        }
    }

    /// Rounded rectangular extrusion. A small edge roll picks up the change
    /// of plane without making a sheet-metal lid look like a pillow.
    pub(crate) fn casting(&mut self, centre: Vec3, u: Vec3, v: Vec3, w: Vec3, radius: f32) {
        let radius = radius.min(0.95 * u.length().min(v.length()));
        let bevel = (0.40 * radius).min(0.6 * w.length()).min(0.0025);
        // With a shallow roll the narrowest band spans only 0.41
        // bevels. Coarsen the corner until the band has a viable chord.
        let steps = (2..=4)
            .rev()
            .find(|&count| {
                let t = FRAC_PI_2 / count as f32;
                let chord = 2. * (radius - 0.29 * bevel) * (t * 0.5).sin();
                0.39 * bevel * chord > super::MIN_NORMAL_SQUARED.sqrt()
            })
            .unwrap_or(1);
        let x = u.normalize_or(Vec3::X);
        let y = v.normalize_or(Vec3::Z);
        let normal = w.normalize_or(Vec3::Y);
        let corners = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)];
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
        let rings = [
            boundary(-d, bevel),
            boundary(-d + bevel * 0.29, bevel * 0.29),
            boundary(-d + bevel, 0.),
            boundary(d - bevel, 0.),
            boundary(d - bevel * 0.29, bevel * 0.29),
            boundary(d, bevel),
        ];
        self.loft(&rings, false, Inside::Axis);
        // A fan starting on the corner arc can make triangles too
        // thin to survive the mesh area cutoff. Start at the centre.
        for (row, side) in [(rings.first(), -1.), (rings.last(), 1.)] {
            if let Some(row) = row {
                let direction = u.cross(v).normalize_or(normal);
                let axis = if normal.dot(direction) < 0. {
                    -direction
                } else {
                    direction
                };
                self.cast_face(row, centre + side * w, side * axis);
            }
        }
    }

    /// Cap a star-shaped ring around a centre visible from its whole rim.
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
}

/// Interpolate the surveyed points, reducing overshoot at tight bends with
/// adjacent chord directions. Both attachment points are retained exactly.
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
                let tangent = m * (1. - t) - n * t;
                out.push(
                    a.lerp(b, t * t * (3. - 2. * t)) + tangent * (a.distance(b) * t * (1. - t)),
                );
            }
        }
    }
    out.extend(points.last().copied());
    out
}

impl MeshBuilder {
    /// A continuous round section for cables, seals and bent tubing. Project
    /// the transverse direction onto each new tangent plane to avoid twists.
    pub(crate) fn conduit(&mut self, points: &[Vec3], r: f32, sides: u32) {
        let mut rings = Vec::with_capacity(points.len());
        let mut side = Vec3::ZERO;
        for (i, &p) in points.iter().enumerate() {
            let a = points.get(i.saturating_sub(1)).copied().unwrap_or(p);
            let b = points.get(i.wrapping_add(1)).copied().unwrap_or(p);
            let axis = (b - a).normalize_or(Vec3::Y);
            side = (side - axis * axis.dot(side)).normalize_or(axis.any_orthonormal_vector());
            let v = axis.cross(side);
            rings.push(
                (0..sides)
                    .map(|j| {
                        let (s, c) = (2. * PI * j as f32 / sides as f32).sin_cos();
                        p + (side * c + v * s) * r
                    })
                    .collect(),
            );
        }
        self.loft(&rings, false, Inside::Axis);
        // At the ends of a horseshoe the chord points across the caps.
        // Only the two local tangents give the outward directions.
        if let ([start, next, ..], [.., prev, end], Some(first), Some(last)) =
            (points, points, rings.first(), rings.last())
        {
            self.polygon(first, *start - *next);
            self.polygon(last, *end - *prev);
        }
    }
}
impl MeshBuilder {
    /// Retaining nut, washer and rounded bat of a panel toggle. The bat
    /// leans in the plane of the detent, independently of the panel rake.
    pub(crate) fn toggle(&mut self, base: Vec3, n: Vec3, lean: Vec3, scale: f32) {
        let d = (n + lean).normalize_or(n);
        let z = n * scale;
        self.tube(
            base - z * 0.0008,
            base + z * 0.0013,
            0.008 * scale,
            0.008 * scale,
            20,
        );
        self.tube(
            base + z * 0.0013,
            base + z * 0.004,
            0.0068 * scale,
            0.0068 * scale,
            6,
        );
        self.tube(
            base + z * 0.004,
            base + z * 0.006,
            0.0046 * scale,
            0.0042 * scale,
            16,
        );
        let section = [
            [0., 0.],
            [0., 0.0017],
            [0.008, 0.0017],
            [0.013, 0.0026],
            [0.018, 0.0029],
            [0.019, 0.0026],
            [0.020, 0.0015],
            [0.0203, 0.],
        ]
        .map(|[h, r]| [h * scale, r * scale]);
        self.revolve(base + z * 0.004, d, &section, 14);
    }

    /// Straight knurl cut into the perimeter of an adjustment wheel.
    pub(crate) fn fluted(&mut self, base: Vec3, n: Vec3, r: f32, depth: f32, count: usize) {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let h = (r * 0.09).min(depth * 0.28);
        let rings = [(0., 0.90), (h, 1.), (depth - h, 1.), (depth, 0.89)]
            .into_iter()
            .map(|(d, f)| {
                (0..2 * count)
                    .map(|i| {
                        let (s, c) = (PI * i as f32 / count as f32).sin_cos();
                        let k = if i % 2 == 0 { 0.942 } else { 1. };
                        base + n * d + (u * s + v * c) * (r * f * k)
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        // The knurled outline is concave. The hub can see the entire rim,
        // whereas a fan from any tooth cuts through neighbouring teeth.
        self.loft(&rings, false, Inside::Axis);
        if let (Some(back), Some(front)) = (rings.first(), rings.last()) {
            self.cast_face(back, base, -n);
            self.cast_face(front, base + n * depth, n);
        }
    }
}

/// Direction of curvature relative to the printed baseline.
pub(crate) enum PrintBend {
    Along(f32),
    Across(f32),
    /// In the plane of a circular plate. Negative below the centre.
    Arc(f32),
}

impl MeshBuilder {
    /// Subdivide in the direction of curvature. Keep the first
    /// four corners in label order so the atlas sees the entire print area.
    pub(crate) fn stencil(&mut self, centre: Vec3, half: Vec3, up: Vec3, bend: PrintBend) {
        let n = half.cross(up).normalize();
        let (radius, curve) = match bend {
            PrintBend::Across(r) => (r, up.normalize()),
            PrintBend::Along(r) | PrintBend::Arc(r) => (r, half.normalize()),
        };
        let corner = |u: f32, v: f32, mesh: &mut Self| {
            let flat = half * (2. * u - 1.) + up * (1. - 2. * v);
            let offset = flat.dot(curve);
            if matches!(bend, PrintBend::Arc(_)) {
                let y = up.normalize();
                let (s, c) = (offset / radius).sin_cos();
                let p = centre - y * radius + (y * c + curve * s) * (radius + flat.dot(y));
                return mesh.push_vertex(p, n, Vec2::new(u, v));
            }
            let h = (radius * radius - offset * offset).max(0.).sqrt();
            let outward = (curve * offset + n * h).normalize();
            mesh.push_vertex(centre + flat + n * (h - radius), outward, Vec2::new(u, v))
        };
        let a = corner(0., 0., self);
        let b = corner(1., 0., self);
        let c = corner(1., 1., self);
        let d = corner(0., 1., self);
        let (mut previous, last) = match bend {
            PrintBend::Across(_) => ([a, b], [d, c]),
            PrintBend::Along(_) | PrintBend::Arc(_) => ([a, d], [b, c]),
        };
        for j in 1..=24 {
            let [p, q] = previous;
            let t = j as f32 / 24.;
            let [s, r] = if j == 24 {
                last
            } else {
                match bend {
                    PrintBend::Across(_) => [corner(0., t, self), corner(1., t, self)],
                    PrintBend::Along(_) | PrintBend::Arc(_) => {
                        [corner(t, 0., self), corner(t, 1., self)]
                    }
                }
            };
            self.push_oriented([p, q, r], n);
            self.push_oriented([p, r, s], n);
            previous = [s, r];
        }
    }
}
