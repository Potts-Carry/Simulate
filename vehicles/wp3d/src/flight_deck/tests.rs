//! Structural, instrument-pack, control-joint, and envelope tests for the WP-3D flight deck.

use std::collections::BTreeSet;

use super::{flight_deck_prims, wp3d_instrument_pack, wp3d_placards};
use crate::drawing::{y_to_fs, z_to_wl};
use crate::mesh::Wp3dPartRole;
use crate::tests::assert_inside_skin;

#[test]
fn every_pack_dial_repeater_and_layered_instrument_has_a_face() {
    let prims = flight_deck_prims();
    assert_eq!(wp3d_instrument_pack(), "wp3d-orion");

    let expected_live = [
        ("flight_airspeed", "airspeed"),
        ("flight_altimeter", "altimeter"),
        ("flight_vertical_speed", "vertical_speed"),
        ("gyro_horizon", "gyro_horizon"),
        ("directional_gyro", "directional_gyro"),
        ("magnetic_compass", "magnetic_compass"),
        ("clock", "clock"),
        ("engine_torque_0", "torque_0"),
        ("engine_tit_0", "tit_0"),
        ("engine_rpm_0", "rpm_0"),
        ("engine_ff_0", "fuel_flow_0"),
        ("engine_torque_1", "torque_1"),
        ("engine_tit_1", "tit_1"),
        ("engine_rpm_1", "rpm_1"),
        ("engine_ff_1", "fuel_flow_1"),
        ("engine_torque_2", "torque_2"),
        ("engine_tit_2", "tit_2"),
        ("engine_rpm_2", "rpm_2"),
        ("engine_ff_2", "fuel_flow_2"),
        ("engine_torque_3", "torque_3"),
        ("engine_tit_3", "tit_3"),
        ("engine_rpm_3", "rpm_3"),
        ("engine_ff_3", "fuel_flow_3"),
        ("fuel_qty_left", "fuel_qty_left"),
        ("fuel_qty_right", "fuel_qty_right"),
        ("copilot_airspeed", "airspeed"),
        ("copilot_altimeter", "altimeter"),
        ("copilot_vertical_speed", "vertical_speed"),
        ("copilot_climb_repeater", "vertical_speed"),
        ("copilot_clock", "clock"),
        ("copilot_situation", "display"),
        ("copilot_attitude", "display"),
        ("standby_attitude", "gauge"),
        ("captain_radar_altimeter", "gauge"),
        ("copilot_radar_altimeter", "gauge"),
        ("captain_angle_of_attack", "gauge"),
        ("copilot_angle_of_attack", "gauge"),
        ("flap_position", "gauge"),
        ("air_temperature", "gauge"),
        ("brake_pressure", "gauge"),
        ("gear_position", "gauge"),
    ];
    for (slot, inst) in expected_live {
        let path = format!("/Wp3d/FlightDeck/InstrumentPanel/{slot}/{inst}");
        let prim = prims.iter().find(|p| p.prim_path == path);
        assert!(prim.is_some(), "missing live Indicate dial prim: {path}");
        if let Some(prim) = prim {
            assert_eq!(prim.role, Wp3dPartRole::DisplaySurface);
            assert_eq!(prim.vertices.len(), 4);
            assert_eq!(prim.indices, vec![0, 2, 1, 0, 3, 2]);
        }
    }

    for fixed_key in [
        "weather_radar_ppi",
        "master_caution_annunciator",
        "afcs_autopilot_panel",
    ] {
        let suffix = format!("/{fixed_key}/empty");
        assert!(
            prims
                .iter()
                .any(|p| p.role == Wp3dPartRole::DisplaySurface && p.prim_path.ends_with(&suffix)),
            "missing fixed artwork prim ending in {suffix}"
        );
    }
}

#[test]
fn flight_deck_cover_glass_placards_and_control_channels_are_valid() {
    let prims = flight_deck_prims();
    assert!(
        prims.len() >= 100,
        "expected >= 100 prims, got {}",
        prims.len()
    );

    let interior_glass: Vec<_> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::CabinGlass)
        .collect();
    assert!(interior_glass.len() >= 4);
    for g in &interior_glass {
        assert!(g.double_sided);
        assert!(
            g.prim_path.contains("CoverGlass"),
            "interior CabinGlass prim must contain CoverGlass to stay rain-free: {}",
            g.prim_path
        );
    }

    let placards = wp3d_placards();
    assert!(placards.len() >= 10);
    for pl in &placards {
        let path = format!("/Wp3d/FlightDeck/Placards/{}", pl.name);
        assert!(
            prims
                .iter()
                .any(|p| p.prim_path == path && p.role == Wp3dPartRole::DisplaySurface),
            "missing placard prim {path}"
        );
        assert!(
            pl.text.chars().all(|c| c.is_ascii_uppercase()
                || c.is_ascii_digit()
                || matches!(c, ' ' | '\n' | '.' | '-' | '/')),
            "placard {} contains glyph outside us-ms33558 set: {:?}",
            pl.name,
            pl.text
        );
    }

    let channels: BTreeSet<&str> = prims
        .iter()
        .flat_map(|p| p.control_joints.iter().map(|j| j.channel))
        .collect();
    for ch in [
        "pitch",
        "roll",
        "yaw",
        "throttle_0",
        "throttle_1",
        "throttle_2",
        "throttle_3",
        "propeller_0",
        "propeller_1",
        "propeller_2",
        "propeller_3",
        "flap_selector",
        "trim_elevator",
        "trim_rudder",
        "trim_aileron",
        "gear_lever",
    ] {
        assert!(channels.contains(ch), "missing control channel {ch}");
    }
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::PilotFigure));
}

#[test]
fn flight_deck_geometry_is_non_empty_finite_and_in_bounds() {
    let prims = flight_deck_prims();
    let total_tris: usize = prims.iter().map(|p| p.indices.len() / 3).sum();
    assert!(
        total_tris > 10_000,
        "expected high-detail mesh, got {total_tris} tris"
    );

    for p in &prims {
        assert!(!p.vertices.is_empty(), "empty vertices on {}", p.prim_path);
        assert!(!p.indices.is_empty(), "empty indices on {}", p.prim_path);
        for v in &p.vertices {
            let pt = p
                .rest_to_aircraft
                .transform_point3(glam::DVec3::from_array(v.position.map(f64::from)))
                .as_vec3();
            assert!(pt.is_finite(), "non-finite vertex in {}", p.prim_path);
            let fs = y_to_fs(pt.y);
            let wl = z_to_wl(pt.z);
            assert!(
                (160.0..=302.0).contains(&fs),
                "{} vertex FS {fs:.1} out of flight-deck bounds",
                p.prim_path
            );
            assert!(
                (120.0..=217.0).contains(&wl),
                "{} vertex WL {wl:.1} out of flight-deck bounds",
                p.prim_path
            );
        }
    }
    assert_inside_skin(&prims);
}
