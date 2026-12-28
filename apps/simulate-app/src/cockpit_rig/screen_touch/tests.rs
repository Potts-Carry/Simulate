use glam::DVec3;

use super::*;

const AVIONICS: u32 = 7;

/// A screen of 200 by 100 pixels and as many millimetres, `ahead_m` of the eye.
fn screen(name: &str, ahead_m: f64) -> (ScreenPlace, Glass) {
    let place = ScreenPlace {
        name: name.to_owned(),
        size_px: [200, 100],
        in_view: true,
        in_view_ahead: true,
    };
    let glass = Glass {
        top_left: DVec3::new(0.0, ahead_m, 0.0),
        top_right: DVec3::new(0.2, ahead_m, 0.0),
        bottom_left: DVec3::new(0.0, ahead_m, -0.1),
    };
    (place, glass)
}

/// The mouse over the place `x` and `y` millimetres from the corner of such a screen.
fn finger(phase: FingerPhase, [x, y]: [f64; 2]) -> SightedFinger {
    SightedFinger {
        id: 1,
        phase,
        sight: Some(Ray {
            origin: DVec3::new(x / 1e3, 0.0, -y / 1e3),
            direction: DVec3::Y,
        }),
        control_m: None,
    }
}

fn hands_on(at: [f64; 2]) -> ScreenHands {
    let finger = finger(FingerPhase::Down, at);
    let held = Held::put_down(vec![screen("map", 0.8)], AVIONICS, finger).unwrap();
    ScreenHands {
        held: BTreeMap::from([(1, held)]),
    }
}

fn told(hands: &mut ScreenHands, finger: SightedFinger) -> (FingerPhase, [i64; 2]) {
    let (held, phase) = hands.follow(Some(AVIONICS), finger).unwrap();
    (phase.unwrap(), held.at_px.map(|px| px.round() as i64))
}

#[test]
fn a_finger_is_put_down_on_the_nearest_screen_it_points_at() {
    let screens = || vec![screen("far", 0.9), screen("near", 0.7)];
    let down = |at| Held::put_down(screens(), AVIONICS, finger(FingerPhase::Down, at));
    let held = down([150.0, 25.0]).unwrap();
    assert_eq!(held.place.name, "near");
    assert_eq!(held.at_px.map(f64::round), [150.0, 25.0]);
    assert!(down([201.0, 25.0]).is_none());
    assert!(down([150.0, -1.0]).is_none());
}

#[test]
fn a_control_hides_the_screen_behind_it() {
    let mut finger = finger(FingerPhase::Down, [150.0, 25.0]);
    let mut taken = |control_m| {
        finger.control_m = control_m;
        Held::put_down(vec![screen("map", 0.8)], AVIONICS, finger).is_some()
    };
    assert!(taken(None) && taken(Some(0.9)));
    assert!(!taken(Some(0.79)));
}

#[test]
fn a_finger_is_followed_beside_the_picture_until_it_is_lifted() {
    let mut hands = hands_on([10.0, 10.0]);
    let slides = finger(FingerPhase::Move, [-30.0, 40.0]);
    assert_eq!(told(&mut hands, slides), (FingerPhase::Move, [-30, 40]));
    let lifts = finger(FingerPhase::Up, [60.0, 90.0]);
    assert_eq!(told(&mut hands, lifts), (FingerPhase::Up, [60, 90]));
    assert!(hands.follow(Some(AVIONICS), lifts).is_none());
}

#[test]
fn a_finger_lifted_where_the_glass_is_not_seen_asks_for_nothing() {
    let mut hands = hands_on([10.0, 20.0]);
    let away = |phase| SightedFinger {
        sight: None,
        ..finger(phase, [0.0; 2])
    };
    let (_, phase) = hands
        .follow(Some(AVIONICS), away(FingerPhase::Move))
        .unwrap();
    assert_eq!(phase, None, "it is at no place to tell");
    let lifts = away(FingerPhase::Up);
    assert_eq!(told(&mut hands, lifts), (FingerPhase::Cancel, [10, 20]));
}

#[test]
fn other_avionics_hear_nothing_of_a_finger_they_did_not_see_put_down() {
    for unit in [None, Some(AVIONICS + 1)] {
        let mut hands = hands_on([10.0, 20.0]);
        for phase in [FingerPhase::Move, FingerPhase::Up] {
            let (_, told) = hands.follow(unit, finger(phase, [20.0, 20.0])).unwrap();
            assert_eq!(told, None);
        }
        assert!(hands.held.is_empty());
    }
}
