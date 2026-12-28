//! A unit of the panel with a screen, keys and a double knob, worked from the pilot's seat.

use glam::DVec3;
use sim_avionics_bay::PanelControl;
use sim_cockpit_3d::{PointerEvent, PointerSession, PoseBuffer, screen_from_point};

use super::*;
use crate::avionics_panel::FingerPhase;
use crate::panel_desk::tests::cockpit_screens::{WINDOW, draw, head_down, point, seated_with};

const UNIT: &str = include_str!("unit.usda");
/// The middle of the screen, right, forward and up in the model, and half its size.
const MIDDLE: DVec3 = DVec3::new(-0.24, 0.48, 0.45);
const HALF: [f64; 2] = [0.12, 0.072];
const PICTURE: [f64; 2] = [1280.0, 768.0];
/// How far the pilot looks down, degrees.
const DOWN: f64 = 12.0;

/// The point of the model that the picture's pixel `at` is drawn at.
fn on_glass([x, y]: [f64; 2]) -> DVec3 {
    let [wide, high] = PICTURE;
    let (right, up) = (x / wide * 2.0 - 1.0, 1.0 - y / high * 2.0);
    MIDDLE + DVec3::new(right * HALF[0], 0.0, up * HALF[1])
}

/// Has the pilot look at the unit, and draws what they see.
fn see_the_unit(bench: &mut Bench) {
    bench.look(0.0, -DOWN);
    draw(bench, 1);
}

/// The pixel of the window in which the pilot sees the point `at` of the model.
fn in_window(bench: &Bench, at: DVec3) -> [f64; 2] {
    let eye = bench.flight.cockpit_camera(&head_down(DOWN)).unwrap();
    screen_from_point(&eye, at, WINDOW).unwrap()
}

/// Lays a finger on what the pilot sees at the point `at`, and returns whether a screen
/// takes it.
fn finger(bench: &mut Bench, phase: FingerPhase, at: DVec3) -> bool {
    let at_px = in_window(bench, at);
    point(bench, phase, at_px)
}

#[test]
fn a_finger_on_a_unit_is_told_in_pixels_of_its_picture() {
    let package = package_with("unit_touch", UNIT);
    let Some((mut bench, deck)) = seated(&package) else {
        return;
    };
    see_the_unit(&mut bench);
    let places = deck.borrow().places.clone();
    let [place] = places.as_slice() else {
        panic!("{places:?}");
    };
    assert_eq!(place.name, "main_display");
    assert_eq!(place.size_px, [1280, 768]);

    // One in each of the four faces the picture is cut into, and one near each end.
    let on = [
        [100.0, 90.0],
        [1100.0, 200.0],
        [300.0, 750.0],
        [1000.5, 740.25],
        [2.0, 2.0],
        [1278.0, 766.0],
    ];
    for at in on {
        let [x, y] = bench.seen_at("main_display", at).unwrap();
        let [there_x, there_y] = in_window(&bench, on_glass(at));
        assert!((x - there_x).abs() < 0.05 && (y - there_y).abs() < 0.05);
        assert!(point(&mut bench, FingerPhase::Down, [x, y]), "{at:?}");
        assert!(finger(
            &mut bench,
            FingerPhase::Move,
            on_glass([640.0, 384.0])
        ));
        assert!(finger(&mut bench, FingerPhase::Up, on_glass(at)));
        let touches = std::mem::take(&mut deck.borrow_mut().touches);
        let wanted = [
            (FingerPhase::Down, at),
            (FingerPhase::Move, [640.0, 384.0]),
            (FingerPhase::Up, at),
        ];
        assert_eq!(touches.len(), wanted.len());
        for ((screen, phase, told), wanted) in touches.into_iter().zip(wanted) {
            assert_eq!((screen.as_str(), phase), ("main_display", wanted.0));
            let off = [0, 1].map(|i| (told[i] - wanted.1[i]).abs());
            assert!(off[0] < 0.05 && off[1] < 0.05, "{told:?} for {wanted:?}");
        }
    }
    for beside in [[-6.0, 300.0], [600.0, 775.0]] {
        assert_eq!(bench.seen_at("main_display", beside), None);
        assert!(!finger(&mut bench, FingerPhase::Down, on_glass(beside)));
    }
    assert!(deck.borrow().touches.is_empty());
    assert_eq!(bench.seen_at("navigator", [100.0, 90.0]), None);
    bench.look(120.0, 0.0);
    assert_eq!(bench.seen_at("main_display", [640.0, 384.0]), None);
}

