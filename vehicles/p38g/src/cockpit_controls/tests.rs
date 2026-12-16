use std::collections::BTreeSet;

use glam::{Mat4, Vec3};

use super::cockpit_control_prims;
use crate::mesh::P38PartRole;

/// Every control the flight model commands has a part following it, and only the
/// moving parts carry joints.
#[test]
fn every_commanded_control_moves() {
    let prims = cockpit_control_prims();
    let channels: BTreeSet<&str> = prims
        .iter()
        .flat_map(|p| p.control_joints.iter().map(|j| j.channel))
        .collect();
    let expected = [
        "flap_selector",
        "gear_lever",
        "map_light_aim",
        "mixture_left",
        "mixture_right",
        "pitch",
        "propeller_left",
        "propeller_right",
        "roll",
        "throttle_left",
        "throttle_right",
        "trim_aileron",
        "trim_elevator",
        "trim_rudder",
        "window_left",
        "window_right",
        "yaw",
    ];
    assert_eq!(channels, expected.into_iter().collect());
    for prim in &prims {
        assert_eq!(
            prim.role == P38PartRole::CockpitControl,
            !prim.control_joints.is_empty(),
            "{}",
            prim.prim_path
        );
    }
}

/// The wheel pitches with the column, and rolls about its own hub inside it.
#[test]
fn the_wheel_rides_the_column_and_rolls_about_its_hub() {
    let prims = cockpit_control_prims();
    let wheel = prims
        .iter()
        .find(|p| p.prim_path == "/P38g/CockpitInterior/ControlWheel")
        .expect("control wheel");
    let channels: Vec<&str> = wheel.control_joints.iter().map(|j| j.channel).collect();
    assert_eq!(channels, ["pitch", "roll"]);
    let hub = Vec3::from_array(wheel.control_joints[1].origin_m);
    // Both Lockheed wing views show a clear opening above the upper spokes.
    let ends = wheel
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position) - hub)
        .filter(|p| p.z > 0.065)
        .collect::<Vec<_>>();
    for side in [-1.0, 1.0] {
        assert!(ends.iter().any(|p| p.x * side > 0.145));
    }
    assert!(ends.iter().all(|p| p.x.abs() > 0.135));
    let rim_extent = wheel
        .vertices
        .iter()
        .map(|v| Vec3::from_array(v.position).distance(hub))
        .fold(0.0_f32, f32::max);
    assert!(
        (0.17..0.20).contains(&rim_extent),
        "rim reaches {rim_extent} m"
    );
}

/// The front of the pilot's chest ahead of the design eye. Assumed: the contract
/// seats the eye 7 in ahead of the seat's back line, and a chest about 10 in deep
/// with a parachute harness then stands some 3 in ahead of the eye.
const CHEST_AHEAD_OF_EYE_M: f32 = 0.075;

/// At full forward column the rim stays clear of the panel board, and at full back
/// it stays ahead of the pilot's chest.
#[test]
fn the_wheel_clears_the_panel_and_the_pilot_at_full_travel() {
    let prims = cockpit_control_prims();
    let contract = crate::cockpit_reservation::p38g_cockpit_contract();
    let panel_y = contract.main_instrument_panel.center_m[1];
    let eye_y = contract.design_eyepoint_m[1];
    for prim in prims.iter().filter(|p| {
        p.prim_path
            .starts_with("/P38g/CockpitInterior/ControlWheel")
    }) {
        let joint = |i: usize, value: f32| {
            let j = prim.control_joints[i];
            let origin = Vec3::from_array(j.origin_m);
            Mat4::from_translation(origin)
                * Mat4::from_axis_angle(Vec3::from_array(j.axis), (value - j.rest) * j.per_unit)
                * Mat4::from_translation(-origin)
        };
        for i in -4..=4 {
            for k in -12..=12 {
                let m = joint(0, i as f32 / 4.) * joint(1, k as f32 / 12.);
                for v in &prim.vertices {
                    let p = m.transform_point3(Vec3::from_array(v.position));
                    assert!(
                        p.y < panel_y - 0.15 && p.y > eye_y + CHEST_AHEAD_OF_EYE_M,
                        "{} reaches y {} at {i}/4, {k}/12",
                        prim.prim_path,
                        p.y
                    );
                }
            }
        }
    }
}

