use glam::DVec3;

use super::{AirframeArticulation, SlotCameraRole, UsdAircraftAsset, UsdMeshPart, p38};

fn part<'a>(asset: &'a UsdAircraftAsset, suffix: &str) -> &'a UsdMeshPart {
    asset
        .parts()
        .iter()
        .find(|p| p.prim_path.ends_with(suffix))
        .unwrap()
}

fn relative_to<'a>(
    part: &'a UsdMeshPart,
    hub: &UsdMeshPart,
) -> impl Iterator<Item = DVec3> + Clone + use<'a> {
    let matrix = hub.rest_to_aircraft.inverse() * part.rest_to_aircraft;
    part.vertices.iter().map(move |vertex| {
        matrix.transform_point3(DVec3::from(vertex.position.map(f64::from))) * 1000.
    })
}

// A rotation about local Y preserves each vertex's depth and radius.
// A lower bound on the unrotated Z also bounds every triangle away
// from the arbor, even where the diamond is nearly edge-on.
#[test]
fn diamond_hands_clear_the_caps_through_a_full_turn() {
    let asset = p38();
    let caps = part(&asset, "/Spindles/Caps");
    let discs = part(&asset, "/Spindles/Shields");
    for unit in [
        "engine_rpm_left/tachometer_0",
        "engine_rpm_right/tachometer_1",
    ] {
        let hub = part(&asset, &format!("/{unit}/Hub"));
        let needle = part(&asset, &format!("/{unit}/Pointer0"));
        assert!(needle.needle_channel.is_some());
        let radius = relative_to(hub, hub)
            .map(|p| p.x.hypot(p.z))
            .fold(0., f64::max);
        let hand = relative_to(needle, hub);
        assert!(
            hand.clone()
                .all(|p| p.z > radius + 0.28 && p.x.hypot(p.z) < 31.5 && p.y < 0.)
        );
        assert!(hand.clone().any(|p| p.z > 30.));
        assert!(
            hand.clone()
                .any(|p| p.x.abs() > 1.75 && (23.0..25.0).contains(&p.z))
        );
        let top = hand.map(|p| -p.y).fold(0., f64::max);
        for (fitting, limit) in [(caps, 5.5), (discs, 11.8)] {
            let mut extent: f64 = 0.;
            for p in relative_to(fitting, hub).filter(|p| p.x.hypot(p.z) < 34.) {
                assert!(-p.y > top + 0.2 && -p.y < 5.65, "{} {p}", fitting.prim_path);
                extent = extent.max(p.x.hypot(p.z));
            }
            assert!(extent >= limit && extent < limit + 5.);
        }
    }
}

#[test]
fn manifold_balances_follow_their_own_shaft_at_both_stops_and_midscale() {
    let asset = p38();
    for (slot, unit) in [
        (3, "engine_mp_left/manifold_pressure_0"),
        (4, "engine_mp_right/manifold_pressure_1"),
    ] {
        let hub = part(&asset, &format!("/{unit}/Hub"));
        let shaft = format!("/{unit}/Pointer0");
        let needle = part(&asset, &shaft);
        let balance = part(&asset, &format!("{shaft}/Carrier"));
        let hands = relative_to(needle, hub);
        let weight = relative_to(balance, hub);
        assert!(hands.clone().all(|p| p.z > 2.1 && p.z < 29.5));
        assert!(hands.clone().any(|p| p.z > 29.2));
        assert_bearing(&asset, unit, 0);
        assert!(weight.clone().all(|p| p.z <= 2.22 && p.z > -14.9));
        assert!(weight.clone().any(|p| p.z < -14. && p.x.abs() > 0.5));
        let tallest = hands.chain(weight).map(|p| -p.y).fold(0., f64::max);
        let shield = part(&asset, "/Spindles/Shields");
        let gap = relative_to(shield, hub)
            .filter(|p| p.x.hypot(p.z) < 4.)
            .map(|p| -p.y - tallest)
            .fold(f64::INFINITY, f64::min);
        assert!((0.2..0.3).contains(&gap), "{unit} gap {gap}");
        for angle in [-160_f64, 0., 160.] {
            let mut state = AirframeArticulation::default();
            state.instrument_needles.set(slot, 0, angle.to_radians());
            let draws = asset.evaluate_draws(&state, SlotCameraRole::PilotEye);
            for part in [needle, balance] {
                let draw = draws
                    .iter()
                    .find(|d| std::ptr::eq(&asset.parts()[d.part_index], part))
                    .unwrap();
                let m = hub.rest_to_aircraft.inverse() * draw.part_to_aircraft;
                let (sn, cs) = angle.to_radians().sin_cos();
                assert!(
                    m.transform_vector3(DVec3::Z)
                        .distance(DVec3::new(sn, 0., cs))
                        < 1e-6
                );
            }
        }
    }
}

