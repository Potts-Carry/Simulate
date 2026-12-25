use sim_core::{ControlWork, CrewAction};

use super::*;

fn detents(names: &[(&str, bool)], rest: u8) -> Travel {
    Travel::Detents {
        places: names
            .iter()
            .map(|&(name, springs_back)| Detent {
                name: name.to_owned(),
                springs_back,
            })
            .collect(),
        rest,
    }
}

fn control(id: &str, kind: ControlKind, travel: Travel, guard: Option<Guard>) -> Control {
    Control {
        id: id.to_owned(),
        label: id.to_uppercase(),
        kind,
        travel,
        guard,
        lamps: Vec::new(),
        role: None,
        source: "made for the test".to_owned(),
    }
}

const COVER: Guard = Guard {
    kind: GuardKind::Cover,
    keeps: Keeps::Every,
    shuts_to_rest: true,
};

/// A latch that keeps a lever from crossing between its first place and the rest.
const LATCH: Guard = Guard {
    kind: GuardKind::Lift,
    keeps: Keeps::Crossing(2.5),
    shuts_to_rest: false,
};

/// One panel: a switch, a start button that springs back, a covered switch, a lever with
/// a latch at its low end, a knob, and an opening.
fn cockpit() -> Cockpit {
    let lever = Travel::Range {
        least: 0.0,
        most: 60.0,
        unit: "deg".to_owned(),
        marks: vec![
            Mark {
                name: "CUT OFF".to_owned(),
                at: 0.0,
                catch: 0.5,
            },
            Mark {
                name: "IDLE".to_owned(),
                at: 5.0,
                catch: 0.5,
            },
        ],
    };
    let knob = Travel::Range {
        least: -1.0,
        most: 1.0,
        unit: String::new(),
        marks: Vec::new(),
    };
    Cockpit {
        panels: vec![Panel {
            id: "main".to_owned(),
            title: "Main".to_owned(),
            controls: vec![
                control(
                    "battery",
                    ControlKind::Toggle,
                    detents(&[("OFF", false), ("ON", false)], 0),
                    None,
                ),
                control(
                    "start",
                    ControlKind::Button,
                    detents(&[("OUT", false), ("PRESSED", true)], 0),
                    None,
                ),
                control(
                    "disconnect",
                    ControlKind::Toggle,
                    detents(&[("NORM", false), ("DISCONNECT", false)], 0),
                    Some(COVER),
                ),
                control("lever", ControlKind::Lever, lever, Some(LATCH)),
                control("knob", ControlKind::Knob, knob, None),
                control("place", ControlKind::Opening, Travel::Fixed, None),
            ],
            indicators: Vec::new(),
        }],
    }
}

fn id(cockpit: &Cockpit, name: &str) -> ControlId {
    cockpit.find(name).unwrap()
}

#[test]
fn the_inventory_is_a_cockpit_and_its_rest_fits_it() {
    let cockpit = cockpit();
    assert_eq!(cockpit.check(), Ok(()));
    let positions = cockpit.at_rest();
    assert!(cockpit.fits(&positions));
    assert_eq!(positions.detent(id(&cockpit, "battery")), Some(0));
    assert_eq!(positions.value(id(&cockpit, "lever")), Some(0.0));
    // Zero is inside the knob's range, so it rests there and not at its least value.
    assert_eq!(positions.value(id(&cockpit, "knob")), Some(0.0));
    assert_eq!(
        positions.standing(id(&cockpit, "place")).unwrap().at,
        Place::Fixed
    );
    assert_eq!(cockpit.find("nothing"), None);
    assert!(!cockpit.fits(&Positions::default()));
}

#[test]
fn a_switch_goes_where_it_has_a_place_and_nowhere_else() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let battery = id(&cockpit, "battery");
    assert_eq!(
        cockpit.work(&mut positions, battery, ControlWork::ToDetent(1)),
        Ok(())
    );
    assert_eq!(positions.detent(battery), Some(1));
    assert_eq!(cockpit.stands_at(&positions, "battery", "ON"), Some(true));
    assert_eq!(cockpit.stands_at(&positions, "battery", "OFF"), Some(false));
    assert_eq!(cockpit.stands_at(&positions, "battery", "MAYBE"), None);

    let before = positions.clone();
    assert_eq!(
        cockpit.work(&mut positions, battery, ControlWork::ToDetent(2)),
        Err(Refused::NoSuchPlace)
    );
    assert_eq!(
        cockpit.work(&mut positions, battery, ControlWork::To(0.5)),
        Err(Refused::NotARange)
    );
    assert_eq!(
        cockpit.work(&mut positions, battery, ControlWork::Guard { open: true }),
        Err(Refused::NoGuard)
    );
    let nowhere = ControlId {
        panel: 0,
        control: 99,
    };
    assert_eq!(
        cockpit.work(&mut positions, nowhere, ControlWork::Release),
        Err(Refused::NoSuchControl)
    );
    assert_eq!(
        cockpit.work(
            &mut positions,
            id(&cockpit, "place"),
            ControlWork::ToDetent(0)
        ),
        Err(Refused::NothingMoves)
    );
    // What is refused changes nothing.
    assert_eq!(positions, before);
}

