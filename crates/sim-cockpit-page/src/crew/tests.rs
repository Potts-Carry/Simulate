use sim_aircraft_systems::{ChecklistKind, Condition, Place, Positions, Signal};
use sim_core::TICKS_PER_SECOND;

use super::*;
use crate::made_up::{self, at_least, is, item, list, said, stands};

fn seconds(count: u64) -> TickSpan {
    TickSpan::from_ticks(TICKS_PER_SECOND * count)
}

/// The instant after `steps` steps.
fn after(steps: u64) -> SimInstant {
    SimInstant::START.advanced(TickSpan::from_ticks(TICKS_PER_SECOND / 10 * steps))
}

/// Stands in for a flight: it carries out what the crew does, by the cockpit's rules, and
/// then lets `systems` answer.
struct Flight<F> {
    cockpit: Cockpit,
    positions: Positions,
    signals: Vec<Signal>,
    told: Vec<Option<f64>>,
    steps: u64,
    /// Everything the crew did: the step, the control, the work.
    did: Vec<(u64, String, ControlWork)>,
    systems: F,
}

impl<F: FnMut(&Cockpit, &mut Positions, &mut [Option<f64>], u64)> Flight<F> {
    fn new(systems: F) -> Self {
        let cockpit = made_up::cockpit();
        let (signals, told) = made_up::signals();
        Self {
            positions: cockpit.at_rest(),
            cockpit,
            signals,
            told,
            steps: 0,
            did: Vec::new(),
            systems,
        }
    }

    fn step(&mut self, crew: &mut AutomaticCrew) {
        let view = CockpitView {
            cockpit: &self.cockpit,
            positions: &self.positions,
            signals: &self.signals,
            told: &self.told,
        };
        for action in crew.step(&view, after(self.steps)) {
            let CrewAction::WorkControl {
                panel_id,
                control_id,
                work,
            } = action
            else {
                panic!("the crew did something else than work a control: {action:?}");
            };
            let id = ControlId {
                panel: panel_id,
                control: control_id,
            };
            self.did
                .push((self.steps, name_of(&self.cockpit, id), work));
            self.cockpit
                .carry_out(&mut self.positions, &action)
                .unwrap();
        }
        (self.systems)(
            &self.cockpit,
            &mut self.positions,
            &mut self.told,
            self.steps,
        );
        self.steps += 1;
    }

    /// Runs the crew to its end, and fails if it has none.
    fn run(&mut self, crew: &mut AutomaticCrew) {
        while !crew.is_finished() {
            assert!(self.steps < 10_000, "the crew does not come to an end");
            self.step(crew);
        }
    }

    fn at(&self, control: &str) -> Standing {
        let id = self.cockpit.find(control).unwrap();
        self.positions.standing(id).unwrap()
    }

    fn worked(&self) -> Vec<(u64, &str, ControlWork)> {
        self.did
            .iter()
            .map(|(step, control, work)| (*step, control.as_str(), *work))
            .collect()
    }
}

/// Systems that do nothing.
fn idle(_: &Cockpit, _: &mut Positions, _: &mut [Option<f64>], _: u64) {}

fn crew(items: Vec<Item>) -> AutomaticCrew {
    AutomaticCrew::new(list("l", "L", ChecklistKind::Normal, items), seconds(5))
}

fn one(answer: &str, control: Option<&str>, done_when: Condition) -> AutomaticCrew {
    crew(vec![item("Item", answer, control, done_when)])
}

const OPEN: ControlWork = ControlWork::Guard { open: true };

