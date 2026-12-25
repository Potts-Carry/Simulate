//! What the aircraft knows of its place: by satellite, and by reckoning once those are gone.

use core::f64::consts::TAU;

use glam::{DVec2, DVec3};
use sim_core::{SimInstant, TICKS_PER_SECOND, TickSpan, VehicleState};
use sim_gnss::{Receiver, SatelliteInView, Solution};
use sim_radar::RadarPlatform;
use sim_rf::{GateNoise, RfError, RfScene};

use super::Flight;
use crate::sensor_bus::SensorErrors;
use crate::vehicles::FreeFlightVehicle;

#[cfg(test)]
mod tests;

/// Fixes the receiver gives in a second, as those built for approaches by satellite do.
const FIXES_PER_S: u64 = 5;
const _: () = assert!(TICKS_PER_SECOND.is_multiple_of(FIXES_PER_S));
const FIX_PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND / FIXES_PER_S);
/// Drift of an inertial set, m/s: one nautical mile an hour, the class that aircraft carry.
const INERTIAL_DRIFT_M_S: f64 = 1_852.0 / 3_600.0;
/// Fixes the way an inertial set drifts, so every run of a flight repeats it.
const DRIFT_SEED: u64 = 0x494E_5321;

/// How the aircraft goes on when its receiver has lost the satellites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fallback {
    /// By heading, airspeed and the last wind.
    Reckoning,
    /// By an inertial set.
    Inertial,
    /// Not at all: what shows the position is a tablet or a ground station.
    LastFix,
}

impl Fallback {
    /// What an aircraft of type `vehicle` has, or `None` if a chain of sensors, navigator and
    /// flight controller of its own tells it its place.
    pub(super) const fn of(vehicle: FreeFlightVehicle) -> Option<Self> {
        match vehicle {
            FreeFlightVehicle::C172Mission => None,
            FreeFlightVehicle::JsbsimWp3d | FreeFlightVehicle::JsbsimLongitude => {
                Some(Self::Inertial)
            }
            FreeFlightVehicle::AviateX500Direct | FreeFlightVehicle::JsbsimP38g => {
                Some(Self::LastFix)
            }
            FreeFlightVehicle::JsbsimC172
            | FreeFlightVehicle::JsbsimC172p
            | FreeFlightVehicle::AviateFixedWingDirect
            | FreeFlightVehicle::Kinematic
            | FreeFlightVehicle::External(_) => Some(Self::Reckoning),
        }
    }
}

/// Where the aircraft's position comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionBasis {
    /// The satellites.
    Satellites,
    /// Heading, airspeed and the last wind.
    DeadReckoning,
    /// An inertial set that nothing corrects.
    Inertial,
    /// The last fix, however long ago.
    LastFix,
}

/// The last fix of the receiver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fix {
    pub(super) at: SimInstant,
    /// Where the aircraft was, before the errors of the receiver.
    pub(super) state: VehicleState,
}

/// How far a position nothing corrects has strayed, north and east.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Drift {
    offset_m: DVec2,
    rate_m_s: DVec2,
}

/// The satellite receiver, and the reckoning that takes over from it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PositionFix {
    fallback: Fallback,
    receiver: Receiver,
    /// When the receiver last listened.
    at: Option<SimInstant>,
    fix: Option<Fix>,
    /// How much worse than with nothing in the way that fix was.
    strain: f64,
    /// What was left of the speed over the ground after airspeed and heading at the last fix,
    /// m/s: the wind, as the aircraft knows it.
    wind_m_s: DVec2,
    drift: Option<Drift>,
}

impl PositionFix {
    pub(super) fn new(fallback: Fallback) -> Self {
        Self {
            fallback,
            receiver: Receiver::default(),
            at: None,
            fix: None,
            strain: 1.0,
            wind_m_s: DVec2::ZERO,
            drift: None,
        }
    }

