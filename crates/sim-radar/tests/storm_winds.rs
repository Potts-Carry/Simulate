//! The tail radar flown through a hurricane, its winds held against the wind
//! that truly blows there.

use std::ops::Range;

use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_geo::{Geodetic, UtcTime};
use sim_radar::{OwnMotion, RadarPlatform, TailRadar, TailRay, TailSpec, WindEstimate};
use sim_rf::{BentEarth, GroundTrack, OpenSea, RfScene};
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};
use sim_weather::{WeatherPreset, WeatherWorld};

const EYE_DEG: (f64, f64) = (26.12, -75.82);
const HEIGHT_M: f64 = 3_000.0;
const SPEED_M_S: f64 = 120.0;
/// Difference that hurricane researchers found between winds from the real set
/// and from instruments that flew through the same air, m/s (Gamache, Marks and
/// Roux 1995).
const REAL_ERROR_M_S: f64 = 2.5;
const ALL_HEIGHTS: Range<f64> = 0.0..20.0e3;
/// Where the rain has frozen and falls slowly.
const ICE: Range<f64> = 6.0e3..12.0e3;

/// A storm and the flight north through its eye.
struct Pass {
    air: WeatherWorld,
    from_m: f64,
    /// Error of the wind the aircraft's own instruments read, m/s.
    misread_m_s: DVec3,
    radar: TailRadar,
}

fn utc(seconds: f64) -> UtcTime {
    UtcTime::from_unix_seconds(1_441_000_000.0).advanced_by(seconds)
}

#[cfg(test)]
impl Pass {
    /// Flies for `seconds` from `from_m` north of the eye, with rays and gates
    /// half as fine as the real set's.
    fn flown(from_m: f64, seconds: u32) -> Self {
        Self::misreading(DVec3::ZERO, from_m, seconds)
    }

    /// As [`Self::flown`], with instruments whose wind is `misread_m_s` off.
    fn misreading(misread_m_s: DVec3, from_m: f64, seconds: u32) -> Self {
        let anchor = Geodetic::from_degrees(26.0, -76.0, 0.0);
        let preset = WeatherPreset::HurricaneEyewall;
        let spec = TailSpec {
            gate_m: 300.0,
            gates: 200,
            rays_per_sweep: 180,
            ..TailSpec::wp3d_tail()
        };
        let mut pass = Self {
            air: WeatherWorld::from_preset(preset, &anchor, utc(0.0)),
            from_m,
            misread_m_s,
            radar: TailRadar::new(spec, 5).unwrap(),
        };
        for step in 0..=seconds * 4 {
            pass.step(f64::from(step) / 4.0);
        }
        pass
    }

    fn step(&mut self, seconds: f64) {
        let velocity = DVec3::X * SPEED_M_S;
        let north_m = self.from_m + SPEED_M_S * seconds;
        let position = Geodetic::from_degrees(EYE_DEG.0 + north_m / 110_800.0, EYE_DEG.1, HEIGHT_M);
        let platform = RadarPlatform {
            at: SimInstant::from_ticks_u128((seconds * TICKS_PER_SECOND as f64).round() as u128),
            position,
            velocity_ned_m_s: velocity,
            heading_rad: 0.0,
            pitch_rad: 0.03,
            roll_rad: 0.0,
        };
        let own = OwnMotion {
            velocity_ned_m_s: velocity,
            wind_ned_m_s: self.wind(&position, seconds) + self.misread_m_s,
        };
        let scene = RfScene {
            air: &self.air,
            surface: &OpenSea,
            emitters: &[],
            utc: utc(seconds),
        };
        self.radar.advance(&platform, &own, scene).unwrap();
    }

    fn wind(&self, position: &Geodetic, seconds: f64) -> DVec3 {
        self.air
            .sample(position, utc(seconds))
            .unwrap()
            .wind_ned_m_s
    }

    /// Speeds read and speeds off by half a wrap or more, over every ray held.
    fn wrapped_wrongly(&self) -> (usize, usize) {
        let nyquist = self.radar.spec().set.nyquist_m_s();
        let mut errors = self.radar.rays().flat_map(|ray| self.errors(ray));
        errors.by_ref().fold((0, 0), |(all, wrong), error| {
            (all + 1, wrong + usize::from(error.abs() > nyquist))
        })
    }

    fn errors(&self, ray: &TailRay) -> Vec<f64> {
        let down = ray.direction_ned;
        let earth = BentEarth::from_height(ray.origin.height_m);
        let track = GroundTrack::from_bearing(&ray.origin, down.y.atan2(down.x));
        let elevation = (-down.z).asin();
        let read = |(gate, reading): (usize, &sim_radar::TailGate)| {
            let range_m = (gate as f64 + 0.5) * ray.gate_m;
            let height_m = earth.height_m(range_m, elevation);
            let at = track.point(earth.ground_distance_m(range_m, elevation), height_m);
            let truth = self.wind(&at, ray.at.as_seconds()).dot(down);
            Some(f64::from(reading.speed_m_s()?) - truth)
        };
        ray.gates.iter().enumerate().filter_map(read).collect()
    }

    /// Error of one component of the wind at `heights_m`, root mean square,
    /// and how many winds it is over.
    fn wind_error(&self, heights_m: Range<f64>) -> (f64, usize) {
        let mut count = 0;
        let mut sum = 0.0;
        for sheet in self.radar.winds() {
            let within = |wind: &&WindEstimate| heights_m.contains(&wind.position.height_m);
            for wind in sheet.winds.iter().filter(within) {
                let truth = self.wind(&wind.position, sheet.at.as_seconds());
                sum += (wind.north_m_s - truth.x).powi(2) + (wind.east_m_s - truth.y).powi(2);
                count += 1;
            }
        }
        ((sum / (2 * count) as f64).sqrt(), count)
    }
}

#[test]
fn the_rain_bands_give_back_the_wind_that_blows_in_them() {
    let pass = Pass::flown(-85.0e3, 300);
    let (error, count) = pass.wind_error(ALL_HEIGHTS);
    assert!(count > 2_000, "{count} winds");
    assert!(error < REAL_ERROR_M_S, "{error} m/s over {count} winds");
    let (error, count) = pass.wind_error(ICE);
    assert!(count > 1_000, "{count} winds in the ice");
    assert!(error < REAL_ERROR_M_S, "{error} m/s in the ice");
    let (read, wrong) = pass.wrapped_wrongly();
    assert!(read > 15_000 && wrong == 0, "{wrong} of {read}");
}

/// Across the wall the wind climbs by some 60 m/s, five times what the pulses
/// can tell apart, and rain on its far side stands beyond a silent eye.
#[test]
fn a_flight_out_of_the_eye_through_the_wall_keeps_every_speed_straight() {
    let pass = Pass::flown(-22.0e3, 300);
    let (read, wrong) = pass.wrapped_wrongly();
    assert!(read > 5_000 && wrong == 0, "{wrong} of {read}");
    let (error, count) = pass.wind_error(ALL_HEIGHTS);
    assert!(count > 1_000, "{count} winds");
    assert!(error < REAL_ERROR_M_S, "{error} m/s over {count} winds");
}

/// The aircraft's own wind only tells the set which wrap to start from, so an
/// error in it leaves every measured speed and wind as it was.
#[test]
fn a_misread_wind_at_the_aircraft_changes_nothing_the_radar_measures() {
    let [right, misread] = [DVec3::ZERO, DVec3::new(4.0, -4.0, 0.0)]
        .map(|misread| Pass::misreading(misread, -60.0e3, 60).radar);
    assert!(right.winds().any(|sheet| !sheet.winds.is_empty()));
    assert!(right == misread);
}
