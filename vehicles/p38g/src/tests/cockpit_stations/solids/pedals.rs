//! The lowest point of the heel is inside the yaw interval.
//! Bound each vertex arc and the faces between them, including
//! positions between the commands sent to the renderer.

use super::{DVec3, P38MeshPrim, check, prims};
use glam::DQuat;

#[test]
fn the_heel_roll_tread_hangers_and_bored_bearings_are_closed() {
    let parts = prims();
    for suffix in ["", "/Channels", "/Rivets"] {
        check(&parts, &format!("/P38g/CockpitInterior/Footways{suffix}"));
    }
    for suffix in ["", "/Rivets", "/Clips", "/Line"] {
        check(
            &parts,
            &format!("/P38g/CockpitInterior/FootwellLiners{suffix}"),
        );
    }
    check(&parts, "/P38g/CockpitInterior/PedalBracket");
    for side in ["Left", "Right"] {
        for suffix in [
            "",
            "/Links",
            "/Inboard",
            "/Outboard",
            "/Hinges",
            "/Bead",
            "/Edges",
            "/Bearings",
        ] {
            check(
                &parts,
                &format!("/P38g/CockpitInterior/RudderPedal{side}{suffix}"),
            );
        }
    }
}

fn points(part: &P38MeshPrim) -> Vec<DVec3> {
    part.vertices
        .iter()
        .map(|v| {
            part.rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        })
        .collect()
}

fn pendulum(p: &P38MeshPrim) -> (DVec3, f64) {
    assert_eq!(p.control_joints.len(), 1);
    let j = p.control_joints.first().unwrap();
    assert!(!j.slides && j.channel == "yaw" && j.rest == 0.);
    let axis = p
        .rest_to_aircraft
        .transform_vector3(DVec3::from(j.axis.map(f64::from)));
    assert!(axis.abs_diff_eq(DVec3::X, 1e-7));
    let origin = p
        .rest_to_aircraft
        .transform_point3(DVec3::from(j.origin_m.map(f64::from)));
    assert!((origin.y - 0.8322).abs() < 0.0001 && (origin.z - 0.04075).abs() < 0.0002);
    let swing = f64::from(j.per_unit);
    assert!((swing.to_degrees().abs() - 23.5).abs() < 1e-4);
    assert_eq!(swing > 0., p.prim_path.contains("Right"));
    (origin, swing.abs())
}

#[test]
fn both_pedals_stay_above_the_highest_deck_rivet_through_full_travel() {
    let parts = prims();
    let level = parts
        .iter()
        .filter(|p| p.prim_path.contains("/Footways"))
        .flat_map(points)
        .map(|p| p.z)
        .reduce(f64::max)
        .unwrap();
    let mut n = 0_u32;
    for part in parts
        .iter()
        .filter(|p| p.prim_path.contains("/RudderPedal"))
    {
        if part.prim_path.ends_with("/Bearings") {
            assert!(part.control_joints.is_empty());
            continue;
        }
        let (centre, _) = pendulum(part);
        // Even rotating all the way to vertical must clear the walk.
        let lowest = points(part)
            .into_iter()
            .map(|v| centre.z - (v.y - centre.y).hypot(v.z - centre.z))
            .reduce(f64::min)
            .unwrap();
        assert!(
            lowest - level > 0.0015,
            "{} min clearance {}",
            part.prim_path,
            lowest - level
        );
        n = n.wrapping_add(1);
    }
    assert_eq!(n, 14);
}

type Bounds = (DVec3, DVec3);

fn faces<'a>(part: &'a P38MeshPrim, points: &'a [DVec3]) -> impl Iterator<Item = Bounds> + 'a {
    part.indices.as_chunks::<3>().0.iter().map(move |face| {
        let [a, b, c] = face.map(|i| points[i as usize]);
        (a.min(b).min(c), a.max(b).max(c))
    })
}

fn separation(a: Bounds, b: Bounds) -> f64 {
    (a.0 - b.1).max(b.0 - a.1).max(DVec3::ZERO).length_squared()
}

fn clear(part: &P38MeshPrim, obstacle: &[Bounds], bounds: Bounds, clearance: f64) {
    let margin = clearance.powi(2);
    let (p, t) = pendulum(part);
    let local = points(part);
    let delta = t / 24.;
    let radius = local
        .iter()
        .map(|v| v.distance(p))
        .reduce(f64::max)
        .unwrap();
    // The arc bows away from its chord by at most this sagitta.
    let pad = DVec3::splat(radius * (1. - (delta * 0.5).cos()));
    let sample = |angle| {
        let q = DQuat::from_rotation_x(angle);
        local.iter().map(|v| p + q * (*v - p)).collect::<Vec<_>>()
    };
    let mut start = sample(-t);
    for j in 1..=48 {
        let end = sample(-t + delta * f64::from(j));
        for (a, b) in faces(part, &start).zip(faces(part, &end)) {
            let sweep = (a.0.min(b.0) - pad, a.1.max(b.1) + pad);
            if separation(sweep, bounds) > margin {
                continue;
            }
            for &wall in obstacle {
                assert!(
                    separation(sweep, wall) > margin,
                    "{} near {:?} at interval {j}",
                    part.prim_path,
                    wall
                );
            }
        }
        start = end;
    }
}

#[test]
fn both_pedals_clear_the_centre_tunnel_console_stand_and_pressure_line() {
    let parts = prims();
    let mut checked = 0_u32;
    for (suffix, gap) in [
        ("/PortStand/Tube", 0.003),
        ("/PortStand", 0.003),
        ("/Pedestal", 0.003),
        ("/Pedestal/Web", 0.003),
        ("/Pedestal/Controls", 0.003),
        ("/Pedestal/Regulator", 0.003),
        ("/Pedestal/Studs", 0.003),
        ("/PortStand/Hardware", 0.003),
    ] {
        let obstacle = parts
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap();
        let path = faces(obstacle, &points(obstacle)).collect::<Vec<_>>();
        let bounds = path
            .iter()
            .copied()
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
            .unwrap();
        for part in parts
            .iter()
            .filter(|p| p.prim_path.contains("/RudderPedal") && !p.prim_path.ends_with("/Bearings"))
        {
            clear(part, &path, bounds, gap);
            checked = checked.wrapping_add(1);
        }
    }
    assert_eq!(checked, 112);
}
