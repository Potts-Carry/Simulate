use glam::DVec3;
use sim_core::VehicleState;
use sim_geo::Geodetic;
use sim_scenario::OperatorViewportMode;

mod kept;
mod resting;

use super::{LookOffset, viewport_camera};

fn state() -> VehicleState {
    VehicleState::level_flight(&Geodetic::from_degrees(39.1, -75.5, 500.0), 0.5, 50.0)
}

#[test]
fn look_integrates_clamps_and_resets() {
    let mut look = LookOffset::default();
    look.integrate([1.0, 0.0], 0.5);
    assert!((look.yaw_rad - 60_f64.to_radians()).abs() < 1e-12);
    look.integrate([1.0, 1.0], 10.0);
    assert!((look.yaw_rad - 150_f64.to_radians()).abs() < 1e-12);
    assert!((look.pitch_rad - 75_f64.to_radians()).abs() < 1e-12);
    look.integrate([-1.0, -1.0], f64::NAN);
    assert!((look.yaw_rad - 150_f64.to_radians()).abs() < 1e-12);
    look.reset();
    assert_eq!(look, LookOffset::default());
}

#[test]
fn cockpit_stick_look_tracks_deflection_and_recentres_on_release() {
    let mut look = LookOffset::default();
    for _ in 0..30 {
        look.follow_stick(LookOffset::default(), [1.0, -0.5], 1.0 / 60.0);
    }
    assert!(look.yaw_rad > 80_f64.to_radians());
    assert!(look.pitch_rad < -20_f64.to_radians());
    for _ in 0..90 {
        look.follow_stick(LookOffset::default(), [0.0, 0.0], 1.0 / 60.0);
    }
    assert_eq!(look, LookOffset::default());
}

#[test]
fn look_turns_the_cockpit_eye_and_orbits_the_chase_camera() {
    let state = state();
    let look = LookOffset {
        yaw_rad: 90_f64.to_radians(),
        pitch_rad: 0.0,
    };
    let aboard = super::pilot_eye_mount().pose(&state, DVec3::ZERO);
    let cockpit = viewport_camera(OperatorViewportMode::Cockpit, &state, aboard);
    let turned = look.apply(OperatorViewportMode::Cockpit, cockpit, &state);
    assert_eq!(turned.pose.position_ecef, cockpit.pose.position_ecef);
    let forward = cockpit.pose.orientation * DVec3::NEG_Z;
    let right = cockpit.pose.orientation * DVec3::X;
    let now_forward = turned.pose.orientation * DVec3::NEG_Z;
    assert!(now_forward.dot(right) > 0.999, "pans right");
    assert!(now_forward.dot(forward).abs() < 1e-9);

    let chase = viewport_camera(OperatorViewportMode::Chase, &state, aboard);
    let orbited = look.apply(OperatorViewportMode::Chase, chase, &state);
    let range = |c: &sim_render::Camera| (c.pose.position_ecef - state.position_ecef).length();
    assert!((range(&orbited) - range(&chase)).abs() < 1e-6);
    assert!((orbited.pose.position_ecef - chase.pose.position_ecef).length() > 10.0);
    let sensor = viewport_camera(OperatorViewportMode::SensorAperture, &state, aboard);
    assert_eq!(
        look.apply(OperatorViewportMode::SensorAperture, sensor, &state),
        sensor
    );
}

