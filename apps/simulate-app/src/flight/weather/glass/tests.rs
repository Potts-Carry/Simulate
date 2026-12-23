//! Rain on the glass of flown aircraft, through the real flight model.

use sim_atmosphere::PrecipitationKind;
use sim_core::ControlInputs;
use sim_geo::Geodetic;
use sim_render::WindshieldOpticsFrame;
use sim_scenario::SimTimeScale;
use sim_weather::{CustomWeatherParams, WeatherPreset};

use crate::error::AppSimError;
use crate::flight::Flight;
use crate::supervisor_rig::{
    DELAWARE_RUNWAY_BEARING_RAD, DELAWARE_RUNWAY_HEIGHT_M, DELAWARE_RUNWAY_LAT_DEG,
    DELAWARE_RUNWAY_LON_DEG,
};
use crate::weather_rig::{StartupSpawnOverride, StartupVehicle, StartupWeatherConfig};

/// Glass after six seconds in steady moderate rain, starting dry.
fn glass_in_rain(
    vehicle: StartupVehicle,
    throttle: f64,
    airborne: bool,
) -> Result<WindshieldOpticsFrame, AppSimError> {
    let mut flight = Flight::new()?;
    flight.apply_startup_weather(&StartupWeatherConfig {
        vehicle: Some(vehicle),
        preset: WeatherPreset::Custom,
        custom: Some(CustomWeatherParams {
            wind_speed_kt: 0.0,
            gust_kt: 0.0,
            cloud_coverage: 0.96,
            precip_kind: PrecipitationKind::Rain,
            precip_rate_mm_h: 8.0,
            ..CustomWeatherParams::default()
        }),
        on_ground: !airborne,
        spawn: airborne.then(|| StartupSpawnOverride::Airborne {
            spawn: Geodetic::from_degrees(
                DELAWARE_RUNWAY_LAT_DEG,
                DELAWARE_RUNWAY_LON_DEG,
                DELAWARE_RUNWAY_HEIGHT_M + 300.0,
            ),
            heading_rad: DELAWARE_RUNWAY_BEARING_RAD,
            field_elev_m: DELAWARE_RUNWAY_HEIGHT_M,
        }),
        dynamic_evolution: false,
        ..StartupWeatherConfig::default()
    })?;
    flight.update_system_controls(|sys| {
        sys.wheel_brake_norm = if airborne { 0.0 } else { 1.0 };
    });
    let controls = ControlInputs {
        throttle,
        ..ControlInputs::default()
    };
    for _ in 0..180 {
        flight.advance_by(1.0 / 30.0, controls, SimTimeScale::RealTime)?;
    }
    let eye = flight.display_vehicle_state().position_ecef;
    Ok(flight.weather_render_frame(eye, true).windshield)
}

#[test]
fn flying_through_rain_wets_the_glass_more_than_standing_in_it() -> Result<(), AppSimError> {
    let parked = glass_in_rain(StartupVehicle::C172s, 0.0, false)?;
    let flying = glass_in_rain(StartupVehicle::C172s, 0.7, true)?;
    assert!(parked.wetness > 0.1, "parked {parked:?}");
    assert!(
        flying.catch_mm_h > 3.0 * parked.catch_mm_h,
        "flying {flying:?}"
    );
    assert!(flying.wetness > parked.wetness + 0.2, "flying {flying:?}");
    Ok(())
}

#[test]
fn power_drives_water_only_where_a_propeller_blows_on_the_glass() -> Result<(), AppSimError> {
    let idle = glass_in_rain(StartupVehicle::C172s, 0.0, false)?;
    let run_up = glass_in_rain(StartupVehicle::C172s, 1.0, false)?;
    assert!(run_up.propwash_m_s > idle.propwash_m_s + 10.0, "{run_up:?}");
    assert!(run_up.catch_mm_h > 1.3 * idle.catch_mm_h, "{run_up:?}");
    // The propellers of the P-38 stand on the wings, clear of the gondola.
    let wing_props = glass_in_rain(StartupVehicle::P38g, 0.6, false)?;
    assert_eq!(wing_props.propwash_m_s, 0.0);
    assert!(wing_props.wetness > 0.1, "{wing_props:?}");
    Ok(())
}
