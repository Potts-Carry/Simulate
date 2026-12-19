//! Close-range checks of a C172S package, before or after embedding it.

mod reference;

use std::path::Path;
use std::sync::Arc;

use sim_maplibre::{BuiltinAirframe, UsdAircraftAsset};
use sim_pack::{DirectoryPackageSource, LoadedSyspack};
use sim_scenario::OperatorViewportMode;

use super::{
    AppSimError, ControlInputs, FreeFlightVehicle, Shot, SimTimeScale, SpawnMode, VerifyHarness,
    draw_cockpit_look, draw_shot, out_dir, settle, shot, spawn,
};

/// The instrument scan, passenger seats and two wheels need greater magnification
/// than the fleet audit's full aircraft shots. All placements are in model metres.
const CLOSE: &[Shot] = &[
    shot("dual_panel", [0., 0.594, 0.107], [0., -0.734, 0.296], 43.),
    shot(
        "six_pack",
        [-0.228, 0.598, 0.215],
        [-0.006, -0.355, 0.087],
        34.,
    ),
    shot(
        "instruments_oblique",
        [-0.256, 0.593, 0.222],
        [-0.226, -0.283, 0.096],
        35.,
    ),
    shot("radios", [0.124, 0.59, 0.161], [-0.046, -0.396, 0.05], 53.),
    shot("footwell", [-0.13, 0.614, -0.213], [0.11, -0.5, 0.23], 55.),
    shot("rear_bench", [0., -1., -0.115], [0., 0.616, 0.456], 61.),
    shot("seatbacks", [0., -0.98, 0.018], [0., 1.116, 0.476], 57.),
    shot("door_trim", [-0.491, -0.14, 0.003], [0.81, 0.32, 0.38], 65.),
    shot("nose_fork", [0., 1.245, -0.93], [-0.807, 0.337, 0.007], 46.),
    shot(
        "main_gear",
        [-1.29, -0.414, -0.95],
        [-0.9, -0.288, 0.014],
        43.,
    ),
    shot("doors", [0., -0.399, 0.], [-3.92, -0.97, 0.215], 32.),
    shot("windscreen", [0., 0.689, 0.492], [-0.926, 1.48, 0.619], 34.),
    shot("comm", [0., -0.679, 0.924], [1.21, -1.26, 0.632], 33.),
    shot("vor", [0., -5.46, 1.316], [-0.725, -1.23, 0.724], 32.),
    shot("tail_trim", [0.42, -5.25, -0.18], [0.95, -1.25, 0.45], 36.),
    shot("left_lights", [-3.06, 0.43, 0.755], [0.22, 0.90, 0.06], 34.),
    shot("cowling", [0., 1.657, -0.109], [1.45, 1.908, 0.156], 42.),
    shot("left_wing", [-2.4, -0.114, 0.689], [1.61, -2.23, 1.01], 35.),
    shot("underwing", [2.3, 0.029, 0.616], [1.38, 1.49, -1.23], 57.),
    shot("nose", [0., 1.996, 0.], [0.1, 1.51, 0.07], 42.),
    shot("quarter", [0., -0.774, 0.121], [6.82, 6.58, -0.082], 38.),
    shot("profile", [0., -1.73, 0.078], [-12., 0., 0.36], 24.),
    shot(
        "starboard_profile",
        [0., -1.73, 0.078],
        [12., 0., 0.36],
        24.,
    ),
    shot("wingtip_stbd", [5.20, 0.05, 0.78], [1.45, 0.75, -0.55], 34.),
    shot("overhead", [0., -1.40, 0.40], [0.0, -0.80, 12.5], 44.),
];

fn candidate() -> Result<Arc<UsdAircraftAsset>, AppSimError> {
    let tail = std::env::var("SIMULATE_C172_TAIL").unwrap_or_else(|_| "n642sp".to_owned());
    if let Some(dir) = std::env::var_os("SIMULATE_C172_PACKAGE") {
        let package = LoadedSyspack::load(&DirectoryPackageSource::new(dir))?;
        assert_eq!(package.manifest().id, "c172s");
        assert_eq!(
            package.instrument_pack(),
            sim_pack::builtin_c172s_package()?.instrument_pack()
        );
        return Ok(Arc::new(UsdAircraftAsset::from_syspack_livery(
            &package, &tail,
        )?));
    }
    if tail == "n642sp" {
        return Ok(UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?);
    }
    let package = sim_pack::builtin_c172s_package()?;
    Ok(Arc::new(UsdAircraftAsset::from_syspack_livery(
        &package, &tail,
    )?))
}

/// The fleet helper measures from CG. Keep model stations fixed when
/// different fuel or passenger loads move the CG.
fn draw(h: &mut VerifyHarness, shot: &Shot, dir: &Path) -> Result<(), AppSimError> {
    let origin = h.flight.model_origin_from_cg_frd_m();
    let shift = glam::DVec3::new(origin.y, origin.x, -origin.z);
    let adjusted = Shot {
        target: (glam::DVec3::from(shot.target) + shift).to_array(),
        ..*shot
    };
    draw_shot(h, &adjusted, dir)
}