#[test]
fn a_button_that_springs_back_is_held_until_the_hand_goes() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let start = id(&cockpit, "start");
    assert!(cockpit.held(&positions).is_empty());

    cockpit
        .work(&mut positions, start, ControlWork::ToDetent(1))
        .unwrap();
    assert_eq!(cockpit.held(&positions), vec![start]);
    assert_eq!(positions.detent(start), Some(1));

    cockpit
        .work(&mut positions, start, ControlWork::Release)
        .unwrap();
    assert_eq!(positions.detent(start), Some(0));
    assert!(cockpit.held(&positions).is_empty());

    // A hand taken off a switch that stays where it is put changes nothing.
    let battery = id(&cockpit, "battery");
    cockpit
        .work(&mut positions, battery, ControlWork::ToDetent(1))
        .unwrap();
    cockpit
        .work(&mut positions, battery, ControlWork::Release)
        .unwrap();
    assert_eq!(positions.detent(battery), Some(1));
}

#[test]
fn a_cover_keeps_a_switch_and_puts_it_back_when_it_is_shut() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let switch = id(&cockpit, "disconnect");
    assert_eq!(
        cockpit.work(&mut positions, switch, ControlWork::ToDetent(1)),
        Err(Refused::GuardShut)
    );
    cockpit
        .work(&mut positions, switch, ControlWork::Guard { open: true })
        .unwrap();
    cockpit
        .work(&mut positions, switch, ControlWork::ToDetent(1))
        .unwrap();
    // A cover has no spring: it stays open when the hand goes.
    cockpit
        .work(&mut positions, switch, ControlWork::Release)
        .unwrap();
    assert_eq!(
        positions.standing(switch),
        Some(Standing {
            at: Place::Detent(1),
            guard_open: true
        })
    );
    cockpit
        .work(&mut positions, switch, ControlWork::Guard { open: false })
        .unwrap();
    assert_eq!(
        positions.standing(switch),
        Some(Standing {
            at: Place::Detent(0),
            guard_open: false
        })
    );
}

#[test]
fn a_latch_keeps_a_lever_from_one_line_only_and_shuts_by_itself() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let lever = id(&cockpit, "lever");
    // From the low end the line at 2.5 is in the way of every place above it.
    assert_eq!(
        cockpit.work(&mut positions, lever, ControlWork::ToDetent(1)),
        Err(Refused::GuardShut)
    );
    // Below the line the lever is free.
    cockpit
        .work(&mut positions, lever, ControlWork::To(2.0))
        .unwrap();
    assert_eq!(positions.value(lever), Some(2.0));

    cockpit
        .work(&mut positions, lever, ControlWork::Guard { open: true })
        .unwrap();
    cockpit
        .work(&mut positions, lever, ControlWork::ToDetent(1))
        .unwrap();
    cockpit
        .work(&mut positions, lever, ControlWork::Release)
        .unwrap();
    assert_eq!(
        positions.standing(lever),
        Some(Standing {
            at: Place::At(5.0),
            guard_open: false
        })
    );
    assert_eq!(cockpit.stands_at(&positions, "lever", "IDLE"), Some(true));

    // Above the line it is free again, and stops at its end.
    cockpit
        .work(&mut positions, lever, ControlWork::To(500.0))
        .unwrap();
    assert_eq!(positions.value(lever), Some(60.0));
    assert_eq!(cockpit.stands_at(&positions, "lever", "IDLE"), Some(false));
    // Back across the line it is kept.
    assert_eq!(
        cockpit.work(&mut positions, lever, ControlWork::To(1.0)),
        Err(Refused::GuardShut)
    );
    assert_eq!(
        cockpit.work(&mut positions, lever, ControlWork::To(f64::NAN)),
        Err(Refused::NotFinite)
    );
    assert_eq!(positions.value(lever), Some(60.0));
}

