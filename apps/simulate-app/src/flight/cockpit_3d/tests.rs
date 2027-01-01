//! The switches of a 172S's buses and the dimmers of its lights, worked by a hand in the drawn
//! cockpit.

use std::rc::Rc;

use glam::{DMat4, DVec3, Vec3};
use sim_aircraft_systems::Place;
use sim_avionics_bay::PanelControl;
use sim_cockpit_3d::{PointerEvent, PointerSession, PoseBuffer};
use sim_core::ControlInputs;
use sim_maplibre::{BuiltinAirframe, UsdAircraftAsset};
use sim_scenario::SimTimeScale;
use sim_scenery::{AerodromeId, OsmAerodromeDiagram};
use winit::keyboard::KeyCode;

use super::*;
use crate::flight::SpawnMode;
use crate::keyboard::auxiliary;
use crate::tests::one_bus::OneBusMaker;
use crate::tests::one_bus::steady::fifty_hz;
use crate::tests::two_axis::TwoAxisMaker;

mod dimmers;
mod lamps;
mod plate;
mod yoke;

const TAILS: [&str; 2] = ["n642sp", "n172sp"];
const BATTERY: &str = "elec.battery";
const ALTERNATOR: &str = "elec.alternator";
const AVIONICS: &str = "elec.avionics";
const SWITCHES: [&str; 3] = [BATTERY, ALTERNATOR, AVIONICS];

const WINDOW: [u32; 2] = [960, 600];
/// Between two pixels tried, each way.
const APART: usize = 2;

/// The two ends of a switch.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Upper,
    Lower,
}
use End::{Lower, Upper};

/// The 172S under the livery `tail`, with or without avionics that bring a key.
fn flying(tail: &'static str, equipped: bool) -> Flight {
    let mut flight = Flight::new().unwrap();
    if equipped {
        let menu = PanelControl::key("main_display", "menu", "MENU");
        let maker = TwoAxisMaker::for_livery(tail).with_controls(vec![menu]);
        flight.equip(vec![Rc::new(maker)]).unwrap();
    }
    flight.select_livery("c172s", tail).unwrap();
    flight.restart().unwrap();
    flight
}

fn wait(flight: &mut Flight, seconds: f64) {
    let still = ControlInputs::default();
    for _ in 0..(seconds * 10.0).round() as u32 {
        let ran = flight.advance_by(0.1, still, SimTimeScale::RealTime);
        ran.unwrap();
    }
}

fn poses(flight: &Flight) -> PoseBuffer {
    let (_, positions) = flight.cockpit_3d_state().unwrap();
    let mut poses = PoseBuffer::default();
    flight.pose_cockpit(&positions, false, &mut poses);
    poses
}

/// The line of sight through the uppermost or the lowest pixel at which a pilot who looks at
/// the panel points at the control `name`.
fn sight(flight: &Flight, name: &str, end: End) -> Ray {
    let mut look = LookOffset::default();
    look.nudge(0.0, -20_f64.to_radians());
    let scene = flight.cockpit_3d_scene().unwrap();
    let (cockpit, positions) = flight.cockpit_3d_state().unwrap();
    let (wanted, poses) = (cockpit.find(name), poses(flight));
    let [wide, high] = WINDOW;
    let pixels = (0..high)
        .step_by(APART)
        .flat_map(|y| (0..wide).step_by(APART).map(move |x| [x, y]));
    let mut sights = pixels.filter_map(|at| {
        let ray = flight.cockpit_ray(&look, at.map(f64::from), WINDOW)?;
        let hit = scene.pick(ray, &positions, &poses)?;
        (Some(hit.control) == wanted).then_some(ray)
    });
    let found = match end {
        Upper => sights.next(),
        Lower => sights.last(),
    };
    found.unwrap_or_else(|| panic!("{name} is out of reach"))
}

/// Tells `hand` of `event`, and the flight of what it did.
fn hands_on(flight: &mut Flight, hand: &mut PointerSession, event: PointerEvent) {
    let scene = Arc::clone(flight.cockpit_3d_scene().unwrap());
    let (now, poses) = (flight.now(), poses(flight));
    let (cockpit, positions) = flight.cockpit_3d_state().unwrap();
    for action in hand.handle(event, now, cockpit, &scene, &positions, &poses) {
        assert!(flight.work(action), "{action:?}");
    }
}

/// A click on one end of the switch `name`, and the aircraft's next steps.
fn press(flight: &mut Flight, name: &str, end: End) {
    let ray = sight(flight, name, end);
    let mut hand = PointerSession::default();
    hands_on(flight, &mut hand, PointerEvent::Press { hand: 0, ray });
    hands_on(flight, &mut hand, PointerEvent::Release { hand: 0 });
    wait(flight, 0.1);
}

fn strike(flight: &mut Flight, code: KeyCode) {
    assert!(auxiliary::key(flight, code, true, true, false));
    auxiliary::key(flight, code, true, false, false);
    wait(flight, 0.1);
}

/// Which of the switches are on. Each is drawn where it stands, and stands where the electrics
/// have it.
fn on(flight: &Flight) -> [bool; 3] {
    let stands = SWITCHES.map(|name| {
        let id = flight.control_called(name).unwrap();
        flight.standing(id).unwrap().at == Place::Detent(1)
    });
    let (scene, poses) = (flight.cockpit_3d_scene().unwrap(), poses(flight));
    let parts = ["MasterBattery", "MasterAlternator", "AvionicsSwitch"];
    let drawn = parts.map(|part| {
        let path = format!("/C172/Cabin/InstrumentPanel/Surround/{part}");
        let prim = scene.prim_index(&path).unwrap();
        poses.prim_transform(prim).unwrap() == DMat4::IDENTITY
    });
    assert_eq!(drawn, stands);
    let switches = flight.system_controls().unwrap().auxiliary;
    let of_the_plant = [switches.battery, switches.alternator, switches.avionics];
    assert_eq!(of_the_plant, stands);
    stands
}