#[test]
fn it_opens_the_guard_first_and_goes_from_detent_to_detent() {
    let mut flight = Flight::new(idle);
    // A gate keeps the selector from the way between AUTO, the second place, and ON.
    let mut crew = one("ON", None, stands("beacon", "ON"));
    flight.run(&mut crew);
    let did = [
        (0, "beacon", ControlWork::ToDetent(1)),
        (1, "beacon", OPEN),
        (2, "beacon", ControlWork::ToDetent(2)),
        (3, "beacon", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
    let shut_at_on = Standing {
        at: Place::Detent(2),
        guard_open: false,
    };
    assert_eq!(flight.at("beacon"), shut_at_on);
    assert_eq!(crew.report()[0].outcome, Outcome::Done { at: after(3) });
    assert!(crew.did_all());
}

#[test]
fn it_leaves_a_cover_open_that_would_put_the_switch_back() {
    let mut flight = Flight::new(idle);
    let mut crew = one("ON", None, stands("dump", "ON"));
    flight.run(&mut crew);
    let did = [(0, "dump", OPEN), (1, "dump", ControlWork::ToDetent(1))];
    assert_eq!(flight.worked(), did);
    assert!(flight.at("dump").guard_open);
}

#[test]
fn it_puts_a_lever_to_a_mark_behind_its_latch() {
    let mut flight = Flight::new(idle);
    let cut = item("Thrust", "CUT OFF", None, stands("thrust.left", "CUT OFF"));
    let mut crew = crew(vec![cut]);
    flight.run(&mut crew);
    // From 0 to -10 the lever crosses the line at -0.5 that its latch keeps.
    let did = [
        (0, "thrust.left", OPEN),
        (1, "thrust.left", ControlWork::ToDetent(0)),
        (2, "thrust.left", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
    assert_eq!(flight.at("thrust.left").at, Place::At(-10.0));
}

/// Systems whose starter runs once the start switch was held for ten steps.
fn starter() -> impl FnMut(&Cockpit, &mut Positions, &mut [Option<f64>], u64) {
    let mut held = 0;
    move |cockpit, positions, told, _| {
        let switch = cockpit.find("start.left").unwrap();
        if positions.detent(switch) == Some(2) {
            held += 1;
        }
        // The last signal is the starter's: 0 off, 1 running.
        *told.last_mut().unwrap() = Some(if held >= 10 { 1.0 } else { 0.0 });
    }
}

#[test]
fn it_holds_what_springs_back_until_the_condition_holds() {
    let mut flight = Flight::new(starter());
    let mut crew = one("start", Some("start.left"), is("starter", "running"));
    flight.run(&mut crew);
    // At START from step 1 on; held for the tenth time in step 10, seen in step 11.
    let did = [
        (0, "start.left", ControlWork::ToDetent(1)),
        (1, "start.left", ControlWork::ToDetent(2)),
        (11, "start.left", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
    assert_eq!(crew.report()[0].outcome, Outcome::Done { at: after(11) });
    assert_eq!(flight.at("start.left").at, Place::Detent(0));
}

#[test]
fn it_holds_the_only_place_that_is_held_when_the_answer_names_none() {
    let mut flight = Flight::new(|cockpit: &Cockpit, at: &mut Positions, told: &mut [_], _| {
        if at.detent(cockpit.find("test").unwrap()) == Some(1) {
            *told.last_mut().unwrap() = Some(1.0);
        }
    });
    let mut crew = one("CHECK", Some("test"), is("starter", "running"));
    flight.run(&mut crew);
    let did = [
        (0, "test", ControlWork::ToDetent(1)),
        (1, "test", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
}

#[test]
fn it_does_not_take_an_old_press_for_the_next() {
    let press = || item("Lamps", "TEST", None, stands("test", "PRESSED"));
    let mut flight = Flight::new(idle);
    let mut crew = crew(vec![press(), press()]);
    flight.run(&mut crew);
    let did = [
        (0, "test", ControlWork::ToDetent(1)),
        (1, "test", ControlWork::Release),
        (2, "test", ControlWork::ToDetent(1)),
        (3, "test", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
}

#[test]
fn it_says_only_what_it_was_told_to_say() {
    let items = || {
        vec![
            item("Walk around", "COMPLETE", None, said("walk_around")),
            item("Doors", "CLOSED", None, said("doors")),
            item("Battery", "ON", None, stands("battery", "ON")),
        ]
    };
    let mut flight = Flight::new(idle);
    let mut short = crew(items()).saying(["walk_around"]);
    flight.run(&mut short);
    let why = NotDone::NotSaid {
        name: "doors".to_owned(),
    };
    let outcomes: Vec<Outcome> = short.report().iter().map(|r| r.outcome.clone()).collect();
    let wanted = [
        Outcome::AlreadySo { at: after(0) },
        Outcome::NotDone { at: after(0), why },
        Outcome::NotReached,
    ];
    assert_eq!(outcomes, wanted);
    assert!(!short.did_all());
    assert_eq!(flight.worked(), []);
    // Told to go on, it does the rest and still reports the one it could not say.
    let mut on = crew(items())
        .saying(["walk_around"])
        .after_failure(AfterFailure::GoOn);
    flight.run(&mut on);
    assert_eq!(flight.at("battery").at, Place::Detent(1));
    assert!(matches!(on.report()[1].outcome, Outcome::NotDone { .. }));
    assert!(matches!(on.report()[2].outcome, Outcome::Done { .. }));
    assert!(!on.did_all());
}

/// The one thing `crew` could not do, and when it gave up.
fn failure(crew: &AutomaticCrew) -> (SimInstant, NotDone) {
    match &crew.report()[0].outcome {
        Outcome::NotDone { at, why } => (*at, why.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_reports_what_did_not_come_about_in_time() {
    // The bus is told at 24.3 V and stays there. Five seconds are fifty steps.
    let mut flight = Flight::new(idle);
    let mut alone = one("30", None, at_least("bus.volts", 30.0));
    flight.run(&mut alone);
    let asks = || "bus.volts at least 30".to_owned();
    let why = NotDone::NoWay { asks: asks() };
    assert_eq!(failure(&alone), (after(50), why));
    // With a control to work it has done its part, and lets go of it.
    let mut flight = Flight::new(idle);
    let mut pressing = one("PRESSED", Some("test"), at_least("bus.volts", 30.0));
    flight.run(&mut pressing);
    let why = NotDone::TimeUp { asks: asks() };
    assert_eq!(failure(&pressing), (after(50), why));
    let did = [
        (0, "test", ControlWork::ToDetent(1)),
        (50, "test", ControlWork::Release),
    ];
    assert_eq!(flight.worked(), did);
}

#[test]
fn it_reports_a_control_that_does_not_move() {
    // A cockpit in which the battery switch is put back before anybody sees it moved.
    let mut flight = Flight::new(|cockpit: &Cockpit, at: &mut Positions, _: &mut [_], _| {
        let battery = cockpit.find("battery").unwrap();
        let work = ControlWork::ToDetent(0);
        cockpit.work(at, battery, work).unwrap();
    });
    let mut crew = one("ON", None, stands("battery", "ON"));
    flight.run(&mut crew);
    let why = NotDone::DidNotMove {
        control: "battery".to_owned(),
    };
    assert_eq!(failure(&crew), (after(50), why));
    // It asked once and waited.
    assert_eq!(flight.worked().len(), 1);
}

#[test]
fn it_does_not_push_a_breaker_that_trips_again() {
    // The breaker is out, and trips two steps after it was pushed.
    let mut seen_in = 0;
    let mut flight = Flight::new(
        move |cockpit: &Cockpit, at: &mut Positions, _: &mut [_], _| {
            let breaker = cockpit.find("cb.7").unwrap();
            if at.detent(breaker) == Some(0) {
                seen_in += 1;
                if seen_in == 2 {
                    let out = ControlWork::ToDetent(1);
                    cockpit.work(at, breaker, out).unwrap();
                }
            }
        },
    );
    let breaker = flight.cockpit.find("cb.7").unwrap();
    let out = ControlWork::ToDetent(1);
    flight
        .cockpit
        .work(&mut flight.positions, breaker, out)
        .unwrap();
    let both = Condition::All(vec![stands("cb.7", "IN"), is("starter", "running")]);
    let mut crew = one("IN", None, both);
    flight.run(&mut crew);
    let why = NotDone::WentBack {
        control: "cb.7".to_owned(),
    };
    // Pushed in step 0, tripped in step 1, seen in step 2.
    assert_eq!(failure(&crew), (after(2), why));
    assert_eq!(flight.worked(), [(0, "cb.7", ControlWork::ToDetent(0))]);
}

#[test]
fn it_takes_the_way_the_hands_can_go_to_its_end() {
    let mut flight = Flight::new(idle);
    let any = Condition::Any(vec![
        is("starter", "running"),
        said("starter_seen"),
        stands("source", "BOTH"),
    ]);
    let mut crew = one("BOTH", None, any);
    flight.run(&mut crew);
    let did = [
        (0, "source", ControlWork::ToDetent(1)),
        (1, "source", ControlWork::ToDetent(2)),
    ];
    assert_eq!(flight.worked(), did);
    assert!(crew.did_all());
}

#[test]
fn it_puts_a_range_to_a_mark_between_the_bounds_or_to_their_middle() {
    let bounds = |least, most| Condition::Within {
        name: "trim".to_owned(),
        least,
        most,
    };
    // The wheel goes from -5 to 5 and has a mark at 1.
    for (least, most, at) in [
        (Some(0.5), Some(3.0), 1.0),
        (Some(2.0), Some(3.0), 2.5),
        (Some(3.0), None, 4.0),
        (None, Some(-3.0), -4.0),
    ] {
        let mut flight = Flight::new(idle);
        flight.run(&mut one("SET", None, bounds(least, most)));
        assert_eq!(flight.worked(), [(0, "trim", ControlWork::To(at))]);
    }
    // Bounds the range does not reach leave nothing to do.
    let mut flight = Flight::new(idle);
    let mut far = one("SET", None, bounds(Some(6.0), None));
    flight.run(&mut far);
    assert_eq!(flight.worked(), []);
    let asks = "trim at least 6".to_owned();
    assert_eq!(failure(&far).1, NotDone::NoWay { asks });
}

#[test]
fn it_repeats_itself() {
    let run = || {
        let mut flight = Flight::new(starter());
        let lists = made_up::checklists();
        let mut crew = AutomaticCrew::new(lists[0].clone(), seconds(5))
            .saying(["walk_around", "doors"])
            .after_failure(AfterFailure::GoOn);
        flight.run(&mut crew);
        (flight.did, crew.report().to_vec())
    };
    let (did, report) = run();
    assert_eq!((did.clone(), report.clone()), run());
    // The whole list comes to its end by hand: 24.3 V are enough for the 24 asked.
    assert!(
        report
            .iter()
            .all(|item| !matches!(item.outcome, Outcome::NotDone { .. })),
        "{report:#?}"
    );
}
