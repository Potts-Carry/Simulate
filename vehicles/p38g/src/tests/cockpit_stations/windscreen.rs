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

    #[track_caller]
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
                // A line through the rim can also hit the opposite side.
                if t.abs() > 0.018 {
                    continue;
                }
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

#[test]
fn both_legs_of_the_fixed_lights_land_in_the_bedding_under_the_caps() {
    let built = prims();
    let seal = Surface::from(&built, "Retainers/Bedding");
    let cap = Surface::from(&built, "Retainers");
    for name in ["Windscreen", "Rear"] {
        let panel = format!("Glazing/{name}");
        let shell = Surface::from(&built, &panel);
        let part = built
            .iter()
            .find(|part| part.prim_path.ends_with(&panel))
            .unwrap();
        let rings = part
            .vertices
            .as_chunks::<{ crate::canopy::FULL_BOW_STEPS + 1 }>()
            .0
            .iter();
        let point = |v: &crate::mesh::P38MeshVertex| {
            part.rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3()
        };
        for side in [-1., 1.] {
            let mut row: Vec<_> = rings
                .clone()
                .map(|ring| {
                    let mut iter = ring.iter().map(point);
                    if side < 0. {
                        (iter.next().unwrap(), iter.nth(1).unwrap())
                    } else {
                        (iter.next_back().unwrap(), iter.nth_back(1).unwrap())
                    }
                })
                .collect();
            if name == "Rear" {
                row.reverse();
            }
            let sign = if name == "Rear" { -side } else { side };
            for pair in row.windows(2).skip(1) {
                let &[(a, b), (c, d)] = pair else {
                    continue;
                };
                let path = (c - a).normalize();
                let normal = (b - a + d - c).cross(path).normalize() * sign;
                let into = path.cross(normal) * sign;
                for t in [0.25, 0.75] {
                    // Start just inside the pane. A ray exactly on its cut
                    // can fall on either side of the triangle boundary.
                    for step in [0.0015, 0.006, 0.010] {
                        let p = a.lerp(c, t) + into * step;
                        let (_, surface) = shell.span(p, normal);
                        let (inside, lip) = seal.span(p, normal);
                        let (base, top) = cap.span(p, normal);
                        assert!(
                            inside <= surface && surface < base && base <= lip && lip < top,
                            "{panel} {p} bedding {inside}..{lip}, cap {base}..{top}, glass {surface}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn hood_faces_are_consistently_wound_through_the_side_folds() {
    let parts = prims();
    let hood = parts
        .iter()
        .find(|part| part.prim_path.ends_with("/InstrumentHood/Sheet"))
        .unwrap();
    let mut edges = std::collections::BTreeSet::new();
    for &[a, b, c] in hood.indices.as_chunks::<3>().0 {
        for edge in [(a, b), (b, c), (c, a)] {
            assert!(edges.insert(edge), "hood reverses at {edge:?}");
        }
        let [p, q, r] = [a, b, c].map(|i| Vec3::from(hood.vertices[i as usize].position));
        assert!((q - p).cross(r - p).length_squared() > 1e-17);
    }
    assert!(!edges.is_empty());
}

#[test]
fn the_stowed_stay_is_inside_the_closed_hood() {
    let parts = prims();
    for path in ["OpenBrace/Sleeve", "OpenBrace/Link"] {
        let arm = parts
            .iter()
            .find(|part| part.prim_path.ends_with(path))
            .unwrap();
        for v in &arm.vertices {
            let p = arm
                .rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3();
            assert!(
                p.x <= crate::gondola_half_width_at(p.y, p.z),
                "{path} at {p}"
            );
        }
    }
}

/// A centroid can sit outside a folded profile. Check the complete solid,
/// welding the repeated vertices on the two sides of each sharp fold.
#[test]
fn frame_and_fitting_solids_share_each_edge_in_opposite_directions() {
    let assembly = prims();
    for part in [
        "InteriorFrames",
        "HatchFrames",
        "HatchFrames/Retainer",
        "HatchFrames/Heads",
        "Receivers",
        "RearGlazingRibs",
        "QuarterPosts",
        "QuarterPosts/Bedding",
        "QuarterPosts/Channels",
        "QuarterPosts/CapScrews",
        "ForwardBow/Bead",
        "ForwardBow/Reveal",
        "ForwardBow/Heads",
        "ForwardBow/Weatherstrip",
        "BowHardware",
        "CrownPull",
        "Castings",
        "Linkage",
        "Grommets",
        "HeatCable",
        "OuterTabs",
        "BrowPad",
        "BrowPadMounts",
        "OpenBrace/Link",
        "OpenBrace/Sleeve",
        "LatchLeft/Handle",
        "LatchRight/Handle",
        "BulletproofWindshield",
        "ArmorGlassFrame",
        "ArmorGlassFrame/Edges",
        "ArmorGlassFrame/Left",
        "ArmorGlassFrame/Right",
        "ArmorGlassFrame/Shelf",
        "ArmorGlassFrame/Rails",
        "ArmorGlassFrame/Beads",
        "ArmorGlassFrame/Bedding",
    ] {
        let surface = Surface::from(&assembly, part);
        let mut seen = std::collections::BTreeSet::new();
        for face in surface.0 {
            let [a, b, c] = face.map(|p| p.to_array().map(|v| (v * 1e6).round() as i32));
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(
                    edge.0 != edge.1 && seen.insert(edge),
                    "{part} doubles back on {edge:?}"
                );
            }
        }
        assert!(!seen.is_empty());
        for &(a, b) in &seen {
            assert!(seen.contains(&(b, a)), "{part} open at {a:?} to {b:?}");
        }
    }
}
