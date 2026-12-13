//! Shared full-volume tree meshes in units of crown radius and tree height.
//! Overlapping branches hide the junctions of lobes in oblique views.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vertex {
    position: [f32; 4],
    axis: [f32; 4],
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u16>,
}

impl Mesh {
    pub(super) fn broadleaf(medium: bool) -> Self {
        let mut m = Self::trunk();
        let full = &[
            (0.0, -0.78),
            (0.86, -0.39),
            (1., 0.12),
            (0.66, 0.73),
            (0., 1.),
        ];
        // Keep all five lobes in place as the crown loses a ring.
        let simple = &[(0., -0.78), (0.97, -0.24), (0.89, 0.48), (0., 1.)];
        let (profile, centre, sides): (&[_], _, _) =
            if medium { (simple, 6, 5) } else { (full, 9, 7) };
        m.branch(
            Vec3::new(-0.08, 0.02, 0.79),
            [0.75, 0.23],
            profile,
            centre,
            0.1,
        );
        for i in 0..5 {
            let theta = i as f32 * 2.51;
            let xy = Vec2::from_angle(theta) * 0.57;
            let center = xy.extend(0.60 + i as f32 * 0.033);
            m.branch(center, [0.57, 0.20], profile, sides, theta);
        }
        m
    }

    pub(super) fn fir(medium: bool) -> Self {
        let mut m = Self::trunk();
        let skirt = &[(0., 0.0), (1., -0.21), (0.68, 0.29), (0., 1.)];
        let (tiers, sides) = if medium { (4, 6) } else { (6, 11) };
        for i in 0..tiers {
            let h = if medium {
                i as f32 * (5.0 / 18.0)
            } else {
                i as f32 / 6.0
            };
            let center = Vec3::new(0.0, 0.0, 0.23 + h * 0.72);
            m.branch(
                center,
                [1.0 - 0.79 * h, 0.26 - 0.09 * h],
                skirt,
                sides,
                h * 4.62,
            );
        }
        m
    }

    // A crown of arched, folded fronds. The shader cuts
    // narrow leaflets into the edges, leaving a solid middle rib.
    pub(super) fn palm(medium: bool) -> Self {
        let mut m = Self::default();
        m.branch(
            Vec3::ZERO,
            [0.036, 0.90],
            &[(1.35, -0.14), (0.91, 0.29), (0.75, 0.65), (0.95, 1.0)],
            7,
            -1.0,
        );
        let (fronds, segments, width) = if medium {
            (13, 4, 0.19)
        } else {
            (19, 7, 0.164)
        };
        for i in 0..fronds {
            let pitch = i as f32 / (fronds - 1) as f32;
            let dir = Vec2::from_angle(2.40 * i as f32);
            let side = dir.perp();
            let base = m.vertices.len() as u16;
            for step in 0..=segments {
                let run = f32::from(step) / f32::from(segments);
                let mid = dir * run * (0.67 + pitch * 0.48) + side * (0.11 * run * run);
                let z = 0.89 + run * (0.40 - 0.29 * pitch) - 0.33 * run * run;
                let spread = width * (run * (1.0 - run)).sqrt() * 2.0;
                for across in [-1_f32, 0., 1.] {
                    let p = mid + side * (across * spread);
                    m.vertices.push(Vertex {
                        position: [p.x, p.y, z - 0.31 * spread * across.abs(), 2.],
                        axis: [dir.x, dir.y, run, across],
                    });
                }
                if step > 0 {
                    let start = base + 3 * (step - 1);
                    for a in [start, start + 1] {
                        let b = a + 3;
                        // Rows at the root and tip collapse to a point.
                        if step != 1 {
                            m.indices.extend([a, b, a + 1, a, a + 1, b]);
                        }
                        if step != segments {
                            m.indices.extend([a + 1, b, b + 1, a + 1, b + 1, b]);
                        }
                    }
                }
            }
        }
        m
    }

