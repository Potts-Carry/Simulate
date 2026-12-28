//! The panel of installed avionics in the cockpit, on a real graphics device.

use std::time::Duration;

use sim_maplibre::HostGpu;
use sim_scenario::{OperatorViewportMode, ScenarioWorld};

use super::*;
use crate::avionics_panel::{Finger, FingerPhase};
use crate::cockpit_rig::SafeAreaInsets;
use crate::map_rig::{AvionicsPreset, PFD_SVS_MAP};
use crate::tests::two_axis::panel::NOTCH_DEG;
use crate::tests::two_axis::turn_deg;

const WINDOW: [u32; 2] = [640, 360];
/// A place on the panel, and one above it.
const ON_PANEL: [f64; 2] = [320.0, 300.0];
const ABOVE: [f64; 2] = [200.0, 60.0];

fn draw(bench: &mut Bench) {
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    bench.draw_blocking(1).unwrap();
}

fn covered(bench: &Bench) -> bool {
    bench.screen.as_ref().unwrap().rig.dock_covered()
}

fn finger(id: u64, phase: FingerPhase, at_px: [f64; 2]) -> Finger {
    Finger { id, phase, at_px }
}

#[test]
fn the_avionics_are_told_the_runway_the_tower_uses() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    bench.fly(0.2, FRAME_S, CRUISE).unwrap();
    let rig = &bench.screen.as_ref().unwrap().rig;
    let told = rig.runway_in_use(&bench.flight);
    assert!(told.is_some());
    assert_eq!(state(&bench).seen.unwrap().runway, told);
}

#[test]
fn the_panel_takes_the_place_of_the_docked_instruments() {
    let Some((mut bench, seen)) = on_a_screen(WINDOW) else {
        return;
    };
    let quads = |bench: &Bench| {
        let rig = &bench.screen.as_ref().unwrap().rig;
        rig.overlay_quads(ScenarioWorld::EarthGlobe).len()
    };
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    let preset = AvionicsPreset::SingleMovingMap;
    rig.set_avionics_preset(preset).unwrap();
    bench.wear("n172sp").unwrap();
    draw(&mut bench);
    let docked = quads(&bench);
    assert!(!covered(&bench) && seen.panel.borrow().drawn == 0);

    bench.wear("n642sp").unwrap();
    draw(&mut bench);
    draw(&mut bench);
    assert!(covered(&bench));
    assert_eq!(seen.panel.borrow().drawn, 2, "once a frame");
    // One quad in place of the PFD and the HSI.
    assert_eq!(quads(&bench), docked - 1);

    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_show_instruments(false);
    assert!(!covered(&bench), "hidden with the instruments");
    draw(&mut bench);
    assert_eq!(seen.panel.borrow().drawn, 3, "for the screens of the deck");
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    let chart = OperatorViewportMode::ChartMap;
    rig.supervisor_mut().set_viewport_mode(chart);
    draw(&mut bench);
    assert_eq!(seen.panel.borrow().drawn, 3, "nobody would see it");
}

#[test]
fn maps_under_the_panel_are_not_drawn() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_avionics_preset(AvionicsPreset::GlassCockpit)
        .unwrap();
    for (livery, unseen) in [("n172sp", false), ("n642sp", true)] {
        bench.wear(livery).unwrap();
        // It covers the dock from the frame after it was first drawn.
        for _ in 0..2 {
            bench.fly(1.0, FRAME_S, CRUISE).unwrap();
            bench.draw_blocking(1).unwrap();
        }
        let now = bench.flight.display_instant();
        let now = now.duration_since(SimInstant::START).as_seconds();
        let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
        let synthetic_view = maps.avionics().get(PFD_SVS_MAP).unwrap();
        let left_alone = synthetic_view.is_due(Duration::from_secs_f64(now));
        assert_eq!(left_alone, unseen, "{livery}");
    }
}

#[test]
fn a_panel_that_fills_the_window_hides_the_corner_map() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    draw(&mut bench);
    let corner = |bench: &Bench| {
        let rig = &bench.screen.as_ref().unwrap().rig;
        rig.efb_chrome(ScenarioWorld::EarthGlobe).is_some()
    };
    assert!(corner(&bench));
    assert!(press(&mut bench, CockpitAction::TogglePfd), "its next size");
    assert!(!corner(&bench));
    bench.next_panel_size();
    assert!(corner(&bench));
}

