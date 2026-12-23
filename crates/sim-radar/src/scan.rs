//! The turning antenna and the radials it leaves on the scope.

use std::sync::Arc;

use glam::DVec3;
use sim_geo::Geodetic;
use sim_spacetime::{SimInstant, TickSpan};
use world_propagation::SPEED_OF_LIGHT_M_S;

use crate::beam::GroundTrack;
use crate::precipitation::to_db;
use crate::receiver::{GateNoise, detection_ratio};
use crate::trace::{Pointing, trace};
use crate::{RadarError, RadarScene, RadarSpec};

#[cfg(test)]
mod tests;

/// Metres in one international nautical mile.
pub const METERS_PER_NAUTICAL_MILE: f64 = 1_852.0;
/// Shortest range the scope can be set to, nautical miles.
const RANGE_FLOOR_NM: f64 = 5.0;
/// Gain adjustment either way, dB.
const GAIN_LIMIT_DB: f64 = 40.0;

/// The knobs on the operator's panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarControls {
    /// Whether the set transmits. Switching it off clears the scope.
    pub transmitting: bool,
    /// Antenna tilt above the horizontal, degrees.
    pub tilt_deg: f64,
    /// Range at the rim of the scope, nautical miles.
    pub range_nm: f64,
    /// Gain over the calibrated setting, dB. It brightens the picture and
    /// changes no measurement.
    pub gain_db: f64,
}

impl Default for RadarControls {
    fn default() -> Self {
        Self {
            transmitting: true,
            tilt_deg: 0.0,
            range_nm: 80.0,
            gain_db: 0.0,
        }
    }
}

/// The aircraft carrying the antenna.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarPlatform {
    /// When the state below holds.
    pub at: SimInstant,
    /// Antenna position; height above the reference ellipsoid.
    pub position: Geodetic,
    /// Velocity over the ground, north-east-down, m/s.
    pub velocity_ned_m_s: DVec3,
    /// True heading, radians.
    pub heading_rad: f64,
    /// Pitch, nose up positive, radians.
    pub pitch_rad: f64,
    /// Roll, right wing down positive, radians.
    pub roll_rad: f64,
}

impl RadarPlatform {
    fn is_finite(&self) -> Result<(), RadarError> {
        for (field, value) in [
            ("latitude", self.position.lat_rad),
            ("longitude", self.position.lon_rad),
            ("height", self.position.height_m),
            ("velocity", self.velocity_ned_m_s.length_squared()),
            ("heading", self.heading_rad),
            ("pitch", self.pitch_rad),
            ("roll", self.roll_rad),
        ] {
            if !value.is_finite() {
                return Err(RadarError::NonFinitePlatform { field });
            }
        }
        Ok(())
    }

    /// Where the antenna was `ago_s` before this state, on a straight path.
    fn position_before(&self, ago_s: f64) -> Geodetic {
        let v = self.velocity_ned_m_s;
        let height_m = self.position.height_m + v.z * ago_s;
        let track = GroundTrack::from_bearing(&self.position, libm::atan2(v.y, v.x));
        track.point(-libm::hypot(v.x, v.y) * ago_s, height_m)
    }
}

/// What the receiver measured along one direction.
#[derive(Debug, Clone, PartialEq)]
pub struct Radial {
    /// True bearing of the middle of the radial, degrees.
    pub azimuth_deg: f64,
    /// When it was painted.
    pub at: SimInstant,
    /// Where the antenna was.
    pub origin: Geodetic,
    /// Length of one gate, metres.
    pub gate_m: f64,
    /// Reflectivity inferred from the echo in each gate, dBZ, or `None` where
    /// nothing stood clear of the noise. The set corrects for range alone:
    /// rain in front, an unevenly filled beam and sea or land echo all stay in
    /// the figure, as they do on the real scope.
    pub gates_dbz: Vec<Option<f32>>,
}

impl Radial {
    /// Reflectivity at slant range `range_m`, dBZ.
    #[must_use]
    pub fn dbz_at(&self, range_m: f64) -> Option<f32> {
        if range_m.is_nan() || range_m < 0.0 {
            return None;
        }
        self.gates_dbz
            .get((range_m / self.gate_m) as usize)
            .copied()
            .flatten()
    }
}

