//! Compare the tips of the rendered solids, including the offset of each
//! pressure gauge's arbor from the centre of its case.

use super::super::{Plate, Z4986_CAMERA, hands};
use super::{DVec2, DVec3, SlotCameraRole, UsdAircraftAsset, project, wing_cameras};

#[test]
fn observed_hands_reach_the_scan_marks_without_changing_the_live_pose() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let mut live = sim_core::AirframeArticulation::default();
    live.instrument_needles.set_slot_state(0, false, true);
    live.instrument_needles.set_slot_state(1, false, false);
    live.instrument_needles.set_slot_state(3, true, true);
    let state = hands::exposure(live, Plate::Front).unwrap();
    assert!(live.instrument_needles.flagged(3));
    assert!(state.instrument_needles.flagged(0));
    assert!(!state.instrument_needles.flagged(3));
    assert!(!state.instrument_needles.drum_live(1));

    let over_wing = hands::exposure(live, Plate::Wing).unwrap();
    let [_, (_, size, right)] = wing_cameras();
    let mut misses = Vec::new();
    for (slot, hand, z4986, wing) in [
        ("engine_mp_left", 0, [271., 193.], Some([360., 225.])),
        ("engine_mp_right", 0, [326., 191.], Some([407., 234.])),
        ("engine_rpm_left", 0, [266., 266.], Some([352., 297.])),
        ("engine_rpm_right", 0, [321., 265.], None),
        ("engine_coolant_left", 0, [230., 260.], None),
        ("engine_coolant_right", 0, [237., 293.], None),
        ("engine_gage_right", 0, [320., 292.], None),
        ("engine_gage_right", 1, [333., 312.], None),
        ("engine_gage_right", 2, [342., 312.], None),
        ("flight_altimeter", 2, [369., 233.], Some([444., 287.])),
        ("flight_rate_of_climb", 0, [506., 223.], None),
        ("aux_suction", 0, [605., 275.], None),
        ("turn_and_bank", 1, [526.7, 251.5], None),
        ("aux_hydraulic_pressure", 0, [531., 311.], None),
        ("aux_hydraulic_system_pressure", 0, [569.9, 305.3], None),
    ] {
        for (cam, wh, pose, xy, clipped) in [
            (
                &Z4986_CAMERA,
                [788, 619],
                &state,
                Some(z4986),
                slot.starts_with("engine_mp"),
            ),
            (&right, size, &over_wing, wing, slot == "flight_altimeter"),
        ] {
            let Some(xy) = xy else { continue };
            let [a, b] = endpoints(&asset, pose, slot, hand)
                .unwrap()
                .map(|p| project(cam, wh, p));
            let point = DVec2::from_array(xy);
            // Where the tray or wheel hides a tip, the mark lies on the shaft.
            let span = b - a;
            let t = if clipped {
                ((point - a).dot(span) / span.length_squared()).clamp(0., 1.)
            } else {
                1.
            };
            let delta = a + t * span - point;
            if delta.length() > 3.8 {
                misses.push((slot, hand, xy, delta));
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

fn endpoints(
    asset: &UsdAircraftAsset,
    state: &sim_core::AirframeArticulation,
    slot: &str,
    hand: usize,
) -> Option<[DVec3; 2]> {
    let draws = asset.evaluate_draws(state, SlotCameraRole::PilotEye);
    let prefix = format!("/Instruments/{slot}/");
    let suffix = format!("/Pointer{hand}");
    let (part, draw) = draws.iter().find_map(|draw| {
        let part = asset.parts().get(draw.part_index)?;
        let path = &part.prim_path;
        (path.contains(&prefix) && path.ends_with(&suffix)).then_some((part, draw))
    })?;
    let end = part
        .vertices
        .iter()
        .map(|v| v.position[2])
        .fold(f32::NEG_INFINITY, f32::max);
    let mut bounds = [DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)];
    for vertex in part.vertices.iter().filter(|v| v.position[2] > end - 1e-6) {
        let p = DVec3::from(vertex.position.map(f64::from));
        bounds = [bounds[0].min(p), bounds[1].max(p)];
    }
    Some(
        [DVec3::ZERO, (bounds[0] + bounds[1]) * 0.5]
            .map(|p| draw.part_to_aircraft.transform_point3(p)),
    )
}

#[test]
fn the_two_wing_horizon_bar_tips_reproject_to_the_oblique_scan() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let live = sim_core::AirframeArticulation::default();
    let over_wing = hands::exposure(live, Plate::Wing).unwrap();
    let [(_, wh, left), _] = wing_cameras();
    let index = asset
        .parts()
        .iter()
        .position(|p| p.prim_path.ends_with("/gyro_horizon/gyro_horizon/Card0/0"))
        .unwrap();
    let vertices = &asset.parts()[index].vertices;
    let edge = vertices
        .iter()
        .map(|v| v.position[0])
        .fold(f32::NEG_INFINITY, f32::max);
    for (sign, mark) in [(-1., [124., 169.9]), (1., [155.1, 182.5])] {
        let mut bounds = [DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)];
        for v in vertices
            .iter()
            .filter(|v| v.position[0] * sign > edge - 1e-6)
        {
            let p = DVec3::from(v.position.map(f64::from));
            bounds = [bounds[0].min(p), bounds[1].max(p)];
        }
        let tip = |pose: &sim_core::AirframeArticulation| {
            let draws = asset.evaluate_draws(pose, SlotCameraRole::PilotEye);
            draws
                .iter()
                .find(|d| d.part_index == index)
                .unwrap()
                .part_to_aircraft
                .transform_point3((bounds[0] + bounds[1]) * 0.5)
        };
        let delta = project(&left, wh, tip(&over_wing)) - DVec2::from_array(mark);
        assert!(delta.length() < 1.2, "{sign} {delta}");
        assert_eq!(
            tip(&hands::exposure(live, Plate::Front).unwrap()),
            tip(&live)
        );
    }
}

