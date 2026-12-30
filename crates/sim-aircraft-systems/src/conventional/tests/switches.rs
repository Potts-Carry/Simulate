//! The switches of the buses and the dimmers of the lights under a hand.

use sim_core::ControlWork;

use super::*;
use crate::{ControlId, Refused};

const BATTERY: u16 = 0;
const ALTERNATOR: u16 = 1;
const AVIONICS: u16 = 2;
const RADIO_LIGHT: u16 = 3;
const PANEL_LIGHT: u16 = 4;

/// The two halves of the master and the avionics switch after a hand put `control` to `place`.
fn after(from: [bool; 3], control: u16, place: u8) -> [bool; 3] {
    let [battery, alternator, avionics] = from;
    let mut switches = Switches {
        battery,
        alternator,
        avionics,
        ..Switches::new(false)
    };
    let id = ControlId { panel: 0, control };
    let to = ControlWork::ToDetent(place);
    SwitchPanel::new().work(&mut switches, id, to).unwrap();
    [switches.battery, switches.alternator, switches.avionics]
}

#[test]
fn the_alternator_half_goes_off_with_the_battery_half_and_not_on_alone() {
    let (off, on) = (0, 1);
    assert_eq!(after([true; 3], BATTERY, off), [false, false, true]);
    assert_eq!(after([false; 3], ALTERNATOR, on), [false; 3]);
    assert_eq!(after([false; 3], BATTERY, on), [true, false, false]);
    assert_eq!(
        after([true, false, false], ALTERNATOR, on),
        [true, true, false]
    );
    assert_eq!(after([true; 3], ALTERNATOR, off), [true, false, true]);
    assert_eq!(after([true; 3], AVIONICS, off), [true, true, false]);
    assert_eq!(after([false; 3], AVIONICS, on), [false, false, true]);
}

#[test]
fn what_is_refused_moves_nothing() {
    let panel = SwitchPanel::new();
    let mut switches = Switches::new(true);
    let at = |control| ControlId { panel: 0, control };
    for (id, work, why) in [
        (at(BATTERY), ControlWork::ToDetent(2), Refused::NoSuchPlace),
        (at(BATTERY), ControlWork::Turn(1), Refused::NotEndless),
        (at(BATTERY), ControlWork::To(1.), Refused::NotARange),
        (
            at(RADIO_LIGHT),
            ControlWork::ToDetent(0),
            Refused::NoSuchPlace,
        ),
        (
            at(PANEL_LIGHT),
            ControlWork::To(f64::NAN),
            Refused::NotFinite,
        ),
        (at(5), ControlWork::ToDetent(0), Refused::NoSuchControl),
    ] {
        assert_eq!(panel.work(&mut switches, id, work), Err(why));
        assert_eq!(switches, Switches::new(true));
    }
}

#[test]
fn the_panel_stands_as_the_switches_do() {
    let panel = SwitchPanel::new();
    panel.cockpit().check().unwrap();
    let cockpit = panel.cockpit();
    let running = panel.positions(&Switches::new(true));
    assert_eq!(cockpit.at_rest(), running, "as the model draws them");
    for (powered, place) in [(false, "off"), (true, "on")] {
        let positions = panel.positions(&Switches::new(powered));
        assert!(cockpit.fits(&positions));
        for name in ["elec.battery", "elec.alternator", "elec.avionics"] {
            assert_eq!(cockpit.stands_at(&positions, name, place), Some(true));
        }
        for name in ["elec.lighting.radio", "elec.lighting.panel"] {
            let dimmer = cockpit.find(name).unwrap();
            assert_eq!(positions.value(dimmer), Some(0.), "the lights begin dark");
        }
    }
}

#[test]
fn a_dimmer_stands_where_the_hand_left_it_and_moves_nothing_else() {
    let panel = SwitchPanel::new();
    let mut switches = Switches::new(true);
    let mut turn = |control, to| {
        let id = ControlId { panel: 0, control };
        let work = ControlWork::To(to);
        panel.work(&mut switches, id, work).unwrap();
        assert!(panel.cockpit().fits(&panel.positions(&switches)));
        switches
    };
    let lit = |radio_light_percent, panel_light_percent| Switches {
        radio_light_percent,
        panel_light_percent,
        ..Switches::new(true)
    };
    // A hand that turns slowly goes on from the very place it left.
    assert_eq!(turn(RADIO_LIGHT, 0.625), lit(0.625, 0.));
    assert_eq!(turn(PANEL_LIGHT, 37.5), lit(0.625, 37.5));
    assert_eq!(turn(RADIO_LIGHT, 130.), lit(100., 37.5), "at its stop");
    assert_eq!(turn(PANEL_LIGHT, -4.), lit(100., 0.));
}