/// A scanning weather radar. A clone is a snapshot of it, and shares the
/// radials painted so far, so a host can keep many.
#[derive(Debug, Clone, PartialEq)]
pub struct WeatherRadar {
    spec: RadarSpec,
    seed: u64,
    controls: RadarControls,
    radials: Vec<Option<Arc<Radial>>>,
    /// Number of the newest radial, counted from the start of the clock.
    newest: Option<u128>,
}

impl WeatherRadar {
    /// A radar built like `spec`, whose noise is fixed by `seed`.
    pub fn new(spec: RadarSpec, seed: u64) -> Result<Self, RadarError> {
        spec.validate()?;
        Ok(Self {
            spec,
            seed,
            controls: RadarControls::default(),
            radials: vec![None; spec.radials_per_turn as usize],
            newest: None,
        })
    }

    /// How this radar is built.
    #[must_use]
    pub fn spec(&self) -> &RadarSpec {
        &self.spec
    }

    /// The panel as it is set.
    #[must_use]
    pub fn controls(&self) -> RadarControls {
        self.controls
    }

    /// Turns the knobs, each held to its stops. Radials already painted stay
    /// until the antenna comes round again.
    pub fn set_controls(&mut self, controls: RadarControls) {
        let held = |value: f64, low: f64, high: f64, was: f64| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                was
            }
        };
        let was = self.controls;
        let tilt = self.spec.tilt_limit_deg;
        self.controls = RadarControls {
            transmitting: controls.transmitting,
            tilt_deg: held(controls.tilt_deg, -tilt, tilt, was.tilt_deg),
            range_nm: held(
                controls.range_nm,
                RANGE_FLOOR_NM,
                self.unambiguous_range_nm(),
                was.range_nm,
            ),
            gain_db: held(controls.gain_db, -GAIN_LIMIT_DB, GAIN_LIMIT_DB, was.gain_db),
        };
        if !self.controls.transmitting {
            self.clear();
        }
    }

    /// Range beyond which an echo returns after the next pulse has left.
    fn unambiguous_range_nm(&self) -> f64 {
        let range_m = SPEED_OF_LIGHT_M_S / (2.0 * self.spec.pulse_rate_hz);
        (range_m / METERS_PER_NAUTICAL_MILE).max(RANGE_FLOOR_NM)
    }

    fn clear(&mut self) {
        self.radials.fill(None);
        self.newest = None;
    }

    /// Radials on the scope, in no particular order of age.
    pub fn radials(&self) -> impl Iterator<Item = &Radial> {
        self.radials.iter().flatten().map(Arc::as_ref)
    }

    /// The radial covering true bearing `azimuth_deg`, if it has been painted.
    #[must_use]
    pub fn radial_toward(&self, azimuth_deg: f64) -> Option<&Radial> {
        let turn = azimuth_deg.rem_euclid(360.0) / 360.0;
        let index = (turn * f64::from(self.spec.radials_per_turn)) as usize;
        self.radials.get(index)?.as_deref()
    }

    /// The radial painted last: where the antenna points.
    #[must_use]
    pub fn newest_radial(&self) -> Option<&Radial> {
        self.radials.get(self.slot(self.newest?))?.as_deref()
    }

    fn slot(&self, radial: u128) -> usize {
        (radial % u128::from(self.spec.radials_per_turn.max(1))) as usize
    }

    /// Paints every radial the antenna swept up to `platform.at`, and returns
    /// how many. The antenna's bearing follows from the clock alone.
    ///
    /// A gap longer than a turn repaints one turn. A clock that ran backwards
    /// drops the radials of the undone future; restore a clone to rewind
    /// exactly. On an error the scope keeps what was painted before it.
    pub fn advance(
        &mut self,
        platform: &RadarPlatform,
        scene: RadarScene<'_>,
    ) -> Result<u32, RadarError> {
        if !self.controls.transmitting {
            return Ok(0);
        }
        platform.is_finite()?;
        let period = self.spec.radial_period().ticks_u128().max(1);
        let due = platform.at.ticks_u128() / period;
        if self.newest.is_some_and(|newest| newest > due) {
            self.forget_after(platform.at, due);
            return Ok(0);
        }
        let turn = u128::from(self.spec.radials_per_turn);
        let first = self.newest.map_or(due, |newest| {
            newest.saturating_add(1).max((due + 1).saturating_sub(turn))
        });
        let mut painted = 0u32;
        for number in first..=due {
            let ticks = number.saturating_mul(period);
            let radial = self.paint(number, SimInstant::from_ticks_u128(ticks), platform, scene)?;
            let slot = self.slot(number);
            if let Some(place) = self.radials.get_mut(slot) {
                *place = Some(Arc::new(radial));
            }
            self.newest = Some(number);
            painted = painted.wrapping_add(1);
        }
        Ok(painted)
    }

    /// Paints the bearings the scope still lacks as seen from `platform`, and
    /// returns how many, so a picture taken early in a run shows a set that
    /// has been on for a while.
    pub fn fill_scope(
        &mut self,
        platform: &RadarPlatform,
        scene: RadarScene<'_>,
    ) -> Result<u32, RadarError> {
        let mut painted = self.advance(platform, scene)?;
        if !self.controls.transmitting {
            return Ok(painted);
        }
        for number in 0..u128::from(self.spec.radials_per_turn) {
            let slot = self.slot(number);
            if self.radials.get(slot).is_some_and(Option::is_none) {
                let radial = self.paint(number, platform.at, platform, scene)?;
                if let Some(place) = self.radials.get_mut(slot) {
                    *place = Some(Arc::new(radial));
                }
                painted = painted.wrapping_add(1);
            }
        }
        Ok(painted)
    }

    fn forget_after(&mut self, now: SimInstant, due: u128) {
        for place in &mut self.radials {
            if place.as_ref().is_some_and(|radial| radial.at > now) {
                *place = None;
            }
        }
        self.newest = Some(due);
    }

    fn paint(
        &self,
        number: u128,
        at: SimInstant,
        platform: &RadarPlatform,
        scene: RadarScene<'_>,
    ) -> Result<Radial, RadarError> {
        let ago: TickSpan = platform.at.duration_since(at);
        let ago_s = ago.as_seconds();
        let step_deg = 360.0 / f64::from(self.spec.radials_per_turn.max(1));
        let azimuth_deg = (self.slot(number) as f64 + 0.5) * step_deg;
        let origin = platform.position_before(ago_s);
        let pointing = Pointing {
            antenna: origin,
            bearing_rad: azimuth_deg.to_radians(),
            elevation_deg: self.elevation_deg(platform, azimuth_deg.to_radians()),
        };
        let range_m = self.controls.range_nm * METERS_PER_NAUTICAL_MILE;
        let gates = (range_m / self.spec.gate_m).ceil() as u32;
        let scene = RadarScene {
            utc: scene.utc.advanced_by(-ago_s),
            ..scene
        };
        let noise = GateNoise::of_radial(self.seed, number);
        let gates_dbz = trace(&self.spec, scene, &pointing, gates)?
            .iter()
            .zip(0u32..)
            .map(|(echo, gate)| self.measure(echo.precipitation_w + echo.surface_w, gate, noise))
            .collect();
        Ok(Radial {
            azimuth_deg,
            at,
            origin,
            gate_m: self.spec.gate_m,
            gates_dbz,
        })
    }

    /// Elevation of the beam axis toward `bearing_rad`: the tilt, plus the pitch
    /// and roll the mount has run out of travel to take out.
    fn elevation_deg(&self, platform: &RadarPlatform, bearing_rad: f64) -> f64 {
        let limit = self.spec.stabilization_limit_deg;
        let beyond = |angle_rad: f64| {
            let angle = angle_rad.to_degrees();
            angle - angle.clamp(-limit, limit)
        };
        let relative = bearing_rad - platform.heading_rad;
        self.controls.tilt_deg + beyond(platform.pitch_rad) * libm::cos(relative)
            - beyond(platform.roll_rad) * libm::sin(relative)
    }

    /// Reflectivity the set reads from `echo_w`, or `None` within the noise.
    fn measure(&self, echo_w: f64, gate: u32, noise: GateNoise) -> Option<f32> {
        let looks = self.spec.looks_per_radial();
        let floor_w = self.spec.noise_power_w();
        let received_w = (echo_w + floor_w) * noise.speckle(gate, looks);
        if received_w < floor_w * detection_ratio(looks) {
            return None;
        }
        let range_m = (f64::from(gate) + 0.5) * self.spec.gate_m;
        let reflectivity =
            (received_w - floor_w) * range_m * range_m / self.spec.weather_constant_w_m2();
        Some(to_db(reflectivity) as f32)
    }
}