fn airborne(h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    spawn(h, SpawnMode::ShortFinal)?;
    settle(h, 10)?;
    let inputs = ControlInputs {
        roll: 0.53,
        pitch: 0.13,
        yaw: 0.21,
        throttle: 0.64,
    };
    for _ in 0..16 {
        h.flight.advance_by(0.05, inputs, SimTimeScale::RealTime)?;
    }
    assert!(h.flight.display_articulation().propeller_rpm > 1000.);
    h.rig
        .radio_command(crate::host_guidance::radio::Command::Training);
    h.rig.adjust_heading_bug(&h.flight, 20.);
    draw_cockpit_look(h, 8., -41., &dir.join("final_turn.png"))?;
    draw(
        h,
        &shot(
            "turn_instruments",
            [-0.228, 0.598, 0.215],
            [-0.006, -0.355, 0.087],
            34.,
        ),
        dir,
    )?;
    draw_cockpit_look(h, 0., -12., &dir.join("approach.png"))?;
    h.rig.set_hide_cockpit_controls(true);
    draw_cockpit_look(h, 8., -41., &dir.join("final_clear.png"))?;
    h.rig.set_hide_cockpit_controls(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    draw(
        h,
        &shot(
            "airborne_gear",
            [0., 0.16, -0.89],
            [-0.45, 3.97, -0.08],
            29.,
        ),
        dir,
    )?;
    draw(
        h,
        &shot("airborne", [0., -0.7, 0.04], [6.3, 8.1, 3.6], 40.),
        dir,
    )?;
    draw(
        h,
        &shot("airborne_port", [0., -0.65, 0.13], [-7.6, -8.2, 2.3], 37.),
        dir,
    )
}

/// Exercise an actual front course north of Newark and a separate VOR.
/// The three snapshots keep the aircraft still while the pilot operates OBS.
fn radio_approach(h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    use crate::host_guidance::radio::Command;
    h.flight.spawn_airborne_at(40.770, -74.115, 455., 205.83)?;
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    settle(h, 4)?;
    h.rig.host.observe_flight(&h.flight);
    // 110.10 MHz minus 28 channels tunes the 22L localizer at 108.70 MHz.
    h.rig.radio_command(Command::Tune(-28));
    h.rig.radio_command(Command::Direct);
    h.rig.adjust_heading_bug(&h.flight, -15.);
    let panel = |name| shot(name, [-0.061, 0.594, 0.204], [0.002, -0.484, 0.021], 38.);
    draw(h, &panel("approach_radios"), dir)?;
    h.rig.radio_command(Command::Select);
    h.rig.radio_command(Command::Course(5));
    draw(h, &panel("approach_obs"), dir)?;
    h.rig.radio_command(Command::Select);
    h.rig.radio_command(Command::Tune(2));
    draw(h, &panel("approach_loss"), dir)
}

fn parked(h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(h, SpawnMode::Ramp)?;
    settle(h, 10)?;
    assert!(
        h.flight
            .engine_status()
            .is_some_and(|engine| !engine.running)
    );
    assert!(h.flight.display_articulation().propeller_rpm < 1.);
    assert!(
        h.flight
            .display_articulation()
            .gear_compression_m
            .into_iter()
            .all(|m| m > 0.)
    );
    draw(
        h,
        &shot("ramp_gear", [0., 0.16, -0.89], [-0.45, 3.97, -0.08], 29.),
        dir,
    )?;
    draw(
        h,
        &shot(
            "ramp_main",
            [-1.135, -0.371, -0.947],
            [0.536, 0.816, 0.020],
            44.,
        ),
        dir,
    )?;
    draw(
        h,
        &shot("ramp_propeller", [0., 1.854, 0.0], [0.08, 2.49, 0.1], 42.),
        dir,
    )?;
    draw(
        h,
        &shot("ramp_quarter", [0., -0.76, 0.05], [6.8, 7.2, 0.17], 39.),
        dir,
    )
}

#[test]
#[ignore = "writes C172S model and command verification shots into $SIMULATE_VERIFY_OUT"]
fn render_c172_detail() -> Result<(), AppSimError> {
    let Some(dir) = out_dir()? else {
        return Ok(());
    };
    let mut h = VerifyHarness::new()?.ok_or_else(|| AppSimError::Screenshot {
        detail: "C172S detail shots require an offscreen GPU".to_owned(),
    })?;
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(sim_scenery::AerodromeId::NewarkKewr);
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig.set_hide_cockpit_controls(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    spawn(&mut h, SpawnMode::Threshold)?;
    settle(&mut h, 30)?;
    let model = candidate()?;
    let maps = h.rig.maps_mut().ok_or_else(|| AppSimError::Screenshot {
        detail: "C172S shot missing the aircraft renderer".to_owned(),
    })?;
    maps.truth_mut()
        .set_ownship_livery_asset(Arc::clone(&model))?;
    for shot in CLOSE {
        let mode = match shot.name {
            "dual_panel"
            | "six_pack"
            | "seatbacks"
            | "door_trim"
            | "radios"
            | "footwell"
            | "rear_bench"
            | "instruments_oblique" => OperatorViewportMode::Cockpit,
            _ => OperatorViewportMode::Chase,
        };
        h.rig.supervisor_mut().set_viewport_mode(mode);
        draw(&mut h, shot, &dir)?;
    }
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    for (yaw, pitch, name) in [
        (0., -5., "forward"),
        (2., -30., "scan"),
        (0., -55., "controls"),
        (-75., -10., "left"),
        (75., -10., "right"),
        (0., 35., "header"),
    ] {
        draw_cockpit_look(&mut h, yaw, pitch, &dir.join(format!("{name}.png")))?;
    }
    airborne(&mut h, &dir)?;
    reference::draw(&mut h, &model, &dir)?;
    radio_approach(&mut h, &dir)?;
    parked(&mut h, &dir)?;
    assert!(
        h.rig
            .maps_mut()
            .and_then(|maps| maps.truth_mut().active_ownship_asset())
            .is_some_and(|active| Arc::ptr_eq(&model, &active))
    );
    h.gpu.check_device()?;
    Ok(())
}
