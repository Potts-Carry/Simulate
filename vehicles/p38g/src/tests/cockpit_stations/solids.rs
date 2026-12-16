//! Weld duplicate vertices at hard edges to count triangles on each
//! edge. A whole inside-out component can still pass this check, so
//! integrate its signed volume separately from its neighbours.

use super::{P38MeshPrim, prims};
use glam::DVec3;
use std::collections::BTreeMap;

mod switchbox;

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
    for suffix in ["", "/Rivets", "/Clips", "/Line"] {
        check(
            &assembly,
            &format!("/P38g/CockpitInterior/FootwellLiners{suffix}"),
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
    for side in ["Left", "Right"] {
        for piece in ["Cap", "Liner", "Bedding", "Field", "Bead", "Fasteners"] {
            check(&assembly, &format!("/P38g/Canopy/Sash{side}/{piece}"));
        }
    }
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
        ("PortStand", 4),
    ] {
        let root = format!("/P38g/CockpitInterior/{name}");
        let group = assembly.iter().filter(|p| p.prim_path.starts_with(&root));
        assert_eq!(group.clone().count(), count, "{name}");
        group.for_each(outward);
    }
}

#[test]
fn pressure_gauge_has_closed_rings_and_mount() {
    let assembly = prims();
    for suffix in ["", "/Rim", "/Mount", "/Fasteners", "/Flange"] {
        check(&assembly, &format!("/P38g/CockpitInterior/Oxygen{suffix}"));
    }
}

#[test]
fn footway_returns_clear_the_curve_of_the_wheel_well() {
    let assembly = prims();
    let cover = assembly
        .iter()
        .find(|p| p.prim_path.ends_with("/Footways"))
        .unwrap();
    for t in cover.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| {
            let p = cover.vertices[i as usize].position;
            cover
                .rest_to_aircraft
                .transform_point3(DVec3::from(p.map(f64::from)))
                .as_vec3()
        });
        for i in 0..=8 {
            for j in 0..=8 - i {
                let p = a + (b - a) * (i as f32 / 8.) + (c - a) * (j as f32 / 8.);
                let gap = p.z - crate::bays::nose_well_roof(p.x, p.y);
                assert!(gap > 0.017, "{p} over the roof by {gap} m");
            }
        }
    }
}

// Sweeping an individual triangle's bounds along the slide includes
// every intermediate position, even between sampled actuator values.
fn triangle_boxes(part: &P38MeshPrim) -> Vec<(DVec3, DVec3)> {
    let at = |i: u32| {
        part.rest_to_aircraft.transform_point3(DVec3::from(
            part.vertices[i as usize].position.map(f64::from),
        ))
    };
    part.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|ids| {
            let [a, b, c] = ids.map(at);
            (a.min(b).min(c), a.max(b).max(c))
        })
        .collect()
}

#[test]
fn pressure_line_clears_the_entire_port_pedal_stroke() {
    let assembly = prims();
    let pipe = assembly
        .iter()
        .find(|p| p.prim_path.ends_with("/PortStand/Tube"))
        .unwrap();
    let path = triangle_boxes(pipe);
    let lo = path.iter().map(|t| t.0).reduce(DVec3::min).unwrap();
    let hi = path.iter().map(|t| t.1).reduce(DVec3::max).unwrap();
    let mut checked = 0_u32;
    let separation = |d: DVec3, e: DVec3| d.max(e).max(DVec3::ZERO).length_squared();
    let margin = 0.003_f64.powi(2);
    for part in assembly
        .iter()
        .filter(|p| p.prim_path.contains("/RudderPedalLeft"))
    {
        if part.prim_path.ends_with("/Rails") {
            continue;
        }
        assert_eq!(part.control_joints.len(), 1);
        let slide = part.control_joints.first().unwrap();
        assert!(slide.slides && slide.channel == "yaw" && slide.rest == 0.);
        let axis = part
            .rest_to_aircraft
            .transform_vector3(DVec3::from(slide.axis.map(f64::from)));
        let stroke = (axis * f64::from(slide.per_unit)).abs();
        for (a, b) in triangle_boxes(part) {
            let (min, max) = (a - stroke, b + stroke);
            if separation(min - hi, lo - max) > margin {
                continue;
            }
            for &(u, v) in &path {
                assert!(
                    separation(min - v, u - max) > margin,
                    "{} enters the pipe clearance at {u}",
                    part.prim_path
                );
            }
        }
        checked = checked.wrapping_add(1);
    }
    assert_eq!(checked, 4);
}