// Weld positions rather than indices because each sharp edge uses
// distinct face normals. A closed bore contributes one inward wall.
fn assert_closed(part: &UsdMeshPart) {
    let mut edges = std::collections::BTreeMap::new();
    for face in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|v| {
            part.vertices[v as usize]
                .position
                .map(|x| (x * 1e6).round() as i32)
        });
        for (a, b) in [(a, b), (b, c), (c, a)] {
            assert_ne!(a, b);
            let directions = edges.entry((a.min(b), a.max(b))).or_insert(Vec::new());
            directions.push(a < b);
        }
    }
    assert!(
        edges
            .values()
            .all(|v| matches!(v.as_slice(), [a, b] if a != b)),
        "{}",
        part.prim_path
    );
}

fn assert_bearing(asset: &UsdAircraftAsset, unit: &str, lane: usize) -> [f64; 2] {
    let hub = part(asset, &format!("/{unit}/Hub"));
    let shaft = format!("/{unit}/Pointer{lane}");
    let blade = part(asset, &shaft);
    let metal = part(asset, &format!("{shaft}/Carrier"));
    assert_closed(metal);
    assert_eq!(metal.needle_channel, blade.needle_channel);
    let r = relative_to(hub, hub)
        .map(|v| v.x.hypot(v.z))
        .fold(0., f64::max);
    let plate = relative_to(metal, hub);
    let bore = plate
        .clone()
        .map(|v| v.x.hypot(v.z))
        .fold(f64::INFINITY, f64::min);
    assert!(
        (0.055..0.065).contains(&(bore - r)),
        "{unit}: {} mm",
        bore - r
    );
    let enamel = relative_to(blade, hub);
    let start = enamel.clone().map(|v| v.z).fold(f64::INFINITY, f64::min);
    for side in [-1., 1.] {
        let corner = enamel
            .clone()
            .find(|v| (v.z - start).abs() < 1e-5 && side * v.x > 0.)
            .unwrap();
        assert!(
            plate
                .clone()
                .any(|p| (p.z - corner.z).abs() < 1e-5 && (p.x - corner.x).abs() < 1e-5)
        );
    }
    let extent = plate.chain(enamel).map(|p| -p.y);
    [
        extent.clone().fold(f64::INFINITY, f64::min),
        extent.fold(0., f64::max),
    ]
}

#[test]
fn dual_electric_hands_clear_each_other_even_when_parked_together() {
    let asset = p38();
    for unit in [
        "fuel_front/fuel_quantity_front",
        "fuel_rear/fuel_quantity_rear",
    ] {
        let [_, top] = assert_bearing(&asset, unit, 0);
        let [bottom, _] = assert_bearing(&asset, unit, 1);
        assert!(bottom > top + 0.09, "{unit}: gap {}", bottom - top);
    }
    for unit in [
        "flight_airspeed/airspeed",
        "flight_rate_of_climb/rate_of_climb",
        "aux_suction/suction",
        "aux_hydraulic_pressure/hydraulic_pressure",
        "aux_hydraulic_system_pressure/hydraulic_system_pressure",
    ] {
        assert_bearing(&asset, unit, 0);
    }
}

// Every hand turns through a full circle. Its radial and axial
// bounds are invariant, including at coincident clock readings.
#[test]
fn clock_hands_and_synchroscope_share_their_hubs_without_intersection() {
    let asset = p38();
    for (suffix, tips) in [
        ("clock/clock", &[14.64, 21.14, 22.11][..]),
        ("synchroscope/synchroscope", &[14.52][..]),
    ] {
        let hub = part(&asset, &format!("/{suffix}/Hub"));
        let radius = relative_to(hub, hub)
            .map(|p| p.x.hypot(p.z))
            .fold(0., f64::max);
        let mut top = 0.;
        for (i, tip) in tips.iter().enumerate() {
            let name = format!("/{suffix}/Pointer{i}");
            let blade = part(&asset, &name);
            let sleeve = part(&asset, &format!("{name}/Carrier"));
            assert!(blade.needle_channel.is_some());
            assert_eq!(blade.needle_channel, sleeve.needle_channel);
            assert_eq!(blade.rest_to_aircraft, sleeve.rest_to_aircraft);
            let mut depth = top;
            let mut ends = [0f64; 2];
            for p in relative_to(blade, hub) {
                ends[0] = ends[0].max(p.z);
                ends[1] = ends[1].max(-p.z);
            }
            assert!((ends[0] - tip).abs() < 0.06);
            if tips.len() == 1 {
                assert!((ends[1] - tip).abs() < 0.06);
            }
            for p in relative_to(blade, hub).chain(relative_to(sleeve, hub)) {
                assert!(p.x.hypot(p.z) > radius + 0.048 && p.x.hypot(p.z) < 22.3);
                assert!(-p.y > top + 0.3, "{name} {p} overlaps {top}");
                depth = depth.max(-p.y);
            }
            top = depth;
        }
        assert!(top < 3. && top > 1.7);
    }
}