#[test]
fn a_picture_is_seen_where_a_finger_on_it_is_told() {
    let package = package_with("unit_picture", UNIT);
    let Some((mut bench, deck)) = seated(&package) else {
        return;
    };
    let quarters = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    ];
    deck.borrow_mut().quarters = Some(quarters);
    // One in each of the four faces, which meet at another place than the quarters do.
    let spots = [
        [320.0, 192.0],
        [1100.0, 192.0],
        [320.0, 752.0],
        [1100.0, 752.0],
    ];
    let device = bench.screen.as_ref().unwrap().gpu.device.clone();
    for card in [None, Some(device)] {
        let mut draw_as = deck.borrow_mut();
        draw_as.card = card;
        draw_as.blue = !draw_as.blue;
        drop(draw_as);
        see_the_unit(&mut bench);
        let truth = bench.screen.as_ref().unwrap().rig.maps().unwrap().truth();
        let seen = truth.read_slot_rgba(truth.otw_slot()).unwrap();
        for (spot, colour) in spots.into_iter().zip(quarters) {
            let [x, y] = bench.seen_at("main_display", spot).unwrap();
            let [x, y] = [x as usize, y as usize];
            let at = (y * WINDOW[0] as usize + x) * 4;
            let strong = [0, 1, 2].map(|part| seen[at + part] > 110);
            let wanted = [0, 1, 2].map(|part| colour[part] > 0);
            assert_eq!(strong, wanted, "{spot:?}: {:?}", &seen[at..at + 4]);
        }
    }
}

/// Under the screen a double knob, whose small ring can be pushed, a key, and a wheel that
/// stands upright. The set has no `menu`, and the model has no `brightness`.
fn controls() -> Value {
    let foot = |x: f64| MIDDLE + DVec3::new(x, 0.0, -0.09);
    let entry = |name: &str, x: f64, half: [f64; 3], motion: Value| {
        json!({
            "id": format!("main_display.{name}"),
            "avionics": true,
            "touch": [{
                "centre": (foot(x) + DVec3::NEG_Y * half[2]).to_array(),
                "axes": [[1, 0, 0], [0, 0, 1], [0, -1, 0]],
                "half": half,
            }],
            "motion": [motion],
        })
    };
    let turn = |x: f64, axis: [i32; 3]| {
        let origin = foot(x).to_array();
        json!({ "type": "turn", "origin": origin, "axis": axis, "travel": { "step": 0.26 } })
    };
    let slide = |x: f64| {
        let origin = foot(x).to_array();
        json!({ "type": "slide", "origin": origin, "axis": [0, 1, 0], "travel": { "out": 0, "in": 0.001 } })
    };
    let into = [0, 1, 0];
    let mut knob = entry(
        "left_small",
        -0.10,
        [0.006, 0.006, 0.010],
        turn(-0.10, into),
    );
    knob["push"] = json!("main_display.left_push");
    knob["carried_by"] = json!(["main_display.left_push"]);
    let key = [0.007, 0.004, 0.0018];
    json!({ "schema_version": 1, "controls": [
        entry("left_large", -0.10, [0.009, 0.009, 0.005], turn(-0.10, into)),
        { "id": "main_display.left_push", "avionics": true, "motion": [slide(-0.10)] },
        knob,
        entry("nearest", -0.06, key, slide(-0.06)),
        entry("menu", -0.02, key, slide(-0.02)),
        entry("nose_wheel", 0.06, [0.0036, 0.0105, 0.0035], turn(0.06, [-1, 0, 0])),
    ]})
}

/// What the avionics were told of their controls, at each step since the last call.
fn told(bench: &mut Bench) -> Vec<Vec<f64>> {
    bench.fly(0.4, FRAME_S, CRUISE).unwrap();
    let set = TwoAxis::of_mut(bench.flight.avionics_mut().unwrap());
    let told = std::mem::take(&mut set.state.controls).into_iter();
    told.map(|step| step.into_iter().map(Option::unwrap).collect())
        .collect()
}

/// The hand of the app on the controls of the drawn cockpit.
#[derive(Default)]
struct Hand(PointerSession);

impl Hand {
    fn does(&mut self, bench: &mut Bench, event: PointerEvent) {
        let flight = &mut bench.flight;
        let scene = flight.cockpit_3d_scene().unwrap().clone();
        let (cockpit, positions) = flight.cockpit_3d_state().unwrap();
        let mut poses = PoseBuffer::default();
        flight.pose_cockpit(&positions, false, &mut poses);
        let now = flight.now();
        let actions = self
            .0
            .handle(event, now, cockpit, &scene, &positions, &poses);
        for action in actions {
            assert!(flight.work(action));
        }
    }