#[test]
fn reading_lamp_and_flexible_cord_are_closed() {
    let assembly = prims();
    for name in [
        "",
        "/Clamp",
        "/Rim",
        "/Fittings",
        "/Reflector",
        "/Lens",
        "/Gland",
        "/Cable",
        "/Return",
        "/Tail",
        "/Loop",
    ] {
        check(&assembly, &format!("/P38g/CockpitInterior/MapLight{name}"));
    }
}

#[test]
fn starboard_lighting_box_has_through_bores_and_closed_switch_handles() {
    let parts = prims();
    for name in [
        "Box/Case",
        "Box/Plate",
        "Box/Handles",
        "Box/Dimmer",
        "Button",
        "Box/Fittings",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/Lighting{name}"));
    }
}

#[test]
fn receiver_knurls_cradle_and_plug_are_closed() {
    let parts = prims();
    for name in ["Case", "Cover", "Bezels", "Knobs", "Dial", "Cord", "Mount"] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/RangeReceiver/{name}"),
        );
    }
}

#[test]
fn the_radio_head_has_solid_keys_slotted_deck_and_recessed_ports() {
    let parts = prims();
    for key in [
        "Remote", "Deck", "Shade", "Keys", "Metal", "Tabs", "Grip", "Lenses", "Lead", "Brackets",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/Radio{key}"));
    }
}

#[test]
fn flap_quadrant_folding_crank_and_slotted_liners_are_closed() {
    let parts = prims();
    for suffix in [
        "FlapLever",
        "FlapLever/Knob",
        "FlapLever/Stem",
        "FlapLever/Trigger",
        "FlapLever/Wear",
        "FlapGate",
        "FlapGate/Cover",
        "FlapGate/Detents",
        "FlapGate/Sector",
        "FlapGate/Channel",
        "FlapGate/Sheath",
        "RightLiner/Back",
        "RightLiner/Step",
        "RightLiner/Rivets",
        "RightLiner/Line",
        "RightLiner/Straps",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/{suffix}"));
    }
}

#[test]
fn the_moulded_rim_spokes_and_hub_have_no_open_edges() {
    let parts = prims();
    for suffix in ["", "/Boss", "/Spokes"] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/ControlWheel{suffix}"),
        );
    }
}

#[test]
fn the_inclined_upright_and_each_layer_of_the_gaiter_are_closed() {
    let parts = prims();
    for suffix in ["", "/Boot", "/Skirt", "/Clamps"] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/ControlColumn{suffix}"),
        );
    }
}

#[test]
fn the_arm_castings_trim_and_lamp_guards_have_inside_returns() {
    let parts = prims();
    for suffix in [
        "ControlColumn/Arm",
        "ControlColumn/Ferrules",
        "ControlColumn/LampHousing",
        "ControlColumn/LeftLamp/Barrel",
        "ControlColumn/LeftLamp/Foot",
        "ControlColumn/LeftLamp/Cap",
        "ControlColumn/LeftLamp/Filter",
        "ControlColumn/RightLamp/Barrel",
        "ControlColumn/RightLamp/Hardware",
        "ControlColumn/RightLamp/Rim",
        "ControlColumn/RightLamp/Screen",
        "ControlColumn/RightLamp/Filter",
        "AileronTab",
        "AileronTab/Pointer",
        "AileronTab/Bezel",
        "AileronTab/Studs",
        "AileronTab/Track",
        "AileronTab/Scale",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/{suffix}"));
    }
}

#[test]
fn dial_shields_and_split_heads_are_closed() {
    let assembly = prims();
    for piece in ["Shields", "Caps", "AirTemperatureHand"] {
        check(
            &assembly,
            &format!("/P38g/CockpitInterior/InstrumentPanel/Spindles/{piece}"),
        );
    }

    for piece in ["Enamel", "Ferrule"] {
        check(
            &assembly,
            &format!("/P38g/CockpitInterior/InstrumentPanel/Altimeter/{piece}"),
        );
    }
}