/// The two sectors overlap in plan view across X. Bound the swept
/// volume of every grip and check separation along any aircraft axis
/// for all independent combinations of the six inputs.
#[test]
fn all_six_knobs_have_independent_clearance() {
    let knobs: Vec<_> = cockpit_control_prims()
        .into_iter()
        .filter(|p| p.prim_path.contains("/EngineQuadrant/") && p.prim_path.ends_with("/Knob"))
        .map(|p| {
            let j = p.control_joints[0];
            assert!(!j.slides);
            let origin = Vec3::from(j.origin_m);
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = Vec3::splat(f32::NEG_INFINITY);
            let mut radius = 0_f32;
            let frame = p.rest_to_aircraft.as_mat4();
            for k in 0..=32 {
                let angle = (k as f32 / 32. - j.rest) * j.per_unit;
                let r = glam::Quat::from_axis_angle(Vec3::from(j.axis), angle);
                for v in &p.vertices {
                    let rel = Vec3::from(v.position) - origin;
                    radius = radius.max(rel.length());
                    let q = frame.transform_point3(origin + r * rel);
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
            // Sagitta bounds excursions between successive rotations.
            let margin = Vec3::splat(radius * (1. - (j.per_unit / 64.).cos()));
            (j.channel, lo - margin, hi + margin)
        })
        .collect();
    assert_eq!(knobs.len(), 6);
    for (i, &(a, lo, hi)) in knobs.iter().enumerate() {
        for &(b, min, max) in knobs.iter().skip(i + 1) {
            let gap = (min - hi).max(lo - max).max_element();
            assert!(gap > 0.001, "{a} to {b} separation {gap}");
        }
    }
}

#[test]
fn canvas_collar_surrounds_the_inclined_column() {
    let parts = cockpit_control_prims();
    let boot = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/ControlColumn/Boot"))
        .unwrap();
    let column = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/ControlColumn"))
        .unwrap();
    assert_eq!(boot.control_joints, column.control_joints);
    let rake = glam::Quat::from_rotation_x(0.148);
    let axis = Vec3::new(0.26368, 0.501, 0.207);
    let frame = |p| rake * (Vec3::from_array(p) - axis) - Vec3::Y * 0.028575;
    let cloth = boot
        .vertices
        .iter()
        .map(|v| frame(v.position))
        .collect::<Vec<_>>();
    let mut edge = 0;
    for p in cloth.iter().filter(|p| p.z > -0.3319) {
        let d = (p.truncate().abs() - glam::Vec2::splat(0.01905))
            .max(glam::Vec2::ZERO)
            .length();
        assert!((0.009..0.011).contains(&d), "{p} at {d}");
        edge += 1;
    }
    assert_eq!(edge, 2 * 49);
    let rim = column
        .vertices
        .iter()
        .map(|v| frame(v.position))
        .filter(|p| (p.z + 0.3318).abs() < 1e-5)
        .collect::<Vec<_>>();
    assert_eq!(rim.len(), 49);
    for p in rim {
        let above = cloth
            .iter()
            .filter(|v| (v.z - p.z).abs() < 1e-5)
            .filter(|v| v.truncate().length() > p.truncate().length())
            .any(|v| v.distance(p) < 0.0015);
        assert!(above, "uncovered rim point {p}");
    }
}

/// The pedestal and the moving crank follow the rise over the nose
/// wheel. The tub keeps 12 mm above the nominal arch at its stations.
#[test]
fn pedestal_and_crank_vertices_stay_above_the_wheel_well() {
    let mut count = 0;
    for part in cockpit_control_prims()
        .into_iter()
        .filter(|p| p.prim_path.contains("/Pedestal") || p.prim_path.contains("/RudderTab"))
    {
        let joint = part.control_joints.first();
        let span = if joint.is_some() { 128 } else { 0 };
        let frame = part.rest_to_aircraft.as_mat4();
        for i in 0..=span {
            let value = i as f32 / 64. - 1.;
            for v in &part.vertices {
                let mut p = Vec3::from(v.position);
                if let Some(j) = joint {
                    let o = Vec3::from(j.origin_m);
                    let q = glam::Quat::from_axis_angle(
                        Vec3::from(j.axis),
                        (value - j.rest) * j.per_unit,
                    );
                    p = o + q * (p - o);
                }
                let v = frame.transform_point3(p);
                let gap = v.z - crate::bays::nose_well_roof(v.x, v.y);
                assert!(
                    gap >= 0.012,
                    "{} reaches {v}, clearance {gap} at {value}",
                    part.prim_path
                );
            }
        }
        count += part.vertices.len();
    }
    assert!(count > 0);
}

#[test]
fn red_enamel_continues_down_the_throttle_straps_only() {
    let prims = cockpit_control_prims();
    for side in ["left", "right"] {
        for channel in ["throttle", "mixture", "propeller"] {
            let path = format!("/EngineQuadrant/{channel}_{side}");
            let find = |part: &str| {
                let suffix = format!("{path}{part}");
                prims
                    .iter()
                    .find(|p| p.prim_path.ends_with(&suffix))
                    .unwrap()
            };
            let grip = find("/Knob");
            let strap = find("/Wear");
            let [r, g, b] = grip.material.diffuse_rgb;
            if channel == "throttle" {
                assert!(r > 0.25 && r > 6. * g.max(b), "{path}");
                assert_eq!(grip.material.diffuse_rgb, strap.material.diffuse_rgb);
                assert!(strap.material.metallic < 0.15);
                assert!(grip.material.roughness < 0.32);
            } else {
                assert!(r.max(g).max(b) < 0.04, "{path}");
                assert!(strap.material.metallic > 0.65);
            }
        }
    }
}
