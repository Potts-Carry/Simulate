use glam::DVec3;
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_scenario::SimTimeScale;

use super::{Attitude, StormPilot, wrap_pi};
use crate::error::AppSimError;
use crate::flight::Flight;
use crate::weather_rig::{
    PENETRATION_ALTITUDE_M, PENETRATION_COURSE_RAD, StartupVehicle, WeatherShowcaseCase,
};

const STEP_S: f64 = 1.0 / 30.0;

/// What the aircraft met in one region of the storm.
#[derive(Debug, Default)]
struct Leg {
    loads: Vec<f64>,
    rain_mm_h: f64,
    crab_rad: f64,
}

impl Leg {
    fn note(&mut self, flight: &Flight) {
        let state = flight.vehicle_state();
        let local = LocalFrame::at(&ecef_to_geodetic(state.position_ecef));
        let nose = state.attitude * DVec3::X;
        let heading = nose.dot(local.east()).atan2(nose.dot(local.north()));
        let crab = wrap_pi(heading - Attitude::of(&state).track_rad).abs();
        self.crab_rad = self.crab_rad.max(crab);
        self.rain_mm_h = self.rain_mm_h.max(flight.steady_air().rain_mm_h);
        self.loads.extend(
            flight
                .specific_force_frd_m_s2()
                .map(|force| -force.z / 9.806_65),
        );
    }

    /// Standard deviation of the load factor, in g.
    fn roughness_g(&self) -> f64 {
        let count = self.loads.len().max(1) as f64;
        let mean = self.loads.iter().sum::<f64>() / count;
        (self.loads.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / count).sqrt()
    }
}

#[test]
fn a_penetration_reaches_the_calm_eye_through_a_rough_wet_eyewall() -> Result<(), AppSimError> {
    let mut flight = Flight::new()?;
    let mut cfg = WeatherShowcaseCase::HurricanePenetration.config();
    cfg.vehicle = Some(StartupVehicle::P38g);
    flight.apply_startup_weather_at(&cfg, 1_780_000_000.0)?;
    flight.update_system_controls(|sys| sys.gear_down = false);
    let mut pilot = StormPilot::new(PENETRATION_COURSE_RAD, PENETRATION_ALTITUDE_M, 105.0);
    let (mut wall, mut eye) = (Leg::default(), Leg::default());
    let mut nearest_m = f64::MAX;
    for step in 0..26_000_u32 {
        let controls = pilot.steer(&flight, STEP_S);
        flight.advance_by(STEP_S, controls, SimTimeScale::RealTime)?;
        let (north, east) = flight.cyclone_offset_ne_m().unwrap_or((f64::MAX, 0.0));
        let range_m = north.hypot(east);
        nearest_m = nearest_m.min(range_m);
        // The first minute settles the spawn speed onto the penetration speed.
        if step > 1_800 {
            let height = ecef_to_geodetic(flight.vehicle_state().position_ecef).height_m;
            let off = (height - PENETRATION_ALTITUDE_M).abs();
            assert!(off < 90.0, "{off:.0} m off altitude at {range_m:.0} m");
        }
        if (17_000.0..27_000.0).contains(&range_m) {
            wall.note(&flight);
        } else if range_m < 8_000.0 {
            eye.note(&flight);
        }
    }
    assert!(nearest_m < 500.0, "missed the eye by {nearest_m:.0} m");
    assert!(wall.rain_mm_h > 35.0 && eye.rain_mm_h == 0.0);
    assert!(wall.crab_rad > 0.3, "crab {} rad", wall.crab_rad);
    let (rough, smooth) = (wall.roughness_g(), eye.roughness_g());
    assert!((0.08..0.6).contains(&rough), "eyewall roughness {rough} g");
    assert!(smooth < 0.02, "eye roughness {smooth} g");
    Ok(())
}
