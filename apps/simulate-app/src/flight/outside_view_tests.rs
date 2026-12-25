//! Outside views must hold steady while gusts shake the vehicle they watch.

use glam::{DQuat, DVec3};
use sim_core::{AirframeVisibility, ControlInputs, VirtualCameraPlacement};
use sim_geo::BodyEllipsoid;
use sim_render::Camera;
use sim_scenario::{OperatorViewportMode, SimTimeScale};
use sim_weather::WeatherPreset;

use super::Flight;
use crate::camera_view::viewport_camera;
use crate::error::AppSimError;
use crate::vehicles::FreeFlightVehicle;

const FRAME_S: f64 = 1.0 / 60.0;
const CRUISE: ControlInputs = ControlInputs {
    roll: 0.0,
    pitch: 0.0,
    yaw: 0.0,
    throttle: 0.72,
};

/// The C172 a few seconds into gusty, turbulent air.
fn gusty_flight() -> Result<Flight, AppSimError> {
    let mut flight = Flight::new()?;
    flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    flight.select_weather_preset(WeatherPreset::CrosswindGusts);
    for _ in 0..240 {
        flight.advance_by(FRAME_S, CRUISE, SimTimeScale::RealTime)?;
    }
    Ok(flight)
}

/// The angular acceleration of a view, which is what a watcher sees as shaking; a smooth
/// turn, however fast, adds nothing.
#[derive(Default)]
struct Shake {
    last: Option<(DQuat, DVec3)>,
    square_sum: f64,
    frames: u32,
}

impl Shake {
    fn see(&mut self, orientation: DQuat) {
        let rate = self.last.map_or(DVec3::ZERO, |(was, _)| {
            let turn = orientation * was.inverse();
            let shortest = if turn.w < 0.0 { -turn } else { turn };
            shortest.to_scaled_axis() / FRAME_S
        });
        if let Some((_, was)) = self.last.filter(|(_, was)| *was != DVec3::ZERO) {
            self.square_sum += ((rate - was) / FRAME_S).length_squared();
            self.frames = self.frames.wrapping_add(1);
        }
        self.last = Some((orientation, rate));
    }

    /// Root mean square angular acceleration, degrees per second squared.
    fn deg_s2(&self) -> f64 {
        (self.square_sum / f64::from(self.frames.max(1)))
            .sqrt()
            .to_degrees()
    }
}

#[test]
fn gusts_shake_the_aircraft_and_not_the_outside_views() -> Result<(), AppSimError> {
    let mut flight = gusty_flight()?;
    let modes = [
        OperatorViewportMode::Chase,
        OperatorViewportMode::VolumetricScene,
    ];
    let mut shake = modes.map(|mode| (mode, Shake::default(), Shake::default()));
    for _ in 0..900 {
        flight.advance_by(FRAME_S, CRUISE, SimTimeScale::RealTime)?;
        let state = flight.display_vehicle_state();
        let aboard = flight.aboard_eye_pose()?;
        for (mode, rigid, steady) in &mut shake {
            // The view bolted to the nose, as it was before it was steadied.
            let bolted = viewport_camera(*mode, &state, aboard);
            rigid.see(bolted.pose.orientation);
            steady.see(flight.display_camera(*mode)?.pose.orientation);
        }
    }
    for (mode, rigid, steady) in shake {
        let (rigid, steady) = (rigid.deg_s2(), steady.deg_s2());
        assert!(rigid > 0.5, "{mode:?}: too calm to tell, {rigid}");
        assert!(steady < 0.2 * rigid, "{mode:?}: {steady} of {rigid} deg/s2");
    }
    Ok(())
}

#[test]
fn the_chase_view_keeps_the_aircraft_centred_at_its_own_distance() -> Result<(), AppSimError> {
    let mut flight = gusty_flight()?;
    let (back_m, up_m) = flight.chase_back_up_m();
    for _ in 0..300 {
        flight.advance_by(FRAME_S, CRUISE, SimTimeScale::RealTime)?;
        let camera = flight.display_camera(OperatorViewportMode::Chase)?;
        let sight = flight.display_vehicle_state().position_ecef - camera.pose.position_ecef;
        assert!((sight.length() - back_m.hypot(up_m)).abs() < 1.0e-6);
        let axis = camera.pose.orientation * DVec3::NEG_Z;
        assert!(axis.dot(sight.normalize()) > 1.0 - 1.0e-9);
    }
    Ok(())
}

#[test]
fn a_flyby_observer_does_not_wander_in_gusts() -> Result<(), AppSimError> {
    let mut flight = gusty_flight()?;
    let flyby = flight
        .vehicle_cameras()
        .iter()
        .find(|spec| matches!(spec.placement, VirtualCameraPlacement::FlybyAutoTrack(_)))
        .cloned()
        .ok_or(AppSimError::Screenshot {
            detail: "the C172 declares a flyby view".to_owned(),
        })?;
    let mut stations: Vec<DVec3> = Vec::new();
    for _ in 0..900 {
        flight.advance_by(FRAME_S, CRUISE, SimTimeScale::RealTime)?;
        let camera: Option<Camera> = flight.virtual_camera(BodyEllipsoid::WGS84, &flyby);
        let eye = camera.map(|c| c.pose.position_ecef);
        if let Some(eye) = eye.filter(|eye| stations.last() != Some(eye)) {
            stations.push(eye);
        }
    }
    // Fifteen seconds at 50 to 60 m/s cross at most two 700 m cells.
    assert!((1..=3).contains(&stations.len()), "{}", stations.len());
    Ok(())
}

#[test]
fn a_restart_puts_the_chase_view_straight_behind_the_nose() -> Result<(), AppSimError> {
    let mut flight = gusty_flight()?;
    flight.restart()?;
    let state = flight.display_vehicle_state();
    let camera = flight.display_camera(OperatorViewportMode::Chase)?;
    let aft = camera.pose.position_ecef - state.position_ecef;
    let right = state.attitude * DVec3::Y;
    assert!(aft.dot(right).abs() < 0.2, "{} m aside", aft.dot(right));
    Ok(())
}

#[test]
fn no_outside_view_of_a_parked_aircraft_lies_underground() -> Result<(), AppSimError> {
    let mut flight = Flight::new()?;
    for vehicle in [
        FreeFlightVehicle::JsbsimWp3d,
        FreeFlightVehicle::JsbsimLongitude,
        FreeFlightVehicle::JsbsimP38g,
        FreeFlightVehicle::JsbsimC172,
    ] {
        flight.select_vehicle(vehicle)?;
        flight.restart()?;
        flight.advance_by(FRAME_S, ControlInputs::default(), SimTimeScale::RealTime)?;
        for spec in flight.vehicle_cameras().to_vec() {
            if spec.airframe != AirframeVisibility::External {
                continue;
            }
            let Some(camera) = flight.virtual_camera(BodyEllipsoid::WGS84, &spec) else {
                continue;
            };
            let place = sim_geo::ecef_to_geodetic(camera.pose.position_ecef);
            if let Some(ground_m) = flight.surface.ellipsoidal_ground_m(&place) {
                let clear_m = place.height_m - ground_m;
                assert!(clear_m > 0.5, "{vehicle:?} {}: {clear_m} m", spec.id);
            }
        }
    }
    Ok(())
}
