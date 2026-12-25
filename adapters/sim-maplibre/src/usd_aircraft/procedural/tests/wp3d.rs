//! Integration tests for the Lockheed WP-3D Orion (`sim-wp3d`) inside `sim-maplibre`:
//! 4096×4096 classic NOAA skin bake, live dials + fixed artworks + 12 placards in
//! `DisplayAtlas`, 4-engine 4-blade propeller & feathering kinematics, `Wp3dGearPose`
//! door/leg retraction, 4-segment Fowler flaps, livery loader, and structural datum fit.

use std::collections::BTreeSet;

use glam::{DMat4, DVec3};
use sim_core::{AirframeArticulation, CockpitControls, PropellerShaft};

use crate::{
    PartRole, PartSurface, SlotCameraRole, StructuralDatum, UsdAircraftAsset, UsdMeshPart,
};

fn pose<'a>(
    asset: &'a UsdAircraftAsset,
    art: &AirframeArticulation,
    role: SlotCameraRole,
    path: &str,
) -> Option<(&'a UsdMeshPart, DMat4)> {
    asset.evaluate_draws(art, role).into_iter().find_map(|d| {
        let p = asset.parts().get(d.part_index)?;
        (p.prim_path == path).then_some((p, d.part_to_aircraft))
    })
}

#[test]
fn wp3d_shared_bakes_skin_and_full_flight_deck_and_mission_cabin_atlas() {
    let first = UsdAircraftAsset::wp3d_shared().unwrap();
    let second = UsdAircraftAsset::wp3d_shared().unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert!(
        first.parts().len() >= 550,
        "expected >=550 WP-3D parts, got {}",
        first.parts().len()
    );
    assert!(first.uv_flood_lamp_m().is_some());
    assert_eq!(
        first.cabin_daylight(
            PartRole::CabinInterior,
            SlotCameraRole::CockpitInterior,
            0.8
        ),
        0.8
    );
    assert_eq!(
        first.cabin_daylight(
            PartRole::WingStructure,
            SlotCameraRole::CockpitInterior,
            1.0
        ),
        0.0
    );

    let skin = first.skin().expect("WP-3D bakes a classic NOAA PBR skin");
    assert_eq!(skin.albedo.size(), (4096, 4096));
    assert_eq!(skin.normal.size(), (4096, 4096));
    assert_eq!(skin.orm.size(), (2048, 2048));
    let atlas = first
        .display_atlas()
        .expect("WP-3D bakes flight-deck & mission-cabin DisplayAtlas");
    let (aw, ah) = atlas.size();
    assert!(aw <= 8192 && ah <= 8192 && aw > 0 && ah > 0, "{aw}x{ah}");
    assert_wp3d_displays_printed(&first);
}

fn assert_wp3d_displays_printed(asset: &UsdAircraftAsset) {
    let mut unprinted = Vec::new();
    let mut printed_paths = BTreeSet::new();
    for part in asset.parts() {
        if part.role != PartRole::DisplaySurface {
            continue;
        }
        if matches!(
            part.surface,
            PartSurface::Display { .. } | PartSurface::Screen { .. }
        ) {
            printed_paths.insert(part.prim_path.as_str());
        } else {
            unprinted.push(part.prim_path.as_str());
        }
    }
    assert!(
        unprinted.is_empty(),
        "WP-3D display surfaces missing atlas print: {unprinted:?}"
    );
    for required in [
        "/Wp3d/FlightDeck/InstrumentPanel/flight_airspeed/airspeed",
        "/Wp3d/FlightDeck/InstrumentPanel/engine_torque_0/torque_0",
        "/Wp3d/FlightDeck/InstrumentPanel/engine_tit_3/tit_3",
        "/Wp3d/FlightDeck/InstrumentPanel/engine_rpm_2/rpm_2",
        "/Wp3d/FlightDeck/InstrumentPanel/engine_ff_1/fuel_flow_1",
        "/Wp3d/FlightDeck/InstrumentPanel/fuel_qty_left/fuel_qty_left",
        "/Wp3d/FlightDeck/InstrumentPanel/weather_radar_ppi/empty",
        "/Wp3d/FlightDeck/InstrumentPanel/master_caution_annunciator/empty",
        "/Wp3d/FlightDeck/InstrumentPanel/gear_position/gauge",
        "/Wp3d/FlightDeck/InstrumentPanel/copilot_airspeed/airspeed",
        "/Wp3d/FlightDeck/InstrumentPanel/copilot_attitude/display",
        "/Wp3d/FlightDeck/CenterPedestal/afcs_autopilot_panel/empty",
        "/Wp3d/FlightDeck/Placards/VmoMmoLimits",
        "/Wp3d/FlightDeck/Placards/EngineT56Limits",
    ] {
        assert!(
            printed_paths.contains(required),
            "missing printed flight-deck display {required}"
        );
    }
    for mission_key in [
        "/flight_director_profile/print",
        "/weather_radar_ppi/print",
        "/doppler_tdr_console/print",
        "/avaps_dropsonde_display/print",
    ] {
        assert!(
            printed_paths.iter().any(|p| p.ends_with(mission_key)),
            "missing printed mission-cabin display ending with {mission_key}"
        );
    }
}