    /// Listens to the satellites if a fix is due as the aircraft stands at `platform`, which
    /// is `state`, and reckons on without them.
    pub(super) fn advance(
        &mut self,
        platform: &RadarPlatform,
        state: &VehicleState,
        scene: RfScene<'_>,
    ) -> Result<(), RfError> {
        let since = self.at.filter(|last| *last <= platform.at);
        let gap = since.map(|last| platform.at.duration_since(last));
        if gap.is_some_and(|gap| gap < FIX_PERIOD) {
            return Ok(());
        }
        let back = state.attitude * DVec3::NEG_Z;
        (self.receiver).advance(platform.at, &platform.position, back, scene)?;
        self.at = Some(platform.at);
        let velocity = platform.velocity_ned_m_s;
        let air = scene.air_at(0.0, &platform.position)?.wind_ned_m_s;
        let nose = DVec2::from_angle(platform.heading_rad) * platform.pitch_rad.cos();
        let through_air = nose * (velocity - air).length();
        let velocity = velocity.truncate();
        if let Some(solution) = self.receiver.solution() {
            self.strain = solution.strain;
            self.wind_m_s = velocity - through_air;
            self.drift = None;
            self.fix = Some(Fix {
                at: platform.at,
                state: *state,
            });
            return Ok(());
        }
        let rate_m_s = match self.fallback {
            Fallback::Reckoning => through_air + self.wind_m_s - velocity,
            Fallback::LastFix => -velocity,
            Fallback::Inertial => self.drift.map_or_else(
                || {
                    let chance = GateNoise::of_radial(DRIFT_SEED, platform.at.ticks_u128());
                    DVec2::from_angle(TAU * chance.uniform(0)) * INERTIAL_DRIFT_M_S
                },
                |drift| drift.rate_m_s,
            ),
        };
        let so_far = self.drift.unwrap_or_default();
        let gap_s = gap.map_or(0.0, |gap| gap.as_seconds());
        self.drift = Some(Drift {
            offset_m: so_far.offset_m + so_far.rate_m_s * gap_s,
            rate_m_s,
        });
        Ok(())
    }

    pub(super) fn basis(&self) -> PositionBasis {
        match (self.drift, self.fallback) {
            (None, _) => PositionBasis::Satellites,
            (Some(_), Fallback::Reckoning) => PositionBasis::DeadReckoning,
            (Some(_), Fallback::Inertial) => PositionBasis::Inertial,
            (Some(_), Fallback::LastFix) => PositionBasis::LastFix,
        }
    }

    /// The receiver's last fix and what it says of it, while it has one.
    pub(super) fn fix(&self) -> Option<(&Fix, &Solution)> {
        self.fix.as_ref().zip(self.receiver.solution())
    }

    /// The satellites over the horizon.
    pub(super) fn in_view(&self) -> &[SatelliteInView] {
        self.receiver.in_view()
    }

    /// Noise rise caused by other transmitters at the GNSS receiver, dB.
    pub(super) fn noise_rise_db(&self) -> f64 {
        self.receiver.noise_rise_db()
    }

    /// The errors the aircraft flies with at `now`, given the `quiet` ones of its sensors with
    /// nothing in the receiver's way. Height rests on the barometer and does not stray.
    pub(super) fn errors(&self, quiet: SensorErrors, now: SimInstant) -> SensorErrors {
        let drift = self.drift.unwrap_or_default();
        let since = self.at.filter(|at| *at <= now);
        let ahead_s = since.map_or(0.0, |at| now.duration_since(at).as_seconds());
        let strayed_m = drift.offset_m + drift.rate_m_s * ahead_s;
        let strain = DVec3::new(self.strain, self.strain, 1.0);
        SensorErrors {
            position_ned_m: quiet.position_ned_m * strain + strayed_m.extend(0.0),
            velocity_ned_m_s: quiet.velocity_ned_m_s * strain + drift.rate_m_s.extend(0.0),
            ..quiet
        }
    }
}

impl Flight {
    /// Where the aircraft's position comes from, or `None` in a flight whose navigation is
    /// another's: a spacecraft's, or that of a flight controller aboard.
    #[must_use]
    pub fn position_basis(&self) -> Option<PositionBasis> {
        self.radio.position.as_ref().map(PositionFix::basis)
    }

    /// How far other transmitters raise the GNSS receiver's noise floor, dB.
    #[must_use]
    pub fn gnss_noise_rise_db(&self) -> Option<f64> {
        self.radio.position.as_ref().map(PositionFix::noise_rise_db)
    }
}