#[test]
fn a_hand_throws_the_switches_of_either_172s_with_avionics_or_without() {
    for (tail, equipped) in TAILS.into_iter().flat_map(|t| [(t, false), (t, true)]) {
        let mut flight = flying(tail, equipped);
        assert_eq!(
            flight.control_called("main_display.menu").is_some(),
            equipped
        );
        assert_eq!(flight.unplaced_controls(), Vec::<String>::new());
        wait(&mut flight, 0.1);
        assert_eq!(on(&flight), [true; 3], "{tail}");
        let mut after = |name, end| {
            press(&mut flight, name, end);
            on(&flight)
        };
        assert_eq!(after(AVIONICS, Upper), [true; 3], "it is on already");
        assert_eq!(after(AVIONICS, Lower), [true, true, false]);
        assert_eq!(after(AVIONICS, Upper), [true; 3]);
        assert_eq!(after(ALTERNATOR, Lower), [true, false, true]);
        assert_eq!(after(ALTERNATOR, Upper), [true; 3]);
        // The alternator half goes off with the battery half and does not go on alone.
        assert_eq!(after(BATTERY, Lower), [false, false, true]);
        assert_eq!(after(ALTERNATOR, Upper), [false, false, true]);
        assert_eq!(after(BATTERY, Upper), [true, false, true]);
        assert_eq!(after(ALTERNATOR, Upper), [true; 3]);
    }
}

#[test]
fn a_switch_is_drawn_where_a_key_put_it() {
    for tail in TAILS {
        let mut flight = flying(tail, false);
        let mut after = |code| {
            strike(&mut flight, code);
            on(&flight)
        };
        assert_eq!(after(KeyCode::Digit8), [true, true, false], "{tail}");
        assert_eq!(after(KeyCode::Digit7), [true, false, false]);
        assert_eq!(after(KeyCode::Digit6), [false; 3]);
        assert_eq!(after(KeyCode::Digit6), [true, true, false]);
        press(&mut flight, AVIONICS, Upper);
        assert_eq!(
            on(&flight),
            [true; 3],
            "the hand goes on where the key left it"
        );
    }
}

#[test]
fn on_a_cold_ramp_they_are_off_and_a_flight_taken_back_has_them_as_they_were() {
    let field = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr).unwrap();
    for tail in TAILS {
        let mut flight = flying(tail, true);
        let ramp = SpawnMode::Ramp;
        flight.spawn_at_aerodrome(&field, 0, ramp).unwrap();
        assert_eq!(on(&flight), [false; 3], "{tail}: from the first instant");
        wait(&mut flight, 3.0);
        press(&mut flight, BATTERY, Upper);
        press(&mut flight, AVIONICS, Upper);
        assert_eq!(on(&flight), [true, false, true]);
        wait(&mut flight, 1.0);
        let back_s = flight.rewind_by_seconds(2.0).unwrap();
        assert!(back_s > 1.2, "{back_s}");
        assert_eq!(on(&flight), [false; 3]);
    }
}

/// The middle of every place to touch lies in the part that moves with it.
#[test]
fn a_place_of_the_manifest_is_at_its_part_of_the_model() {
    let package = sim_pack::builtin_c172s_package().unwrap();
    let places = package.asset(CONTROLS_ASSET_PATH).unwrap();
    let places: serde_json::Value = serde_json::from_slice(places).unwrap();
    for (tail, every) in [
        (BuiltinAirframe::N642sp, true),
        (BuiltinAirframe::N172sp, false),
    ] {
        let model = UsdAircraftAsset::builtin(tail).unwrap();
        let mut found = 0;
        for place in places["controls"].as_array().unwrap() {
            let of_avionics = place["avionics"] == true;
            let Some(touch) = place["touch"].get(0).filter(|_| every || !of_avionics) else {
                continue;
            };
            let path = place["prims"]["moving"][0].as_str().unwrap();
            let part = model.parts().iter().find(|part| part.prim_path == path);
            let part = part.unwrap_or_else(|| panic!("{path} is not in the model"));
            let corners = part.vertices.iter().map(|vertex| {
                let at = Vec3::from(vertex.position).as_dvec3();
                part.rest_to_aircraft.transform_point3(at)
            });
            let none = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            let (low, high) = corners.fold(none, |(a, b), at| (a.min(at), b.max(at)));
            let middle: [f64; 3] = serde_json::from_value(touch["centre"].clone()).unwrap();
            let middle = DVec3::from(middle);
            assert_eq!(middle.clamp(low, high), middle, "{path}");
            found += 1;
        }
        assert!(found >= SWITCHES.len());
    }
}

/// A maker's systems have their own switches, and the keys of the avionics keep their places.
#[test]
fn a_172s_with_systems_of_its_own_has_not_these_switches() {
    let mut flight = flying("n642sp", true);
    let systems = OneBusMaker::of("c172s").stepping_every(fifty_hz());
    flight.equip_systems(vec![Rc::new(systems)]).unwrap();
    let scene = flight.cockpit_3d_scene().unwrap();
    for name in SWITCHES.into_iter().chain(dimmers::NAMES) {
        assert_eq!(flight.control_called(name), None);
        assert!(scene.left_out().iter().any(|left| left == name));
    }
    let menu = flight.control_called("main_display.menu").unwrap();
    assert!(scene.reaches(menu));
}