/// Descending vertically, the Lunar Module's thrust axis points up; the external views
/// take its bearing from the crew windows and stand level on the Moon behind it.
#[test]
fn lunar_chase_frames_the_lander_from_behind_its_windows() {
    use glam::{DMat3, DQuat};
    use sim_geo::{BodyEllipsoid, LocalFrame};
    use sim_scenario::ScenarioProfile;

    use super::{DEFAULT_CHASE_BACK_UP_M, viewport_camera_for};

    let moon = BodyEllipsoid::MOON_IAU;
    let site = Geodetic::from_degrees(0.674, 23.473, 150.0);
    let frame = LocalFrame::at(&site);
    let lm = VehicleState {
        position_ecef: moon.geodetic_to_fixed(&site),
        velocity_ecef: -frame.up(),
        attitude: DQuat::from_mat3(&DMat3::from_cols(frame.up(), frame.east(), frame.north())),
        angular_rate_body: DVec3::ZERO,
    };
    let aboard = super::pilot_eye_mount().pose(&lm, DVec3::ZERO);
    let profile = Some(ScenarioProfile::Apollo11LunarLanding);
    for (mode, back_m, up_m) in [
        (OperatorViewportMode::Chase, 22.0, 6.5),
        (OperatorViewportMode::VolumetricScene, 140.0, 85.0),
    ] {
        let camera = viewport_camera_for(mode, profile, DEFAULT_CHASE_BACK_UP_M, &lm, aboard);
        let offset = camera.pose.position_ecef - lm.position_ecef;
        assert!(
            (offset.dot(frame.north()) + back_m).abs() < 1e-6,
            "{mode:?}"
        );
        assert!((offset.dot(frame.up()) - up_m).abs() < 1e-6, "{mode:?}");
        let looking = camera.pose.orientation * DVec3::NEG_Z;
        assert!(
            looking.dot(-offset.normalize()) > 0.999,
            "{mode:?} looks at the LM"
        );
        let height = moon.fixed_to_geodetic(camera.pose.position_ecef).height_m;
        assert!(height > site.height_m, "{mode:?} at {height} m");
    }
    let chart = viewport_camera_for(
        OperatorViewportMode::ChartMap,
        profile,
        DEFAULT_CHASE_BACK_UP_M,
        &lm,
        aboard,
    );
    let above = (chart.pose.position_ecef - lm.position_ecef).dot(frame.up());
    assert!((above - 4_500.0).abs() < 1e-6);
}

#[test]
fn x500_gimbal_camera_stabilizes_horizon_and_scales_zoom_fov() {
    use glam::DQuat;
    use sim_geo::LocalFrame;

    use crate::controls::GimbalState;

    let site = Geodetic::from_degrees(39.1, -75.5, 100.0);
    let local = LocalFrame::at(&site);
    // Heading North, banked 25° right.
    let mut x500 = VehicleState::level_flight(&site, 0.0, 0.0);
    x500.attitude = (x500.attitude * DQuat::from_rotation_x(25_f64.to_radians())).normalize();

    let mut gimbal = GimbalState::new();
    assert!(gimbal.set_pointing(std::f64::consts::FRAC_PI_2, 0.0)); // +90° East, level horizon.
    let wide = super::x500_gimbal_camera(&x500, DVec3::ZERO, &gimbal, 16.0 / 9.0);
    let fwd = wide.pose.orientation * DVec3::NEG_Z;
    let up = wide.pose.orientation * DVec3::Y;
    assert!((fwd.dot(local.east()) - 1.0).abs() < 1e-4, "fwd={fwd}");
    assert!((up.dot(local.up()) - 1.0).abs() < 1e-4, "up={up}");

    // Narrower zoom detent strictly narrows vertical FOV.
    assert!(gimbal.set_zoom_detent(3));
    let tele = super::x500_gimbal_camera(&x500, DVec3::ZERO, &gimbal, 16.0 / 9.0);
    assert!(tele.fov_y_rad < wide.fov_y_rad * 0.2);

    // Exact nadir (-90°) keeps camera orientation finite and looking straight down.
    assert!(gimbal.set_pointing(0.0, -std::f64::consts::FRAC_PI_2));
    let nadir = super::x500_gimbal_camera(&x500, DVec3::ZERO, &gimbal, 16.0 / 9.0);
    let nadir_fwd = nadir.pose.orientation * DVec3::NEG_Z;
    assert!(nadir_fwd.is_finite());
    assert!((nadir_fwd.dot(-local.up()) - 1.0).abs() < 1e-5);
}

#[test]
fn x500_camera_suite_loads_package_views_and_gimbal_entry() {
    let suite = super::vehicle_camera_suite(crate::vehicles::FreeFlightVehicle::AviateX500Direct);
    assert_eq!(suite.chase_back_up_m, (1.6, 0.55));
    assert!(
        suite.cameras.iter().any(|c| c.id == "gimbal"),
        "expected gimbal view in x500 cameras.json: {:?}",
        suite
            .cameras
            .iter()
            .map(|c| c.id.as_ref())
            .collect::<Vec<_>>()
    );
    assert!(suite.cameras.iter().any(|c| c.id == "fpv_nose"));
    let state = VehicleState::level_flight(&Geodetic::from_degrees(40.69, -74.17, 5.215), 0.0, 0.0);
    let frame = super::ExternalFrame::new(None, &state);
    let x500_cam = frame.offset_camera(&state, suite.chase_back_up_m.0, suite.chase_back_up_m.1);
    let c172_suite = super::vehicle_camera_suite(crate::vehicles::FreeFlightVehicle::JsbsimC172);
    let c172_cam = frame.offset_camera(
        &state,
        c172_suite.chase_back_up_m.0,
        c172_suite.chase_back_up_m.1,
    );
    assert!(
        x500_cam.near_m < 0.15,
        "expected tight near plane for X500 chase camera, got {}",
        x500_cam.near_m
    );
    assert!((c172_cam.near_m - 0.5).abs() < 1e-9);
}

