//! Passive RF detection and bearing-only geolocation.
//!
//! A [`PassiveReceiver`] listens across a monitored [`Band`] without transmitting,
//! reports every [`Emitter`] that rises above its noise threshold as an [`Intercept`],
//! and fuses rolling bearing lines into triangulated [`EmitterTrack`]s once the
//! platform moves across a baseline.

use std::collections::{BTreeMap, VecDeque};

use core::f64::consts::{FRAC_PI_2, TAU};
use glam::DVec3;
use sim_geo::{Geodetic, LocalFrame};

use crate::{Antenna, Band, GateNoise, RfError, RfScene, from_db, receiver_noise_dbm};

#[cfg(test)]
mod tests;
mod triangulate;

pub use triangulate::triangulate;

/// Maximum number of bearing lines retained per tracked emitter.
const MAX_LINES: usize = 64;
/// Seconds without an intercept before a track is dropped.
const MAX_AGE_S: f64 = 120.0;
/// Minimum bearing baseline parallax needed to attempt triangulation, degrees.
pub(super) const MIN_SPAN_DEG: f64 = 5.0;
/// Mixing constant for per-band deterministic noise keys.
const BAND_SALT: u64 = 0x9E37_79B9_7F4A_7C15;

/// Fixed parameters of a passive RF receiver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassiveSpec {
    /// Spectrum slice monitored by the receiver.
    pub band: Band,
    /// Receiver noise figure, dB.
    pub noise_figure_db: f64,
    /// Analysis channel bandwidth setting the thermal noise floor, Hz.
    pub resolution_hz: f64,
    /// Minimum SNR above thermal noise to declare an intercept, dB.
    pub threshold_db: f64,
    /// One-sigma bearing error floor at high SNR, degrees.
    pub bearing_floor_deg: f64,
}

impl PassiveSpec {
    /// A wideband airborne monitor covering 800 MHz to 10.2 GHz.
    #[must_use]
    pub const fn wideband() -> Self {
        Self {
            band: Band {
                center_hz: 5.5e9,
                width_hz: 9.4e9,
            },
            noise_figure_db: 6.0,
            resolution_hz: 1.0e6,
            threshold_db: 10.0,
            bearing_floor_deg: 2.0,
        }
    }

    /// Thermal noise floor in the receiver's analysis channel, dBm.
    #[must_use]
    pub fn noise_dbm(&self) -> f64 {
        receiver_noise_dbm(self.resolution_hz, self.noise_figure_db)
    }

    /// Checks that every parameter is finite and physically usable.
    pub fn validate(&self) -> Result<(), RfError> {
        let positive = "must be finite and positive";
        RfError::unless(
            self.band.center_hz.is_finite() && self.band.center_hz > 0.0,
            "band.center_hz",
            self.band.center_hz,
            positive,
        )?;
        RfError::unless(
            self.band.width_hz.is_finite() && self.band.width_hz >= 0.0,
            "band.width_hz",
            self.band.width_hz,
            "must be finite and not negative",
        )?;
        RfError::unless(
            self.noise_figure_db.is_finite(),
            "noise_figure_db",
            self.noise_figure_db,
            "must be finite",
        )?;
        RfError::unless(
            self.resolution_hz.is_finite() && self.resolution_hz > 0.0,
            "resolution_hz",
            self.resolution_hz,
            positive,
        )?;
        RfError::unless(
            self.threshold_db.is_finite() && self.threshold_db >= 0.0,
            "threshold_db",
            self.threshold_db,
            "must be finite and not negative",
        )?;
        RfError::unless(
            self.bearing_floor_deg.is_finite() && self.bearing_floor_deg > 0.0,
            "bearing_floor_deg",
            self.bearing_floor_deg,
            positive,
        )
    }
}

/// One passive intercept measured during a single [`PassiveReceiver::listen`] call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intercept {
    /// Measured true bearing from north toward east, `[0, TAU)` radians.
    pub azimuth_rad: f64,
    /// Measured elevation angle above the local horizontal, radians.
    pub elevation_rad: f64,
    /// One-sigma angular uncertainty of the measurement, radians.
    pub sigma_rad: f64,
    /// Received power within the monitored band, dBm.
    pub power_dbm: f64,
    /// Signal-to-noise ratio above thermal noise, dB.
    pub snr_db: f64,
    /// Band occupied by the detected transmitter.
    pub band: Band,
}

/// One bearing observation used for geolocation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BearingLine {
    /// Position of the receiving antenna when the bearing was measured.
    pub origin: Geodetic,
    /// Measured true bearing from north toward east, radians.
    pub azimuth_rad: f64,
    /// One-sigma bearing uncertainty, radians.
    pub sigma_rad: f64,
}

/// A bearing-only horizontal position fix for a tracked emitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmitterFix {
    /// Triangulated horizontal position with the height of the reference origin.
    pub position: Geodetic,
    /// Estimated 95% horizontal error radius, metres.
    pub accuracy_m: f64,
    /// Number of bearing lines fused into this fix.
    pub samples: usize,
    /// Maximum angular parallax across the fused bearing lines, degrees.
    pub span_deg: f64,
}

/// Rolling track of one detected emitter band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmitterTrack {
    /// Band occupied by the tracked emitter.
    pub band: Band,
    /// Most recent measured true bearing, radians.
    pub bearing_rad: f64,
    /// Most recent received power, dBm.
    pub power_dbm: f64,
    /// Most recent SNR above thermal noise, dB.
    pub snr_db: f64,
    /// Triangulated emitter position once baseline parallax suffices.
    pub fix: Option<EmitterFix>,
}

/// Rounded `(center_khz, width_khz)` key identifying an emitter band.
type TrackKey = (i64, i64);

