//! The cockpit view of each aircraft from one start to the next.

use std::path::PathBuf;

use super::super::{KeptViews, LookOffset, RestingView};

fn file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("simulate-kept-{}-{name}", std::process::id()));
    let _absent = std::fs::remove_dir_all(&folder);
    folder.join("views.json")
}

/// The view that `aircraft` starts with in an app that has just opened `file`.
fn started(file: &std::path::Path, aircraft: &str) -> RestingView {
    let mut resting = RestingView::Ahead;
    KeptViews::open(Some(file.to_owned())).follow(aircraft, &mut resting);
    resting
}

#[test]
fn each_aircraft_starts_with_the_view_it_was_left_with() {
    let file = file("start");
    let turned = RestingView::Turned(LookOffset {
        yaw_rad: 0.25,
        pitch_rad: -0.5,
    });
    let mut kept = KeptViews::open(Some(file.clone()));
    let mut resting = RestingView::Ahead;
    kept.follow("longitude", &mut resting);
    resting = RestingView::Panel;
    kept.follow("longitude", &mut resting);
    kept.follow("c172s", &mut resting);
    assert_eq!(resting, RestingView::Ahead, "a view of its own");
    resting = turned;
    kept.follow("c172s", &mut resting);
    kept.follow("longitude", &mut resting);
    assert_eq!(resting, RestingView::Panel, "back in the first aircraft");

    assert_eq!(started(&file, "longitude"), RestingView::Panel);
    assert_eq!(started(&file, "c172s"), turned);
    assert_eq!(started(&file, "p38g"), RestingView::Ahead);

    resting = RestingView::Ahead;
    kept.follow("longitude", &mut resting);
    assert_eq!(started(&file, "longitude"), RestingView::Ahead);
}

#[test]
fn a_damaged_file_starts_ahead_and_is_replaced() {
    let file = file("damaged");
    std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
    std::fs::write(&file, "{\"longitude\": \"pan").expect("file");
    assert_eq!(started(&file, "longitude"), RestingView::Ahead);

    let mut kept = KeptViews::open(Some(file.clone()));
    let mut resting = RestingView::Ahead;
    kept.follow("longitude", &mut resting);
    resting = RestingView::Panel;
    kept.follow("longitude", &mut resting);
    assert_eq!(started(&file, "longitude"), RestingView::Panel);
}

#[test]
fn a_kept_view_beyond_the_head_s_reach_stops_at_its_limit() {
    let file = file("limit");
    std::fs::create_dir_all(file.parent().expect("folder")).expect("folder");
    let far = r#"{"longitude": {"turned": {"yaw_rad": 9.0, "pitch_rad": -9.0}}}"#;
    std::fs::write(&file, far).expect("file");
    let RestingView::Turned(look) = started(&file, "longitude") else {
        panic!("a turned view");
    };
    assert!((look.yaw_rad - 150_f64.to_radians()).abs() < 1e-9);
    assert!((look.pitch_rad + 75_f64.to_radians()).abs() < 1e-9);
}