/// `(x, y, z)` inches of the FDM `<location name="{name}" ...>` element.
fn fdm_location_in(xml: &str, name: &str) -> DVec3 {
    let start = xml
        .find(&format!("<location name=\"{name}\""))
        .unwrap_or_else(|| panic!("no {name}"));
    let tail = &xml[start..];
    let field = |tag: &str| -> f64 {
        let open = format!("<{tag}>");
        let from = tail.find(&open).unwrap() + open.len();
        let to = tail[from..].find('<').unwrap() + from;
        tail[from..to].trim().parse().unwrap()
    };
    DVec3::new(field("x"), field("y"), field("z"))
}

#[test]
fn the_c172_eye_is_one_point_for_the_cameras_and_the_fdm() {
    let origins = crate::vehicles::ModelOrigins::default();
    let eye_frd = sim_scenario::C172_PILOT_EYE_BODY_M;
    for (visual, xml) in [
        (
            sim_maplibre::OwnshipVisualKind::C172,
            include_str!("../../../../vehicles/c172s/fdm/c172s.xml"),
        ),
        (
            sim_maplibre::OwnshipVisualKind::C172p,
            include_str!("../../../../vehicles/c172p/fdm/c172p.xml"),
        ),
    ] {
        let origin = origins.origin_in(visual).unwrap();
        let eye = fdm_location_in(xml, "EYEPOINT");
        // Structural axes are x aft, y right, z up, in inches; body axes are FRD metres. The
        // eye mounts on the drawn model's origin, which sits at its structural datum.
        let fdm_eye_frd = DVec3::new(origin.x - eye.x, eye.y, -(eye.z - origin.z)) * 0.0254;
        let eye_in = origin + DVec3::new(-eye_frd.x, eye_frd.y, -eye_frd.z) / 0.0254;
        assert!(
            (fdm_eye_frd - eye_frd).length() < 2e-3,
            "{visual:?}: EYEPOINT should be ({:.2}, {:.2}, {:.2}) in",
            eye_in.x,
            eye_in.y,
            eye_in.z
        );
    }
    let pose = super::pilot_eye_mount().pose(&state(), DVec3::ZERO);
    let svs = super::svs_nose_mount().pose(&state(), DVec3::ZERO);
    let s = state();
    let body = |p: DVec3| s.attitude.inverse() * (p - s.position_ecef);
    assert!((body(pose.position_ecef) - eye_frd).length() < 1e-6);
    let svs_body = body(svs.position_ecef);
    assert!((svs_body.x - eye_frd.x).abs() < 1e-6 && (svs_body.z - eye_frd.z).abs() < 1e-6);
}

#[test]
fn svs_fov_matches_indicate_pfd_pitch_scale_and_horizon() {
    const PFD_HALF_H_PX: f64 = 180.0;
    const PFD_PX_PER_DEG: f64 = 7.2;
    let focal_px = PFD_PX_PER_DEG * 180.0 / std::f64::consts::PI;
    let expected_fov_deg = 2.0 * (PFD_HALF_H_PX / focal_px).atan().to_degrees();
    assert!(
        (super::SVS_FOV_Y_DEG - expected_fov_deg).abs() < 1e-12,
        "SVS_FOV_Y_DEG ({}) must match Indicate PFD 7.2 px/deg ({expected_fov_deg})",
        super::SVS_FOV_Y_DEG
    );
    let svs_focal_px = PFD_HALF_H_PX / (0.5 * super::SVS_FOV_Y_DEG.to_radians()).tan();
    for pitch_deg in [-10.0_f64, -5.0, 0.0, 5.0, 10.0] {
        let pfd_horizon_y = pitch_deg * PFD_PX_PER_DEG;
        let svs_horizon_y = svs_focal_px * pitch_deg.to_radians().tan();
        let err_px = (pfd_horizon_y - svs_horizon_y).abs();
        assert!(
            err_px < 0.75,
            "pitch {pitch_deg}°: PFD horizon {pfd_horizon_y:.2} px vs SVS {svs_horizon_y:.2} px (err {err_px:.2} px)"
        );
    }
}
