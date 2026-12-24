//! What a set of avionics reads at one step.

use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_core::{AirframeArticulation, VehicleState};
use sim_geo::UtcTime;
use sim_navaids::Listener;
use sim_rf::RfScene;

use crate::{HeardTraffic, ServoReport};

/// What the aircraft's sensors and receivers have at one moment. Nothing in it is the
/// simulation's truth but the motion of the standby instrument, whose own errors are the
/// maker's to add, and the world around the antennas, of which a set tells its crew no more
/// than its receivers make of it.
#[derive(Clone, Copy)]
pub struct Readings<'a> {
    /// The time a satellite receiver gives.
    pub utc: UtcTime,
    /// The navigation solution of the attitude reference and the satellite receiver.
    pub solution: VehicleState,
    /// Specific force at the accelerometers, body forward, right and down, m/s², where the
    /// aircraft has them.
    pub specific_force_m_s2: Option<DVec3>,
    /// The pitot-static system of the primary instruments.
    pub air: Option<AirData>,
    /// What there is for a standby instrument to measure.
    pub standby: StandbyReadings,
    /// The engine, the tanks, the surfaces and the wheels.
    pub airframe: &'a AirframeArticulation,
    /// Where the aircraft's radio antennas are and how they lie, and the runway in use.
    pub antenna: Listener,
    /// The world the antennas are in, for receivers such as [`sim_navaids::NavReceiver`].
    pub around: RfScene<'a>,
    /// The other aircraft its traffic receiver hears.
    pub traffic: &'a [HeardTraffic],
    /// The weather over the whole region, as stations on the ground observe it. It holds
    /// the hour of the flight's weather, whatever hour it is asked for.
    pub weather: &'a dyn AtmosphereField,
    /// The autopilot's servos.
    pub servos: ServoReport,
    /// What the aircraft's systems tell by names of their own, as their last finished step
    /// left it, in the order of [`PowerOn::signals`](crate::PowerOn::signals). `None`
    /// where there is nothing to tell: a sensor without power gives no value. Empty in an
    /// aircraft without systems.
    pub signals: &'a [Option<f64>],
}

/// What a pitot-static system and a temperature probe measure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirData {
    /// Indicated airspeed, m/s.
    pub indicated_m_s: f64,
    /// Pressure at the static port, pascals.
    pub static_pa: Option<f64>,
    /// Temperature of the outside air, kelvin.
    pub temperature_k: Option<f64>,
}

/// What there is for a standby instrument to measure. It has sensors of its own: what the
/// primary ones err by is not in here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandbyReadings {
    /// How the aircraft it is bolted to moves.
    pub motion: VehicleState,
    /// Specific force on it, body forward, right and down, m/s².
    pub specific_force_m_s2: Option<DVec3>,
    /// The air at its ports.
    pub air: Option<AirData>,
}
