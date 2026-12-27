//! The views of the cockpit that the pilot's eyes rest on.

use super::super::{
    COCKPIT_FOV_Y_DEG, LookOffset, RestingView, panel_look, pilot_eye_mount_for,
    vehicle_camera_suite,
};
use crate::map_rig::glass_of;
use crate::vehicles::FreeFlightVehicle;
use glam::{DQuat, DVec3};

fn panel_of(vehicle: FreeFlightVehicle) -> Option<LookOffset> {
    let cameras = &vehicle_camera_suite(vehicle).cameras;
    panel_look(cameras, &pilot_eye_mount_for(vehicle))
}

#[test]
fn the_released_stick_returns_to_the_resting_view() {
    let rest = LookOffset {
        yaw_rad: 0.2,
        pitch_rad: -0.5,
    };
    let mut look = LookOffset::default();
    for _ in 0..120 {
        look.follow_stick(rest, [0.0, 0.0], 1.0 / 60.0);
    }
    assert_eq!(look, rest);
    for _ in 0..120 {
        look.follow_stick(rest, [0.5, 0.0], 1.0 / 60.0);
    }
    assert!((look.yaw_rad - 0.2 - 50_f64.to_radians()).abs() < 1e-3);
    assert_eq!(look.pitch_rad, rest.pitch_rad);
}

#[test]
fn the_key_goes_to_the_panel_and_back_and_from_a_turned_view_ahead() {
    let panel = Some(LookOffset {
        yaw_rad: 0.0,
        pitch_rad: -0.4,
    });
    let view = RestingView::Ahead.next(panel);
    assert_eq!(view, RestingView::Panel);
    assert_eq!(Some(view.look(panel)), panel);
    assert_eq!(view.next(panel), RestingView::Ahead);
    let turned = RestingView::Turned(LookOffset::default());
    assert_eq!(turned.next(panel), RestingView::Ahead);
    assert_eq!(RestingView::Ahead.next(None), RestingView::Ahead);
}

#[test]
fn every_seat_has_a_view_down_to_its_panel() {
    for vehicle in [
        FreeFlightVehicle::JsbsimC172,
        FreeFlightVehicle::JsbsimC172p,
        FreeFlightVehicle::JsbsimP38g,
        FreeFlightVehicle::JsbsimWp3d,
        FreeFlightVehicle::JsbsimLongitude,
    ] {
        let look = panel_of(vehicle).unwrap();
        let down_deg = -look.pitch_rad.to_degrees();
        assert!((15.0..35.0).contains(&down_deg), "{vehicle:?}: {down_deg}");
        assert!(look.yaw_rad.abs() < 0.2, "{vehicle:?}: {look:?}");
    }
    assert_eq!(panel_of(FreeFlightVehicle::AviateX500Direct), None);
}

#[test]
fn the_panel_view_of_the_longitude_shows_all_of_the_left_flight_display() {
    let vehicle = FreeFlightVehicle::JsbsimLongitude;
    let asset = crate::vehicles::longitude::longitude_shared().unwrap();
    let glass = glass_of(&asset, "pfd_left").unwrap();
    let bottom_right = glass.top_right + glass.bottom_left - glass.top_left;
    let eye = pilot_eye_mount_for(vehicle);
    let turned = |look: LookOffset| {
        eye.body_to_camera.inverse()
            * DQuat::from_rotation_y(-look.yaw_rad)
            * DQuat::from_rotation_x(look.pitch_rad)
    };
    let shows = |look: LookOffset, aspect: f64| {
        let up = (COCKPIT_FOV_Y_DEG.to_radians() / 2.0).tan();
        let to_camera = turned(look).inverse();
        [
            glass.top_left,
            glass.top_right,
            glass.bottom_left,
            bottom_right,
        ]
        .into_iter()
        .all(|corner| {
            let frd_m = DVec3::new(corner.y, corner.x, -corner.z);
            let seen = to_camera * (frd_m - eye.offset_body_m);
            seen.z < 0.0 && seen.x.abs() <= -seen.z * up * aspect && seen.y.abs() <= -seen.z * up
        })
    };
    let panel = panel_of(vehicle).unwrap();
    for aspect in [16.0 / 9.0, 16.0 / 10.0] {
        assert!(shows(panel, aspect), "aspect {aspect}");
        assert!(!shows(LookOffset::default(), aspect), "aspect {aspect}");
    }
}
