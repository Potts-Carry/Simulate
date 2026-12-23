use std::f64::consts::TAU;

use glam::{DQuat, DVec3};
use sim_geo::{BodyEllipsoid, Geodetic, LocalFrame};

use super::super::{FlybyTracker, SpectatorRig, VirtualCameraPlacement, VirtualCameraSpec};
use crate::{AirframeVisibility, CAMERA_DEFAULT_PERIOD, CameraMount, CameraPoseEcef, VehicleState};

const BODY: BodyEllipsoid = BodyEllipsoid::WGS84;
const FRAME_S: f64 = 1.0 / 60.0;
const SPEED_M_S: f64 = 55.0;

const CHASE: VirtualCameraPlacement = VirtualCameraPlacement::ChaseOffset {
    back_m: 22.0,
    right_m: 0.0,
    up_m: 6.5,
    pitch_rad: -0.28,
};
const FLYBY: FlybyTracker = FlybyTracker {
    grid_step_m: 700.0,
    lateral_offset_m: 35.0,
    vertical_offset_m: 1.0,
    lead_time_s: 0.0,
    reference_distance_m: 60.0,
    reference_fov_y_deg: 30.0,
    fov_clamp_deg: (2.0, 60.0),
};

fn spec(placement: VirtualCameraPlacement, airframe: AirframeVisibility) -> VirtualCameraSpec {
    VirtualCameraSpec {
        id: "spectator".into(),
        title: "Spectator".into(),
        placement,
        airframe,
        base_intrinsics: VirtualCameraSpec::pinhole_800x600(55.0_f64.to_radians()),
        period: CAMERA_DEFAULT_PERIOD,
        depth_readout: false,
    }
}

/// Straight flight at `time_s`, its nose and track shaken by gusts and dutch roll of a
/// couple of degrees.
fn gusty(time_s: f64) -> VehicleState {
    let geo = Geodetic::from_degrees(39.13, -75.47, 600.0);
    let calm = VehicleState::level_flight(&geo, 0.6, SPEED_M_S);
    let up = LocalFrame::at(&geo).up();
    let wave = |hz: f64, phase: f64| (TAU * hz * time_s + phase).sin();
    let yaw = 0.026 * wave(0.45, 0.0) + 0.012 * wave(1.1, 1.0);
    let roll = 0.05 * wave(0.45, 1.4) + 0.02 * wave(1.6, 0.3);
    let gust = calm.velocity_ecef.cross(up).normalize() * (1.4 * wave(0.6, 0.7));
    VehicleState {
        position_ecef: calm.position_ecef + calm.velocity_ecef * time_s,
        velocity_ecef: calm.velocity_ecef + gust,
        attitude: (DQuat::from_axis_angle(up, yaw)
            * calm.attitude
            * DQuat::from_axis_angle(DVec3::X, roll))
        .normalize(),
        ..calm
    }
}

fn turn_rad(a: &CameraPoseEcef, b: &CameraPoseEcef) -> f64 {
    2.0 * a.orientation.dot(b.orientation).abs().min(1.0).acos()
}

/// Total turning (`rad`) of the rigid and steadied views of `spec` over 20 s of gusts.
fn turning(spec: &VirtualCameraSpec) -> (f64, f64) {
    let mut rig = SpectatorRig::default();
    let mut last: Option<(CameraPoseEcef, CameraPoseEcef)> = None;
    let mut total = (0.0, 0.0);
    for frame in 0..1_200 {
        let time_s = f64::from(frame) * FRAME_S;
        let state = gusty(time_s);
        rig.track(time_s, &state);
        let (rigid, _) = spec
            .pose_and_intrinsics_on(&BODY, &state, DVec3::ZERO)
            .unwrap();
        let (steady, _) = rig
            .pose_and_intrinsics_on(spec, &BODY, &state, DVec3::ZERO)
            .unwrap();
        if let Some((was_rigid, was_steady)) = last {
            total.0 += turn_rad(&was_rigid, &rigid);
            total.1 += turn_rad(&was_steady, &steady);
        }
        last = Some((rigid, steady));
    }
    total
}

#[test]
fn gusts_barely_turn_the_outside_views_that_ride_along() {
    let wingman = VirtualCameraPlacement::BodyMounted(CameraMount::looking_along(
        DVec3::new(-11.0, 8.5, -2.8),
        DVec3::new(10.0, -8.5, 2.8),
        DVec3::NEG_Z,
    ));
    for placement in [CHASE, wingman] {
        let (rigid, steady) = turning(&spec(placement, AirframeVisibility::External));
        assert!(rigid > 0.5, "the gusts must shake the rigid view: {rigid}");
        assert!(
            steady < 0.2 * rigid,
            "{placement:?}: {steady} of {rigid} rad"
        );
    }
}