fn sample_wp3d_articulation() -> AirframeArticulation {
    AirframeArticulation {
        propeller_rpm: 1_020.0,
        propeller_phase_rad: 0.3,
        propeller_sense: 1.0,
        propeller_blade_angle_deg: 32.0,
        propeller_right: PropellerShaft {
            rpm: 1_020.0,
            phase_rad: 0.9,
            sense: 1.0,
            blade_angle_deg: 32.0,
        },
        propeller_extra: [
            PropellerShaft {
                rpm: 0.0,
                phase_rad: 0.5,
                sense: 1.0,
                blade_angle_deg: 88.0,
            },
            PropellerShaft {
                rpm: 1_020.0,
                phase_rad: 1.5,
                sense: 1.0,
                blade_angle_deg: 32.0,
            },
        ],
        propeller_feathered: [false, false],
        propeller_feathered_extra: [true, false],
        flap_deg: 40.0,
        left_aileron_rad: 0.25,
        right_aileron_rad: -0.25,
        elevator_rad: 0.20,
        rudder_rad: 0.18,
        gear_pos_norm: 1.0,
        nosewheel_steer_rad: 0.30,
        cockpit: CockpitControls {
            throttle_norm: [0.6, 0.7],
            throttle_extra: [0.0, 0.8],
            ..CockpitControls::default()
        },
        ..AirframeArticulation::default()
    }
}

#[test]
fn wp3d_four_engine_props_feather_independently_and_articulate_surfaces_and_gear() {
    let asset = UsdAircraftAsset::wp3d_shared().unwrap();
    let art = sample_wp3d_articulation();

    // Spinning engines 1, 2, 4 draw blurred discs; feathered engine 3 draws solid blades & no disc.
    for disc in ["/Wp3d/PropDisc1", "/Wp3d/PropDisc2", "/Wp3d/PropDisc4"] {
        assert!(
            pose(&asset, &art, SlotCameraRole::External, disc).is_some(),
            "spinning {disc} should draw"
        );
    }
    assert!(
        pose(&asset, &art, SlotCameraRole::External, "/Wp3d/PropDisc3").is_none(),
        "feathered /Wp3d/PropDisc3 should not draw"
    );
    let (blade3, m3) = pose(
        &asset,
        &art,
        SlotCameraRole::External,
        "/Wp3d/Prop3/BladeBody0",
    )
    .expect("feathered engine 3 solid blade should draw");
    assert!(
        !m3.abs_diff_eq(blade3.rest_to_aircraft, 1e-3),
        "feathered blade pitch + phase should move from rest"
    );

    // Fowler flap translates aft by FOWLER_TRAVEL_M and deflects down.
    let (flap, m_flap) = pose(
        &asset,
        &art,
        SlotCameraRole::External,
        "/Wp3d/Wing/FlapInboardLeft",
    )
    .expect("inboard left flap");
    let shift =
        m_flap.transform_point3(DVec3::ZERO) - flap.rest_to_aircraft.transform_point3(DVec3::ZERO);
    assert!(
        (shift.length() - f64::from(sim_wp3d::FOWLER_TRAVEL_M)).abs() < 0.02,
        "Fowler travel {shift:?}"
    );

    // Gear door swings open with door_fraction when gear is extended, and closes flush at 0.0.
    let (door_open, m_open) = pose(
        &asset,
        &art,
        SlotCameraRole::External,
        "/Wp3d/Gear/Doors/NoseGearDoorLeft",
    )
    .expect("nose gear door open");
    let stowed = AirframeArticulation {
        gear_pos_norm: 0.0,
        ..art
    };
    let (_, m_closed) = pose(
        &asset,
        &stowed,
        SlotCameraRole::External,
        "/Wp3d/Gear/Doors/NoseGearDoorLeft",
    )
    .expect("nose gear door closed");
    assert!(m_closed.abs_diff_eq(door_open.rest_to_aircraft, 1e-6));
    assert!(!m_open.abs_diff_eq(door_open.rest_to_aircraft, 0.1));
}