    pub(super) fn outcrop() -> Self {
        let mut m = Self::default();
        let section = &[
            (0.72, -1.33),
            (1.0, -0.18),
            (0.87, 0.53),
            (0.58, 0.84),
            (0.0, 1.0),
        ];
        m.branch(Vec3::ZERO, [0.85, 1.0], section, 8, 0.93);
        for (x, y, r, h) in [
            (-0.59, 0.62, 0.44, 0.46),
            (0.71, 0.29, 0.60, 0.69),
            (0.12, -0.83, 0.30, 0.35),
        ] {
            m.branch(Vec3::new(x, y, -0.04), [r, h], section, 6, x + 2.0);
        }
        for vertex in &mut m.vertices {
            let [x, y, z, _] = vertex.position;
            vertex.position = [x, y, z, 3.0];
        }
        m
    }

    pub(super) fn distant() -> Self {
        let mut m = Self::default();
        m.branch(
            Vec3::new(0., 0., 0.61),
            [1.12, 0.39],
            &[(0., -1.), (0.94, -0.28), (0.87, 0.42), (0., 1.)],
            6,
            0.0,
        );
        m
    }

    fn trunk() -> Self {
        let mut m = Self::default();
        m.branch(
            Vec3::ZERO,
            [0.042, 0.82],
            &[(1.2, -0.14), (0.8, 0.69), (0., 1.)],
            6,
            -1.,
        );
        m
    }

    fn branch(
        &mut self,
        center: Vec3,
        [r, h]: [f32; 2],
        rings: &[(f32, f32)],
        sides: u16,
        angle: f32,
    ) {
        let base = self.vertices.len() as u16;
        let mut previous_width = 0.;
        for (tier, &(width, lift)) in rings.iter().enumerate() {
            let start = base + tier as u16 * sides;
            for i in 0..sides {
                let phase = angle + std::f32::consts::TAU * f32::from(i) / f32::from(sides);
                let leaf = (phase * 4.0 + tier as f32 * 2.1).sin();
                let dir = Vec2::from_angle(phase + 0.20 * tier as f32);
                let offset = (dir * width * r * (1.0 + 0.14 * leaf))
                    .extend((lift + width * leaf * 0.17) * h);
                self.vertices.push(Vertex {
                    position: (center + offset)
                        .extend(if angle < 0.0 { 0.0 } else { 1.0 })
                        .to_array(),
                    axis: dir.extend(lift).extend(width).to_array(),
                });
                if tier > 0 {
                    let a = start + i;
                    let b = start + (i + 1) % sides;
                    // Omit the zero-area half of each cap. The remaining
                    // triangle keeps its original normal and UV interpolation.
                    if previous_width > 0. {
                        self.indices.extend([a - sides, b - sides, a]);
                    }
                    if width > 0. {
                        self.indices.extend([a, b - sides, b]);
                    }
                }
            }
            previous_width = width;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crown_indices_are_bounded_and_distant_mesh_costs_less() {
        let far = Mesh::distant();
        let trees = |medium| {
            [
                Mesh::broadleaf(medium),
                Mesh::fir(medium),
                Mesh::palm(medium),
            ]
        };
        let nearby = trees(false);
        let middle = trees(true);
        assert_eq!(
            nearby.each_ref().map(|m| m.indices.len() / 3),
            [282, 282, 954]
        );
        assert_eq!(
            middle.each_ref().map(|m| m.indices.len() / 3),
            [142, 114, 354]
        );
        for mesh in nearby.iter().chain(&middle) {
            assert!(mesh.indices.len() > 4 * far.indices.len());
            assert!(
                mesh.vertices
                    .iter()
                    .any(|v| v.position.last() == Some(&0.0))
            );
        }
        for mesh in nearby.iter().chain(&middle).chain(std::iter::once(&far)) {
            assert_eq!(mesh.indices.len() % 3, 0);
            for tri in mesh.indices.as_chunks::<3>().0 {
                let position = |i: u16| mesh.vertices.get(usize::from(i)).map(|v| v.position);
                let [a, b, c] = tri.map(position);
                assert!(a != b && b != c && a != c);
            }
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| usize::from(i) < mesh.vertices.len())
            );
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|n| n.is_finite()))
            );
        }
    }
}