// Keep the screw fit independent of the gauges. The D-9 and
// E-3 tips are proxies. The refit has longer hands at the left
// manifold and pump positions, and different engine units.
#[test]
fn loose_board_pose_follows_the_detached_hands() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let state =
        hands::exposure(sim_core::AirframeArticulation::default(), Plate::Detached).unwrap();
    let camera = super::super::camera::detached();
    let mut sum = 0.;
    let marks = [
        ("engine_mp_left", 0, [416., 600.], 8.5),
        ("engine_mp_right", 0, [687., 539.], 4.),
        ("engine_rpm_left", 0, [441., 864.], 4.),
        ("engine_rpm_right", 0, [636., 862.], 4.),
        ("flight_airspeed", 0, [896., 423.], 4.),
        ("flight_altimeter", 1, [895., 651.], 4.),
        ("flight_altimeter", 2, [943., 640.], 4.),
        ("flight_rate_of_climb", 0, [1319., 691.], 4.),
        ("aux_suction", 0, [1754., 976.], 4.),
        ("aux_hydraulic_pressure", 0, [1443., 1088.], 8.5),
        ("aux_hydraulic_system_pressure", 0, [1600., 1093.], 4.),
        ("clock", 0, [1594., 574.], 4.),
        ("clock", 1, [1520., 526.], 4.),
        ("synchroscope", 0, [1083., 297.], 4.),
    ];
    for (slot, n, xy, limit) in marks {
        let [_, tip] = endpoints(&asset, &state, slot, n).unwrap();
        let q = project(&camera, [2068, 1394], tip);
        let err = q.distance(DVec2::from_array(xy));
        sum += err * err;
        assert!(err < limit, "{slot} {n} at {q}, miss {err}");
    }
    assert!((sum / marks.len() as f64).sqrt() < 3.6);
}