#[derive(Debug, Clone, PartialEq)]
struct TrackState {
    band: Band,
    last_s: f64,
    bearing_rad: f64,
    power_dbm: f64,
    snr_db: f64,
    lines: VecDeque<BearingLine>,
    fix: Option<EmitterFix>,
}

/// A passive RF detector that reports bearings and triangulates emitters over time.
#[derive(Debug, Clone, PartialEq)]
pub struct PassiveReceiver {
    spec: PassiveSpec,
    seed: u64,
    looks: u128,
    last_s: Option<f64>,
    history: BTreeMap<TrackKey, TrackState>,
    intercepts: Vec<Intercept>,
    tracks: Vec<EmitterTrack>,
}

impl PassiveReceiver {
    /// Creates a passive receiver built to `spec` with deterministic noise seed `seed`.
    pub fn new(spec: PassiveSpec, seed: u64) -> Result<Self, RfError> {
        spec.validate()?;
        Ok(Self {
            spec,
            seed,
            looks: 0,
            last_s: None,
            history: BTreeMap::new(),
            intercepts: Vec::new(),
            tracks: Vec::new(),
        })
    }

    /// Listens from `antenna` into `scene`, updating intercepts and rolling tracks.
    pub fn listen(
        &mut self,
        antenna: &Antenna,
        scene: RfScene<'_>,
    ) -> Result<&[Intercept], RfError> {
        let now_s = scene.utc.unix_seconds();
        if self.last_s.is_some_and(|prev| now_s < prev) {
            self.history.clear();
            self.tracks.clear();
            self.looks = 0;
        }
        self.last_s = Some(now_s);
        self.intercepts.clear();
        self.history
            .retain(|_, state| now_s - state.last_s <= MAX_AGE_S);
        if scene.emitters.is_empty() {
            self.rebuild_tracks();
            return Ok(&self.intercepts);
        }
        let noise_dbm = self.spec.noise_dbm();
        let min_dbm = noise_dbm + self.spec.threshold_db;
        let arrivals = scene.arrivals(antenna, &self.spec.band, min_dbm)?;
        let origin = antenna.position();
        let frame = LocalFrame::at(&origin);
        for wave in arrivals {
            let snr_db = wave.power_dbm - noise_dbm;
            if snr_db < self.spec.threshold_db {
                continue;
            }
            let intercept = self.measure(&frame, wave.toward, wave.band, wave.power_dbm, snr_db);
            self.record_intercept(now_s, origin, intercept);
            self.intercepts.push(intercept);
        }
        self.rebuild_tracks();
        Ok(&self.intercepts)
    }

    /// Intercepts measured during the most recent [`listen`](Self::listen) call.
    #[must_use]
    pub fn intercepts(&self) -> &[Intercept] {
        &self.intercepts
    }

    /// Currently active emitter tracks, ordered by band.
    #[must_use]
    pub fn tracks(&self) -> &[EmitterTrack] {
        &self.tracks
    }

    fn measure(
        &mut self,
        frame: &LocalFrame,
        toward_ecef: DVec3,
        band: Band,
        power_dbm: f64,
        snr_db: f64,
    ) -> Intercept {
        let ned = frame.ecef_to_ned_vector(toward_ecef);
        let true_az = libm::atan2(ned.y, ned.x);
        let true_el = libm::asin((-ned.z).clamp(-1.0, 1.0));
        let excess = from_db(snr_db - self.spec.threshold_db).max(1.0);
        let floor = self.spec.bearing_floor_deg;
        let sigma_rad = libm::hypot(floor, floor * libm::sqrt(4.0 / excess)).to_radians();
        let key = track_key(band);
        let salt = (key.0 as u64).wrapping_mul(BAND_SALT) ^ (key.1 as u64);
        let noise = GateNoise::of_radial(self.seed ^ salt, self.looks);
        self.looks = self.looks.wrapping_add(1);
        let azimuth_rad = (true_az + noise.gaussian(0) * sigma_rad).rem_euclid(TAU);
        let elevation_rad = (true_el + noise.gaussian(1) * sigma_rad).clamp(-FRAC_PI_2, FRAC_PI_2);
        Intercept {
            azimuth_rad,
            elevation_rad,
            sigma_rad,
            power_dbm,
            snr_db,
            band,
        }
    }

    fn record_intercept(&mut self, now_s: f64, origin: Geodetic, intercept: Intercept) {
        let key = track_key(intercept.band);
        let state = self.history.entry(key).or_insert_with(|| TrackState {
            band: intercept.band,
            last_s: now_s,
            bearing_rad: intercept.azimuth_rad,
            power_dbm: intercept.power_dbm,
            snr_db: intercept.snr_db,
            lines: VecDeque::new(),
            fix: None,
        });
        state.band = intercept.band;
        state.last_s = now_s;
        state.bearing_rad = intercept.azimuth_rad;
        state.power_dbm = intercept.power_dbm;
        state.snr_db = intercept.snr_db;
        state.lines.push_back(BearingLine {
            origin,
            azimuth_rad: intercept.azimuth_rad,
            sigma_rad: intercept.sigma_rad,
        });
        while state.lines.len() > MAX_LINES {
            state.lines.pop_front();
        }
        let slice: Vec<BearingLine> = state.lines.iter().copied().collect();
        state.fix = triangulate(&slice);
    }

    fn rebuild_tracks(&mut self) {
        self.tracks.clear();
        for state in self.history.values() {
            self.tracks.push(EmitterTrack {
                band: state.band,
                bearing_rad: state.bearing_rad,
                power_dbm: state.power_dbm,
                snr_db: state.snr_db,
                fix: state.fix,
            });
        }
    }
}

fn track_key(band: Band) -> TrackKey {
    (
        (band.center_hz / 1_000.0).round() as i64,
        (band.width_hz / 1_000.0).round() as i64,
    )
}