#[test]
fn a_mark_catches_a_lever_that_stands_near_it() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let lever = id(&cockpit, "lever");
    cockpit
        .work(&mut positions, lever, ControlWork::Guard { open: true })
        .unwrap();
    for (value, at_idle) in [(4.4, false), (4.5, true), (5.5, true), (5.6, false)] {
        cockpit
            .work(&mut positions, lever, ControlWork::To(value))
            .unwrap();
        assert_eq!(
            cockpit.stands_at(&positions, "lever", "IDLE"),
            Some(at_idle),
            "at {value}"
        );
    }
}

#[test]
fn the_crews_action_reaches_the_control_it_names() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let battery = id(&cockpit, "battery");
    let on = CrewAction::WorkControl {
        panel_id: battery.panel,
        control_id: battery.control,
        work: ControlWork::ToDetent(1),
    };
    assert_eq!(cockpit.carry_out(&mut positions, &on), Ok(()));
    assert_eq!(positions.detent(battery), Some(1));

    let other = CrewAction::KeypadPress {
        unit_id: 0,
        key_code: 0,
    };
    assert_eq!(
        cockpit.carry_out(&mut positions, &other),
        Err(Refused::OtherAction)
    );
}

#[test]
fn the_systems_move_a_control_past_its_guard_but_only_to_a_place_it_has() {
    let cockpit = cockpit();
    let mut positions = cockpit.at_rest();
    let switch = id(&cockpit, "disconnect");
    let trip = CockpitEffect::Move {
        control: switch,
        to: Place::Detent(1),
    };
    assert_eq!(cockpit.apply(&mut positions, &trip), Ok(()));
    assert_eq!(positions.detent(switch), Some(1));
    for to in [Place::Detent(2), Place::At(0.0), Place::Fixed] {
        let wrong = CockpitEffect::Move {
            control: switch,
            to,
        };
        assert_eq!(
            cockpit.apply(&mut positions, &wrong),
            Err(Refused::NoSuchPlace)
        );
    }
    let lever = id(&cockpit, "lever");
    for to in [Place::At(61.0), Place::At(f64::NAN), Place::Detent(0)] {
        let wrong = CockpitEffect::Move { control: lever, to };
        assert_eq!(
            cockpit.apply(&mut positions, &wrong),
            Err(Refused::NoSuchPlace)
        );
    }
    assert!(cockpit.fits(&positions));
}

#[test]
fn a_wire_that_was_broken_is_not_shut_again() {
    let mut cockpit = cockpit();
    cockpit.panels[0].controls[2].guard = Some(Guard {
        kind: GuardKind::Wire,
        keeps: Keeps::Every,
        shuts_to_rest: false,
    });
    let mut positions = cockpit.at_rest();
    let switch = id(&cockpit, "disconnect");
    // Shutting a wire that is whole is nothing.
    assert_eq!(
        cockpit.work(&mut positions, switch, ControlWork::Guard { open: false }),
        Ok(())
    );
    cockpit
        .work(&mut positions, switch, ControlWork::Guard { open: true })
        .unwrap();
    assert_eq!(
        cockpit.work(&mut positions, switch, ControlWork::Guard { open: false }),
        Err(Refused::WireBroken)
    );
    cockpit
        .work(&mut positions, switch, ControlWork::Release)
        .unwrap();
    assert!(positions.standing(switch).unwrap().guard_open);
}

#[test]
fn role_queries_find_single_multiple_and_missing_roles_in_order() {
    let mut cockpit = cockpit();
    cockpit.panels[0].controls[0].role = Some(Role::LandingLight);
    cockpit.panels[0].controls[1].role = Some(Role::LandingLight);
    cockpit.panels[0].controls[3].role = Some(Role::ThrustLever(0));
    cockpit.panels[0].controls[4].role = Some(Role::WheelBrake);

    let lights: Vec<_> = cockpit
        .by_role(Role::LandingLight)
        .map(|(_, c)| c.id.as_str())
        .collect();
    assert_eq!(lights, ["battery", "start"]);

    let brake: Vec<_> = cockpit
        .by_role(Role::WheelBrake)
        .map(|(_, c)| c.id.as_str())
        .collect();
    assert_eq!(brake, ["knob"]);

    assert_eq!(cockpit.by_role(Role::Pitch).count(), 0);

    let all: Vec<_> = cockpit
        .controls_with_role()
        .map(|(_, c, role)| (c.id.as_str(), role))
        .collect();
    assert_eq!(
        all,
        [
            ("battery", Role::LandingLight),
            ("start", Role::LandingLight),
            ("lever", Role::ThrustLever(0)),
            ("knob", Role::WheelBrake),
        ]
    );
}

mod check;
mod endless;
