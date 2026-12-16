//! Weld duplicate vertices at hard edges to count triangles on each
//! edge. A whole inside-out component can still pass this check, so
//! integrate its signed volume separately from its neighbours.

use super::{P38MeshPrim, prims};
use glam::DVec3;
use std::collections::BTreeMap;

type Point = [i32; 3];
type Faces = BTreeMap<(Point, Point), Point>;

fn outward(part: &P38MeshPrim) {
    let name = &part.prim_path;
    let vertices: Vec<_> = part
        .vertices
        .iter()
        .map(|v| {
            part.rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
                .as_vec3()
                .to_array()
                .map(|x| (x * 1e6).round() as i32)
        })
        .collect();
    let mut faces = Faces::new();
    for triangle in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| vertices[i as usize]);
        for (u, v, w) in [(a, b, c), (b, c, a), (c, a, b)] {
            assert!(
                u != v && faces.insert((u, v), w).is_none(),
                "{name} doubles back on {u:?} to {v:?}"
            );
        }
    }
    assert!(!faces.is_empty());
    for &(a, b) in faces.keys() {
        assert!(faces.contains_key(&(b, a)), "{name} open at {a:?} to {b:?}");
    }
    while let Some((&edge, _)) = faces.first_key_value() {
        let v = component(&mut faces, edge);
        assert!(
            v > 0.,
            "{name} inward at {edge:?}, signed volume {v} cubic micrometres"
        );
    }
}

fn component(faces: &mut Faces, edge: (Point, Point)) -> f64 {
    let rel = |p: Point| DVec3::from(p.map(f64::from)) - DVec3::from(edge.0.map(f64::from));
    let mut stack = vec![edge];
    let mut volume = 0.;
    while let Some((a, b)) = stack.pop() {
        let Some(c) = faces.remove(&(a, b)) else {
            continue;
        };
        assert_eq!(faces.remove(&(b, c)), Some(a));
        assert_eq!(faces.remove(&(c, a)), Some(b));
        stack.extend([(b, a), (c, b), (a, c)]);
        volume += rel(a).dot(rel(b).cross(rel(c)));
    }
    volume / 6.
}

fn check(parts: &[P38MeshPrim], path: &str) {
    let part = parts.iter().find(|p| p.prim_path == path).unwrap();
    outward(part);
}

#[test]
fn seat_and_folded_belts_have_closed_outer_surfaces() {
    let assembly = prims();
    for suffix in [
        "",
        "/Hardware",
        "/Runners",
        "/RolledEdge",
        "/Webbing",
        "/Stitching",
        "/PanPlate",
    ] {
        check(
            &assembly,
            &format!("/P38g/CockpitInterior/BucketSeat{suffix}"),
        );
    }
}

#[test]
fn seat_feet_clear_the_arched_roof_of_the_nose_well() {
    let assembly = prims();
    let shoes = assembly
        .iter()
        .find(|p| p.prim_path.ends_with("/BucketSeat/Runners"))
        .unwrap();
    let mut feet = [[false; 2]; 2];
    for triangle in shoes.indices.as_chunks::<3>().0 {
        let points = triangle.map(|i| {
            let p = shoes.vertices[i as usize].position;
            shoes
                .rest_to_aircraft
                .transform_point3(DVec3::from(p.map(f64::from)))
                .as_vec3()
        });
        let [a, b, c] = points;
        for p in [a, a.midpoint(b), (a + b + c) / 3.] {
            let clear = p.z - crate::bays::nose_well_roof(p.x, p.y);
            assert!(clear > 0.009, "seat runner projects into the well at {p}");
            if p.z < -0.13 {
                feet[usize::from(p.x > 0.)][usize::from(p.y > 0.)] = true;
            }
        }
    }
    assert_eq!(feet, [[true; 2]; 2]);
}

#[test]
fn pressed_pedals_and_hollow_slides_are_closed() {
    let assembly = prims();
    for suffix in ["", "/Channels", "/Rivets"] {
        check(
            &assembly,
            &format!("/P38g/CockpitInterior/Footways{suffix}"),
        );
    }
    for side in ["Left", "Right"] {
        for suffix in ["", "/Carriage", "/Hinges", "/Edges", "/Rails"] {
            check(
                &assembly,
                &format!("/P38g/CockpitInterior/RudderPedal{side}{suffix}"),
            );
        }
    }
}

/// Translation along Y makes the minimum Z independent of stroke.
#[test]
fn moving_shoes_stay_above_the_rivets_for_the_entire_rudder_stroke() {
    let assembly = prims();
    let height = |p: &P38MeshPrim| {
        p.vertices
            .iter()
            .map(|v| {
                p.rest_to_aircraft
                    .transform_point3(DVec3::from(v.position.map(f64::from)))
                    .z
            })
            .collect::<Vec<_>>()
    };
    let deck = assembly
        .iter()
        .filter(|p| p.prim_path.contains("/Footways"))
        .flat_map(height)
        .reduce(f64::max)
        .unwrap();
    let mut seen = [false; 2];
    for p in assembly
        .iter()
        .filter(|p| p.prim_path.contains("/RudderPedal"))
    {
        if p.prim_path.ends_with("/Rails") {
            continue;
        }
        assert_eq!(p.control_joints.len(), 1);
        let joint = p.control_joints.first().unwrap();
        assert!(joint.channel == "yaw" && joint.slides);
        let axis = p
            .rest_to_aircraft
            .transform_vector3(DVec3::from(joint.axis.map(f64::from)));
        assert!(axis.z.abs() < 1e-8);
        seen[usize::from(joint.per_unit > 0.)] = true;
        let gap = height(p).into_iter().reduce(f64::min).unwrap() - deck;
        assert!(gap > 0.0015, "{} gap {gap}", p.prim_path);
    }
    assert_eq!(seen, [true, true]);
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
        check(&assembly, &format!("/P38g/Canopy/{part}"));
    }
}

#[test]
fn quadrant_and_trim_controls_have_closed_cast_and_turned_parts() {
    let assembly = prims();
    for (name, count) in [
        ("EngineQuadrant", 23),
        ("ElevatorTabWheel", 4),
        ("GearLever", 2),
        ("FeatherSwitches", 1),
    ] {
        let root = format!("/P38g/CockpitInterior/{name}");
        let group = assembly.iter().filter(|p| p.prim_path.starts_with(&root));
        assert_eq!(group.clone().count(), count, "{name}");
        group.for_each(outward);
    }
}
