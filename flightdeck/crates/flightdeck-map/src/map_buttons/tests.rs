use super::{
    LEAST_LEAN_DEG, LeanButton, MapAttitude, MapButtons, MapFollow, lean_after_tap_deg, map_buttons,
};

const FLAT: MapAttitude = MapAttitude {
    pitch_deg: 0.0,
    bearing_deg: 0.0,
    zoom: 9.0,
    turns_with_aircraft: false,
};
const NONE: MapButtons = MapButtons {
    lean: None,
    compass: false,
};

fn shown(attitude: MapAttitude) -> MapButtons {
    map_buttons(&attitude)
}

#[test]
fn a_flat_map_with_north_up_shows_no_button() {
    for zoom in [1.5, 5.0, 11.0, 14.0] {
        assert_eq!(shown(MapAttitude { zoom, ..FLAT }), NONE, "zoom {zoom}");
    }
}

#[test]
fn turning_and_leaning_each_bring_their_own_button() {
    let turned = MapAttitude {
        bearing_deg: 40.0,
        ..FLAT
    };
    let leaning = MapAttitude {
        pitch_deg: 45.0,
        ..FLAT
    };
    let both = MapAttitude {
        bearing_deg: 40.0,
        ..leaning
    };
    let lay_flat = Some(LeanButton::LayFlat);
    assert_eq!(
        shown(turned),
        MapButtons {
            compass: true,
            ..NONE
        }
    );
    assert_eq!(
        shown(leaning),
        MapButtons {
            lean: lay_flat,
            ..NONE
        }
    );
    assert_eq!(
        shown(both),
        MapButtons {
            lean: lay_flat,
            compass: true
        }
    );
}

#[test]
fn one_button_goes_without_the_other() {
    let both = MapAttitude {
        pitch_deg: 45.0,
        bearing_deg: 200.0,
        ..FLAT
    };
    let laid_flat = shown(MapAttitude {
        pitch_deg: 0.0,
        ..both
    });
    assert_eq!((laid_flat.lean, laid_flat.compass), (None, true));
    let turned_north = shown(MapAttitude {
        bearing_deg: 0.0,
        ..both
    });
    assert_eq!(
        (turned_north.lean, turned_north.compass),
        (Some(LeanButton::LayFlat), false)
    );
}

#[test]
fn the_compass_stays_until_north_is_at_the_top_from_either_side() {
    for bearing_deg in [30.0, 1.0, -1.0, 359.0, 330.0, 181.0, -540.0] {
        assert!(
            shown(MapAttitude {
                bearing_deg,
                ..FLAT
            })
            .compass,
            "{bearing_deg}"
        );
    }
    for bearing_deg in [0.4, -0.4, 359.6, 360.0, 720.0] {
        assert_eq!(
            shown(MapAttitude {
                bearing_deg,
                ..FLAT
            }),
            NONE,
            "{bearing_deg}"
        );
    }
}

#[test]
fn a_map_that_turns_with_the_aircraft_keeps_its_compass_on_a_track_to_the_north() {
    let buttons = shown(MapAttitude {
        turns_with_aircraft: true,
        ..FLAT
    });
    assert!(buttons.compass);
}

#[test]
fn a_flat_map_offers_to_lean_only_where_buildings_can_be_told_apart() {
    let near = MapAttitude { zoom: 15.0, ..FLAT };
    assert_eq!(shown(near).lean, Some(LeanButton::Lean));
    let near_and_leaning = MapAttitude {
        pitch_deg: 60.0,
        ..near
    };
    assert_eq!(shown(near_and_leaning).lean, Some(LeanButton::LayFlat));
}

#[test]
fn any_lean_that_a_released_map_keeps_can_be_undone() {
    let kept = MapAttitude {
        pitch_deg: LEAST_LEAN_DEG,
        ..FLAT
    };
    assert_eq!(shown(kept).lean, Some(LeanButton::LayFlat));
    let laid_flat_on_release = MapAttitude {
        pitch_deg: LEAST_LEAN_DEG - 0.1,
        ..FLAT
    };
    assert_eq!(shown(laid_flat_on_release).lean, None);
}

#[test]
fn a_tap_leans_a_flat_map_and_lays_a_leaning_one_flat() {
    let leaning = lean_after_tap_deg(0.0);
    assert!(leaning >= LEAST_LEAN_DEG);
    assert!((lean_after_tap_deg(leaning)).abs() < f64::EPSILON);
    // One that the fingers leave like this is laid flat, so it counts as flat.
    assert!(lean_after_tap_deg(LEAST_LEAN_DEG / 2.0) >= LEAST_LEAN_DEG);
}

#[test]
fn the_first_tap_finds_the_aircraft_and_the_next_ones_turn_the_map() {
    let first = MapFollow::Free.after_follow_tap();
    assert_eq!(first, MapFollow::NorthUp);
    assert_eq!(first.after_follow_tap(), MapFollow::TrackUp);
    assert_eq!(MapFollow::TrackUp.after_follow_tap(), MapFollow::NorthUp);
}

#[test]
fn the_compass_keeps_the_aircraft() {
    assert_eq!(MapFollow::TrackUp.after_compass_tap(), MapFollow::NorthUp);
    assert_eq!(MapFollow::NorthUp.after_compass_tap(), MapFollow::NorthUp);
    assert_eq!(MapFollow::Free.after_compass_tap(), MapFollow::Free);
}
