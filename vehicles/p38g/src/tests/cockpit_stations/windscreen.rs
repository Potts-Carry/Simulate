//! Project from the two surveyed end points through the full fitted
//! length. Testing the rails alone misses a bowed pane between them.

use super::{P38MeshPrim, Vec3, prims};

struct Surface(Vec<[Vec3; 3]>);

impl Surface {
    fn from(assembly: &[P38MeshPrim], name: &str) -> Self {
        let path = format!("/P38g/Canopy/{name}");
        let part = assembly.iter().find(|mesh| mesh.prim_path == path).unwrap();
        let points: Vec<_> = part
            .vertices
            .iter()
            .map(|v| {
                part.rest_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3())
                    .as_vec3()
            })
            .collect();
        Self(
            part.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|triangle| triangle.map(|i| points[i as usize]))
                .collect(),
        )
    }

    fn span(&self, origin: Vec3, normal: Vec3) -> (f32, f32) {
        let mut near = f32::INFINITY;
        let mut far = f32::NEG_INFINITY;
        for &[a, b, c] in &self.0 {
            let u = b - a;
            let v = c - a;
            let d = origin - a;
            let determinant = normal.dot(u.cross(v));
            if determinant.abs() < 1e-11 {
                continue;
            }
            let x = normal.dot(d.cross(v)) / determinant;
            let y = normal.dot(u.cross(d)) / determinant;
            if x >= -1e-5 && y >= -1e-5 && x + y <= 1.00001 {
                let t = -d.dot(u.cross(v)) / determinant;
                near = near.min(t);
                far = far.max(t);
            }
        }
        assert!(near <= far, "no hit at {origin}");
        (near, far)
    }
}

#[test]
fn quarter_lights_meet_the_straight_posts_between_the_retainers() {
    let built = prims();
    let surface = |path| Surface::from(&built, path);
    let glass = surface("Glazing/Windscreen");
    let cap = surface("QuarterPosts");
    let rubber = surface("QuarterPosts/Bedding");
    let channel = surface("QuarterPosts/Channels");
    for side in [-1., 1.] {
        // Photo fit rounded to millimetres. The centreline and both
        // sides of the post must pass through the compressible seal.
        let head = Vec3::new(side * 0.228, 0.3445, 0.845);
        let foot = Vec3::new(side * 0.2115, 0.9122, 0.527);
        let out = Vec3::new(side * 0.60, 0.40, 0.69).normalize();
        let across = (foot - head).cross(out).normalize();
        for k in 1..40 {
            for dx in [-0.011, 0., 0.011] {
                let at = head.lerp(foot, k as f32 / 40.) + dx * across;
                let (g, _) = glass.span(at, out);
                let (a, b) = rubber.span(at, out);
                let (c, _) = cap.span(at, out);
                let (_, d) = channel.span(at, out);
                assert!(
                    g.abs() < 0.0032 && a < g && b > g && d < g && c > g,
                    "{at} {a} {d} {g} {c} {b}"
                );
            }
        }
    }
}