#[test]
fn wp3d_structural_datum_clay_and_syspack_liveries_load_cleanly() {
    let package = sim_pack::builtin_wp3d_package().unwrap();
    let landmarks = package.structural_landmarks().unwrap();
    let shared = UsdAircraftAsset::wp3d_shared().unwrap();
    let datum = StructuralDatum::fit(landmarks, &shared).unwrap();
    assert!(
        datum
            .residuals_aft_in()
            .iter()
            .all(|(_, aft)| aft.abs() < 0.5),
        "WP-3D structural datum residuals too large: {:?}",
        datum.residuals_aft_in()
    );

    let clay = UsdAircraftAsset::wp3d_clay().unwrap();
    assert!(clay.skin().is_none());
    assert!(clay.parts().len() >= 550);

    let kermit = UsdAircraftAsset::from_syspack_livery(&package, "n42rf").unwrap();
    assert!(kermit.skin().is_some());
    assert!(kermit.display_atlas().is_some());
}

#[test]
fn wp3d_trim_tabs_ride_their_parent_surfaces_and_turn_on_their_hinges() {
    let asset = UsdAircraftAsset::wp3d_shared().unwrap();
    let mut art = AirframeArticulation {
        left_aileron_rad: 0.19,
        right_aileron_rad: -0.31,
        elevator_rad: 0.26,
        rudder_rad: 0.32,
        ..AirframeArticulation::default()
    };
    for (parent, tab) in [
        ("Wing/AileronLeft", "Wing/AileronTrimTabLeft"),
        ("Wing/AileronRight", "Wing/AileronTrimTabRight"),
        ("Empennage/ElevatorLeft", "Empennage/ElevatorTrimTabLeft"),
        ("Empennage/ElevatorRight", "Empennage/ElevatorTrimTabRight"),
        ("Empennage/Rudder", "Empennage/RudderTrimTab"),
    ] {
        let p_path = format!("/Wp3d/{parent}");
        let t_path = format!("/Wp3d/{tab}");
        art.trim_tab_rad = [0.0; 3];
        let (_, m) = pose(&asset, &art, SlotCameraRole::External, &p_path).unwrap();
        let (t, n) = pose(&asset, &art, SlotCameraRole::External, &t_path).unwrap();
        assert!(m.abs_diff_eq(n, 1e-7), "{parent} vs {tab}");
        art.trim_tab_rad = [0.14; 3];
        let (_, moved) = pose(&asset, &art, SlotCameraRole::External, &t_path).unwrap();
        let j = t.control_joints.first().unwrap();
        for point in [j.origin, j.origin + j.axis] {
            assert!(
                moved
                    .transform_point3(point)
                    .distance(n.transform_point3(point))
                    < 1e-6,
                "{tab}"
            );
        }
        let aft = j.origin - 0.1 * DVec3::Y;
        assert!(
            moved
                .transform_point3(aft)
                .distance(n.transform_point3(aft))
                > 0.01,
            "{tab}"
        );
    }
}