#[test]
fn a_sensor_aboard_keeps_its_exact_pose() {
    let nose = VirtualCameraPlacement::BodyMounted(CameraMount::forward_nose(DVec3::X));
    for airframe in [
        AirframeVisibility::Hidden,
        AirframeVisibility::PilotEye,
        AirframeVisibility::CabinWindow,
    ] {
        let camera = spec(nose, airframe);
        let mut rig = SpectatorRig::default();
        for frame in 0..90 {
            let time_s = f64::from(frame) * FRAME_S;
            let state = gusty(time_s);
            rig.track(time_s, &state);
            assert_eq!(
                rig.pose_and_intrinsics_on(&camera, &BODY, &state, DVec3::ZERO)
                    .unwrap(),
                camera
                    .pose_and_intrinsics_on(&BODY, &state, DVec3::ZERO)
                    .unwrap()
            );
        }
    }
}

#[test]
fn a_flyby_observer_stands_still_in_gusts_until_the_vehicle_has_passed() {
    let camera = spec(
        VirtualCameraPlacement::FlybyAutoTrack(FLYBY),
        AirframeVisibility::External,
    );
    let mut rig = SpectatorRig::default();
    let mut stations: Vec<DVec3> = Vec::new();
    let mut rigid_moves = 0_u32;
    let mut last_rigid: Option<DVec3> = None;
    for frame in 0..2_400 {
        let time_s = f64::from(frame) * FRAME_S;
        let state = gusty(time_s);
        rig.track(time_s, &state);
        let (pose, _) = rig
            .pose_and_intrinsics_on(&camera, &BODY, &state, DVec3::ZERO)
            .unwrap();
        if stations.last() != Some(&pose.position_ecef) {
            stations.push(pose.position_ecef);
        }
        let axis = pose.orientation * DVec3::NEG_Z;
        let sight = (state.position_ecef - pose.position_ecef).normalize();
        assert!(axis.dot(sight) > 0.999, "the vehicle left the view");
        let (rigid, _) = camera
            .pose_and_intrinsics_on(&BODY, &state, DVec3::ZERO)
            .unwrap();
        if last_rigid.is_some_and(|was| (was - rigid.position_ecef).length() > 0.5) {
            rigid_moves = rigid_moves.wrapping_add(1);
        }
        last_rigid = Some(rigid.position_ecef);
    }
    // 2.2 km of flight in cells a little over 700 m long.
    assert!((3..=4).contains(&stations.len()), "{}", stations.len());
    assert!(rigid_moves > 500, "the shaken track moved it {rigid_moves}");
}

#[test]
fn a_manoeuvre_is_followed_within_a_modest_lag() {
    let mut rig = SpectatorRig::default();
    let calm = gusty(0.0);
    let up = LocalFrame::at(&BODY.fixed_to_geodetic(calm.position_ecef)).up();
    let rate = 12.0_f64.to_radians();
    let mut lag = 0.0;
    for frame in 0..900 {
        let time_s = f64::from(frame) * FRAME_S;
        let state = VehicleState {
            attitude: (DQuat::from_axis_angle(up, -rate * time_s) * calm.attitude).normalize(),
            ..calm
        };
        rig.track(time_s, &state);
        lag = state.attitude.angle_between(rig.steadied(&state).attitude);
    }
    assert!((8.0..24.0).contains(&lag.to_degrees()), "{lag} rad");
}

#[test]
fn a_new_time_line_or_a_respawn_starts_from_the_vehicle_exactly() {
    let shaken = |rig: &mut SpectatorRig| {
        rig.reset();
        for frame in 0..60 {
            let time_s = f64::from(frame) * FRAME_S;
            rig.track(time_s, &gusty(time_s));
        }
    };
    let mut rig = SpectatorRig::default();
    let state = gusty(3.0);
    assert_eq!(rig.steadied(&state), state, "nothing followed yet");
    shaken(&mut rig);
    let now = gusty(59.0 * FRAME_S);
    assert_ne!(rig.steadied(&now).attitude, now.attitude);
    let before = rig;
    rig.track(59.0 * FRAME_S, &now);
    assert_eq!(rig, before, "a paused frame moves nothing");
    rig.track(0.2, &gusty(0.2));
    assert_eq!(rig.steadied(&gusty(0.2)), gusty(0.2), "rewound");
    shaken(&mut rig);
    rig.track(30.0, &gusty(30.0));
    assert_eq!(rig.steadied(&gusty(30.0)), gusty(30.0), "a long gap");
    shaken(&mut rig);
    let elsewhere =
        VehicleState::level_flight(&Geodetic::from_degrees(40.6, -74.1, 90.0), 2.0, 30.0);
    rig.track(1.0, &elsewhere);
    assert_eq!(rig.steadied(&elsewhere), elsewhere, "respawned");
}