    fn drag(&mut self, bench: &mut Bench, at: DVec3, delta_px: [f64; 2]) {
        let ray = sight(bench, at);
        self.does(bench, PointerEvent::Press { hand: 0, ray });
        self.does(bench, PointerEvent::Drag { hand: 0, delta_px });
        self.does(bench, PointerEvent::Release { hand: 0 });
    }
}

fn sight(bench: &Bench, at: DVec3) -> sim_cockpit_3d::Ray {
    let at_px = in_window(bench, at);
    let ray = bench.flight.cockpit_ray(&head_down(DOWN), at_px, WINDOW);
    ray.unwrap()
}

#[test]
fn the_keys_and_knobs_of_a_unit_are_worked_from_the_seat() {
    let package = package_with("unit_controls", UNIT);
    place_controls(&package, &controls());
    let names = ["left_large", "left_small", "nose_wheel"];
    let knobs = names.map(|name| PanelControl::knob("main_display", name, name));
    let keys = ["left_push", "nearest", "brightness"];
    let keys = keys.map(|name| PanelControl::key("main_display", name, name));
    let equipment = Equipment::default().with_package_dir(package.folder());
    let brought = knobs.into_iter().chain(keys).collect();
    let Some((mut bench, _)) = seated_with(&package.id, equipment, brought) else {
        return;
    };
    let scene = bench.flight.cockpit_3d_scene().unwrap();
    assert_eq!(scene.left_out(), ["main_display.menu"]);
    let unplaced = bench.flight.unplaced_controls();
    assert_eq!(unplaced, ["main_display.brightness"]);

    let at = |x: f64, above_m: f64| MIDDLE + DVec3::new(x, -above_m, -0.09);
    // The knob stands out of its ring, and hides the side of it that is away from the pilot.
    let (ring, knob) = (at(-0.092, 0.010), at(-0.10, 0.020));
    let (key, wheel) = (at(-0.06, 0.0036), at(0.06, 0.007));
    let rest = told(&mut bench).pop().unwrap();
    assert_eq!(rest, [0.0; 6]);
    let mut hand = Hand::default();

    // What stands before the panel is touched, and the screen beside it takes no touch there.
    see_the_unit(&mut bench);
    for point in [knob, key, wheel] {
        assert!(!finger(&mut bench, FingerPhase::Down, point), "{point:?}");
    }
    assert!(finger(&mut bench, FingerPhase::Down, MIDDLE));
    assert!(finger(&mut bench, FingerPhase::Up, MIDDLE));

    // A notch of the mouse wheel is a click of the ring it is over, and of no other.
    let ray = sight(&bench, ring);
    hand.does(&mut bench, PointerEvent::Wheel { ray, steps: 1 });
    let ray = sight(&bench, knob);
    hand.does(&mut bench, PointerEvent::Wheel { ray, steps: -2 });
    let stand = told(&mut bench).pop().unwrap();
    assert_eq!(stand, [1.0, -2.0, 0.0, 0.0, 0.0, 0.0]);

    // A finger turns by a drag, up or right as clockwise, and does not push as it does so.
    hand.drag(&mut bench, knob, [36.0, 0.0]);
    hand.drag(&mut bench, wheel, [0.0, -24.0]);
    let steps = told(&mut bench);
    assert_eq!(steps.last().unwrap(), &[1.0, 1.0, 2.0, 0.0, 0.0, 0.0]);
    assert!(steps.iter().all(|step| step[3] == 0.0));

    // A tap pushes the knob, or the key, for at least one step, and lets it go.
    for (point, nth) in [(knob, 3), (key, 4)] {
        hand.drag(&mut bench, point, [0.0, 0.0]);
        let steps = told(&mut bench);
        let is_in = |step: &&Vec<f64>| step[nth] == 1.0;
        assert_eq!(steps.iter().filter(is_in).count(), 1, "{nth}: {steps:?}");
        assert_eq!(steps.last().unwrap(), &[1.0, 1.0, 2.0, 0.0, 0.0, 0.0]);
    }
}

#[test]
fn a_cabin_with_keys_flies_avionics_that_bring_none() {
    let package = package_with("unit_alone", UNIT);
    place_controls(&package, &controls());
    let Some((mut bench, deck)) = seated(&package) else {
        return;
    };
    assert!(bench.flight.cockpit_3d_scene().is_none(), "nothing to work");
    assert!(bench.flight.unplaced_controls().is_empty());
    assert!(told(&mut bench).iter().all(Vec::is_empty));
    see_the_unit(&mut bench);
    assert!(finger(&mut bench, FingerPhase::Down, MIDDLE));
    assert_eq!(deck.borrow().touches.len(), 1);
}