#[test]
fn a_finger_on_the_panel_works_the_avionics() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    let down = finger(3, FingerPhase::Down, ON_PANEL);
    assert!(!bench.touch(down), "nothing is drawn yet");
    draw(&mut bench);
    assert!(!bench.touch(finger(3, FingerPhase::Down, ABOVE)));
    assert!(bench.touch(down));
    assert!(state(&bench).flying);
    // The finger is the panel's until it is lifted, wherever it goes.
    assert!(bench.touch(finger(3, FingerPhase::Move, ABOVE)));
    assert!(!bench.touch(finger(4, FingerPhase::Move, ABOVE)));
    assert!(bench.touch(finger(3, FingerPhase::Up, ABOVE)));
    assert!(!bench.touch(finger(3, FingerPhase::Move, ABOVE)));

    let before = state(&bench).selected_deg;
    assert!(!bench.turn(ABOVE, 2.0));
    assert!(bench.turn(ON_PANEL, 2.0));
    let turned = turn_deg(before, state(&bench).selected_deg);
    assert!((turned - 2.0 * NOTCH_DEG).abs() < 1e-9);
}

#[test]
fn the_receiver_hears_the_aircraft_on_the_air() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    let script = br#"{
        "schema_version": 1,
        "spawns": [{
            "id": "orbit",
            "aircraft_id": "p38g",
            "callsign": "ORBIT38",
            "transponder": true,
            "mode": {
                "kind": "orbit",
                "center_lat_deg": 39.125,
                "center_lon_deg": -75.460,
                "altitude_msl_m": 600.0,
                "radius_m": 1200.0,
                "speed_kt": 180.0,
                "clockwise": true,
                "phase_deg": 0.0
            }
        }]
    }"#;
    bench.flight.load_npc_script_bytes(script).unwrap();
    for _ in 0..12 {
        bench.fly(0.5, FRAME_S, CRUISE).unwrap();
        bench.draw_blocking(1).unwrap();
    }
    let heard = state(&bench).seen.unwrap().traffic;
    let named = heard.iter().find(|(ident, _)| ident == "ORBIT38");
    let (_, age_s) = named.expect("it sends its callsign");
    assert!(*age_s < 5.0, "{heard:?}");
}

#[test]
fn the_panel_keeps_clear_of_the_edges_and_gets_new_maps() {
    let Some((mut bench, seen)) = on_a_screen(WINDOW) else {
        return;
    };
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    let covered = SafeAreaInsets::from_lengths([64.0, 0.0, 4.0, 0.0], [640.0, 360.0]);
    rig.set_safe_area(covered);
    draw(&mut bench);
    let margins = seen.panel.borrow().margins_px;
    let off = margins.iter().zip([64.0, 8.0, 8.0, 8.0]);
    assert!(
        off.map(|(a, b)| (a - b).abs()).all(|px| px < 0.01),
        "{margins:?}"
    );
    let zoom = |seen: &Seen| {
        let watch = seen.panel.borrow();
        watch.maps.as_ref().map(|maps| maps.offline_dem_zoom)
    };
    let before = zoom(&seen).expect("the rig has maps");
    assert!(before.is_some(), "the terrain is on this disk");

    let screen = bench.screen.as_mut().unwrap();
    let gpu = HostGpu {
        instance: screen.gpu.instance.clone(),
        adapter: screen.gpu.adapter.clone(),
        device: screen.gpu.device.clone(),
        queue: screen.gpu.queue.clone(),
    };
    screen.rig.rebuild_maps(gpu, Some(&ScenerySource::Catalog));
    assert_eq!(zoom(&seen), None, "it let go of the old ones");
    draw(&mut bench);
    assert_eq!(zoom(&seen), Some(before));
}

#[test]
fn a_panel_on_another_device_is_known_to_the_app() {
    let Some((bench, seen)) = on_a_screen(WINDOW) else {
        return;
    };
    let rig = &bench.screen.as_ref().unwrap().rig;
    assert!(!rig.panel_shown_elsewhere());
    seen.panel.borrow_mut().elsewhere = true;
    assert!(rig.panel_shown_elsewhere());
}
