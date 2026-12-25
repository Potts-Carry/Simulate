//! The radar flown through the storm the rest of the simulator flies through.

use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_geo::{Geodetic, UtcTime};
use sim_radar::{RadarControls, RadarPlatform, RadarSpec, Radial, WeatherRadar};
use sim_rf::{RadarSurface, RfScene, SurfacePatch};
use sim_scenery::SceneryError;
use sim_spacetime::SimInstant;
use sim_weather::{WeatherPreset, WeatherWorld};

const EYE_DEG: (f64, f64) = (26.12, -75.82);
const HEIGHT_M: f64 = 3_000.0;
const RADIALS: u32 = 24;

/// Leaves the rain alone on the scope.
struct NoGround;

impl RadarSurface for NoGround {
    fn patch(&self, _position: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(None)
    }
}

fn utc() -> UtcTime {
    UtcTime::from_unix_seconds(1_441_000_000.0)
}

fn storm() -> WeatherWorld {
    let anchor = Geodetic::from_degrees(26.0, -76.0, 0.0);
    WeatherWorld::from_preset(WeatherPreset::HurricaneEyewall, &anchor, utc())
}

fn from_eye(north_m: f64, east_m: f64) -> Geodetic {
    let (lat, lon) = EYE_DEG;
    Geodetic::from_degrees(
        lat + north_m / 111_000.0,
        lon + east_m / (111_000.0 * lat.to_radians().cos()),
        HEIGHT_M,
    )
}

/// One turn of a set that paints coarse radials, from a standstill.
#[cfg(test)]
fn turn(air: &WeatherWorld, position: Geodetic) -> WeatherRadar {
    let spec = RadarSpec {
        radials_per_turn: RADIALS,
        ..RadarSpec::wp3d_lower_fuselage()
    };
    let mut radar = WeatherRadar::new(spec, 11).unwrap();
    radar.set_controls(RadarControls {
        tilt_deg: 1.0,
        range_nm: 60.0,
        ..RadarControls::default()
    });
    let last = spec.turn_period.ticks_u128() - 1;
    for ticks in [0, last] {
        let platform = RadarPlatform {
            at: SimInstant::from_ticks_u128(ticks),
            position,
            velocity_ned_m_s: DVec3::ZERO,
            heading_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        };
        let scene = RfScene {
            air,
            surface: &NoGround,
            emitters: &[],
            utc: utc(),
        };
        radar.advance(&platform, scene).unwrap();
    }
    assert_eq!(radar.radials().count(), RADIALS as usize);
    radar
}

/// Range of the strongest reading within `reach_m`, metres.
#[cfg(test)]
fn strongest_m(radial: &Radial, reach_m: f64) -> f64 {
    let gates = (reach_m / radial.gate_m) as usize;
    let (gate, _) = radial
        .gates_dbz
        .iter()
        .take(gates)
        .enumerate()
        .max_by(|(_, a), (_, b)| a.unwrap_or(-99.0).total_cmp(&b.unwrap_or(-99.0)))
        .unwrap();
    (gate as f64 + 0.5) * radial.gate_m
}

/// Distance from the eye at which the storm itself rains hardest, metres.
#[cfg(test)]
fn wettest_m(air: &WeatherWorld) -> f64 {
    let rate = |out: f64| {
        let here = from_eye(out, 0.0);
        air.sample(&here, utc()).unwrap().weather.precip_rate_mm_h
    };
    (0..120)
        .map(|step| f64::from(step) * 500.0)
        .max_by(|a, b| rate(*a).total_cmp(&rate(*b)))
        .unwrap()
}

#[test]
fn the_scope_shows_the_eyewall_the_aircraft_flies_through() {
    let air = storm();
    let radar = turn(&air, from_eye(0.0, 0.0));
    let wall_m = wettest_m(&air);
    for radial in radar.radials() {
        // Loss in the wall itself pulls the brightest gate toward the antenna.
        let seen_m = strongest_m(radial, 60.0e3);
        assert!(
            (wall_m - 6.0e3..=wall_m + 1.5e3).contains(&seen_m),
            "bearing {}: {seen_m} against {wall_m}",
            radial.azimuth_deg
        );
        assert_eq!(radial.dbz_at(5.0e3), None, "rain in the eye");
    }
}

#[test]
fn a_heavy_eyewall_dims_the_far_side_of_the_storm() {
    let air = storm();
    let wall_m = wettest_m(&air);
    let from_m = wall_m + 25.0e3;
    let radar = turn(&air, from_eye(-from_m, 0.0));
    let north = radar.radial_toward(0.0).unwrap();
    let peak = |low_m: f64, high_m: f64| {
        let gates = (low_m / north.gate_m) as usize..(high_m / north.gate_m) as usize;
        north.gates_dbz[gates]
            .iter()
            .flatten()
            .copied()
            .fold(-99.0_f32, f32::max)
    };
    let near = peak(from_m - wall_m - 8.0e3, from_m - wall_m + 8.0e3);
    let far = peak(from_m + wall_m - 8.0e3, from_m + wall_m + 8.0e3);
    assert!(near > far + 3.0, "near {near} dBZ, far {far} dBZ");
}

#[test]
fn the_picture_moves_when_the_aircraft_does() {
    let air = storm();
    let inside = turn(&air, from_eye(0.0, 0.0));
    let outside = turn(&air, from_eye(-40.0e3, 10.0e3));
    let pictures = |radar: &WeatherRadar| -> Vec<Vec<bool>> {
        let shown = |radial: &Radial| radial.gates_dbz.iter().map(Option::is_some).collect();
        radar.radials().map(shown).collect()
    };
    let (inside, outside) = (pictures(&inside), pictures(&outside));
    let differ = inside
        .iter()
        .flatten()
        .zip(outside.iter().flatten())
        .filter(|(a, b)| a != b)
        .count();
    let gates = inside.iter().flatten().count();
    assert!(differ * 5 > gates, "{differ} of {gates} gates differ");
}
