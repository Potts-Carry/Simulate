//! Installed avionics beside the tablet and the keyboard, on a flight as the app flies it.

mod on_screen;

use std::cell::RefCell;
use std::rc::Rc;

use sim_avionics_bay::RoutePoint;
use sim_core::ControlInputs;

use super::*;
use crate::bench::Bench;
use crate::map_rig::ScenerySource;
use crate::tests::two_axis::panel::{TwoAxisPanel, Watch};
use crate::tests::two_axis::{Shelf, State, TwoAxis, TwoAxisMaker};

const FRAME_S: f64 = 0.05;
const CRUISE: ControlInputs = ControlInputs {
    pitch: 0.0,
    roll: 0.0,
    yaw: 0.0,
    throttle: 0.72,
};

/// What a test sees of the avionics made up for it.
struct Seen {
    panel: Rc<RefCell<Watch>>,
    shelf: Rc<Shelf>,
}

/// The equipment of N642SP, whose panel and maker are watched.
fn equipment() -> (Equipment, Seen) {
    let maker = TwoAxisMaker::for_livery("n642sp");
    let panel = TwoAxisPanel::default();
    let seen = Seen {
        panel: Rc::clone(&panel.watch),
        shelf: Rc::clone(&maker.shelf),
    };
    let equipment = Equipment::default().with(Rc::new(maker), Box::new(panel));
    (equipment, seen)
}

fn bench() -> (Bench, Seen) {
    let (equipment, seen) = equipment();
    (Bench::new(equipment).unwrap(), seen)
}

/// The same in a window of `size_px` over the ground on this disk; `None` on a computer
/// that cannot draw.
fn on_a_screen(size_px: [u32; 2]) -> Option<(Bench, Seen)> {
    let (equipment, seen) = equipment();
    let bench = Bench::over(ScenerySource::Catalog, equipment, size_px).unwrap();
    Some((bench?, seen))
}

fn state(bench: &Bench) -> State {
    TwoAxis::of(bench.avionics().unwrap()).state.clone()
}

fn on_panel(bench: &Bench) -> Vec<String> {
    let route = bench.avionics().unwrap().route();
    route.into_iter().map(|point| point.ident).collect()
}

fn press(bench: &mut Bench, action: CockpitAction) -> bool {
    let rig = bench.screen.as_mut().map(|screen| &mut screen.rig);
    bench.desk.press_key(action, &mut bench.flight, rig)
}

#[test]
fn a_change_of_the_route_on_one_reaches_the_other() {
    let (mut bench, _) = bench();
    bench.enter_on_tablet(&["KDOV", "ENO", "KPHL"]);
    bench.attend();
    assert_eq!(on_panel(&bench), ["KDOV", "ENO", "KPHL"]);

    let set = bench.avionics_mut().unwrap();
    let mut route = set.route();
    route.remove(1);
    set.set_route(&route);
    bench.attend();
    assert_eq!(bench.tablet_route(), ["KDOV", "KPHL"]);
    bench.attend();
    assert_eq!(on_panel(&bench), ["KDOV", "KPHL"], "it does not come back");

    bench.avionics_mut().unwrap().set_route(&[]);
    bench.attend();
    assert!(bench.tablet_route().is_empty());
}

#[test]
fn a_new_set_gets_the_route_of_the_tablet() {
    let (mut bench, seen) = bench();
    bench.enter_on_tablet(&["KPHL"]);
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    bench.wear("n172sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    assert!(bench.avionics().is_none());
    bench.enter_on_tablet(&["KDOV", "ENO"]);
    bench.wear("n642sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    assert!(seen.shelf.log().iter().any(|line| line == "N642SP off"));
    assert_eq!(on_panel(&bench), ["KDOV", "ENO"]);
    assert_eq!(bench.tablet_route(), ["KDOV", "ENO"]);
}

#[test]
fn a_route_that_only_the_avionics_remember_is_shown_on_the_tablet() {
    let (mut bench, _) = bench();
    bench.avionics_mut().unwrap().set_route(&[RoutePoint {
        ident: "KPHL".to_owned(),
        latitude_deg: 39.872,
        longitude_deg: -75.241,
    }]);
    bench.restart().unwrap();
    bench.attend();
    assert_eq!(bench.tablet_route(), ["KPHL"]);
    assert_eq!(on_panel(&bench), ["KPHL"]);
}

#[test]
fn one_autopilot_flies_at_a_time() {
    let (mut bench, _) = bench();
    bench.fly(1.0, FRAME_S, CRUISE).unwrap();
    bench.enter_on_tablet(&["ENO", "KPHL"]);
    bench.engage_on_tablet();
    bench.fly(1.0, FRAME_S, CRUISE).unwrap();
    assert!(!bench.tablet_flies(), "the tablet handed it over");
    let set = state(&bench);
    assert!(set.flying && set.follows_route);
    assert_eq!(on_panel(&bench), ["ENO", "KPHL"]);

    // The other tail has no avionics to hand it to.
    bench.wear("n172sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    bench.engage_on_tablet();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    assert!(bench.tablet_flies());
}

#[test]
fn the_tablet_shows_the_point_the_avionics_fly_to() {
    let (mut bench, _) = bench();
    bench.enter_on_tablet(&["KDOV", "ENO", "KPHL"]);
    bench.attend();
    TwoAxis::of_mut(bench.avionics_mut().unwrap()).state.active = 2;
    follow_active_point(&bench.flight, &mut bench.tablet);
    assert_eq!(bench.tablet.progress.to_fix, Some(2));
}

#[test]
fn keys_stand_for_the_knobs() {
    let (mut bench, _) = bench();
    bench.fly(0.5, FRAME_S, CRUISE).unwrap();
    assert!(press(&mut bench, CockpitAction::ToggleAutopilot), "its own");
    assert!(state(&bench).flying);
    let shared = [
        (CockpitAction::HeadingBugLeft, PanelKey::HeadingLeft),
        (CockpitAction::HeadingBugRight, PanelKey::HeadingRight),
        (CockpitAction::SyncHeadingBug, PanelKey::HeadingSync),
        (CockpitAction::BaroDown, PanelKey::BaroDown),
        (CockpitAction::BaroUp, PanelKey::BaroUp),
        (CockpitAction::SyncBaroQnh, PanelKey::BaroLocal),
    ];
    for (action, key) in shared {
        assert!(!press(&mut bench, action), "the instruments have it too");
        assert_eq!(state(&bench).keys.last(), Some(&key));
    }
    assert!(!press(&mut bench, CockpitAction::ToggleHud));

    bench.wear("n172sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    for action in [CockpitAction::ToggleAutopilot, CockpitAction::TogglePfd] {
        assert!(!press(&mut bench, action), "an aircraft with dials");
    }
}

#[test]
fn the_panel_is_told_which_set_is_flown_and_when_none_is() {
    let (mut bench, seen) = bench();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    let first = seen.panel.borrow().unit;
    assert!(first.is_some());
    bench.restart().unwrap();
    bench.attend();
    let second = seen.panel.borrow().unit;
    assert!(second.is_some() && second != first, "another set");
    bench.wear("n172sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    assert_eq!(seen.panel.borrow().unit, None);
    bench.wear("n642sp").unwrap();
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    assert!(seen.panel.borrow().unit.is_some());
    bench.close();
    assert_eq!(seen.panel.borrow().unit, None, "the app is closed");
    assert_eq!(seen.shelf.log().last().unwrap(), "N642SP off");
}
