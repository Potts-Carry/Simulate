//! Serializable scenario model. Configuration times use the units in their names.

use std::collections::BTreeSet;

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sim_geo::{Geodetic, UtcTime, geodetic_to_ecef};
use sim_spacetime::{SimEpoch, TickSpan};

use crate::{AIRSPACE_SCHEMA_VERSION, Error, milliseconds};

/// One WGS84 point in the schedule's route geometry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Latitude in degrees north.
    pub lat_deg: f64,
    /// Longitude in degrees east.
    pub lon_deg: f64,
    /// Height in metres above the WGS84 ellipsoid.
    pub height_m: f64,
}

impl Point {
    pub(crate) fn ecef(self) -> DVec3 {
        geodetic_to_ecef(&Geodetic::from_degrees(
            self.lat_deg,
            self.lon_deg,
            self.height_m,
        ))
    }

    fn validate(self) -> Result<(), Error> {
        if ![self.lat_deg, self.lon_deg, self.height_m]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(Error::NonFinite("route geometry"));
        }
        if self.lat_deg.abs() > 90.0
            || self.lon_deg.abs() > 180.0
            || !(-1_000.0..=100_000.0).contains(&self.height_m)
        {
            return Err(Error::Invalid("WGS84 route point outside supported range"));
        }
        Ok(())
    }
}

/// Physical resource node. Stands have unlimited capacity in v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vertiport {
    /// Stable port id.
    pub id: String,
    /// Location of the stands and pads.
    pub position: Point,
    /// Globally unique pad ids, shared by arrivals and departures.
    pub pads: Vec<String>,
    /// Takeoff pad occupation from liftoff, seconds.
    pub departure_s: u32,
    /// Landing pad occupation from touchdown, seconds.
    pub arrival_s: u32,
}

/// Publicly scheduled direct leg. V1 registers one aircraft per leg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    /// Stable dispatch id and secondary FCFS key.
    pub id: String,
    /// Unique airframe on the origin stand at time zero.
    pub aircraft_id: String,
    /// Origin vertiport.
    pub origin: String,
    /// Destination vertiport.
    pub destination: String,
    /// First time at which dispatch may release this leg, seconds from start.
    pub scheduled_s: u32,
    /// Airborne time, seconds.
    pub duration_s: u32,
    /// Zero for an empty repositioning leg.
    pub passengers: u16,
    /// Intermediate route points visited at equal time intervals.
    #[serde(default)]
    pub waypoints: Vec<Point>,
}

/// A normalized control setting latched from a native episode step onward.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stick {
    /// Number of native steps already completed, starting at zero.
    pub from_step: u64,
    /// Roll in [-1, 1].
    pub roll: f64,
    /// Pitch in [-1, 1].
    pub pitch: f64,
    /// Yaw in [-1, 1].
    pub yaw: f64,
    /// Throttle in [0, 1].
    pub throttle: f64,
}

/// Optional live Delaware nominal cruise on the kinematic EpisodeEnv.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cruise {
    /// Stable id distinct from scheduled aircraft.
    pub aircraft_id: String,
    /// Per-axis standard deviation of initial horizontal position, metres.
    pub start_jitter_m: f64,
    /// Strictly ordered stick changes. Initial stick is neutral.
    pub controls: Vec<Stick>,
}

/// Data needed for a reproducible world, independent of seed and intervention log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Required airspace format version.
    pub schema_version: u32,
    /// UTC anchor of simulation start in integral Unix seconds.
    pub start_utc_unix_s: i64,
    /// Decision spacing in whole milliseconds.
    pub step_ms: u32,
    /// Maximum duration, in seconds, on the decision grid.
    pub horizon_s: u32,
    /// Latency of motion reports in milliseconds. Dispatch messages are immediate.
    #[serde(default)]
    pub delivery_delay_ms: u32,
    /// Per-axis position report error standard deviation in metres.
    #[serde(default)]
    pub position_noise_m: f64,
    /// Independent probability of a masked motion report in thousandths.
    #[serde(default)]
    pub dropout_per_mille: u16,
    /// Monte Carlo trial, independent of the batch index.
    #[serde(default)]
    pub trial: u64,
    /// Public resource graph.
    pub vertiports: Vec<Vertiport>,
    /// Schedule known from reset.
    pub flights: Vec<Flight>,
    /// Optional background aircraft, independent of vertiport capacity.
    #[serde(default)]
    pub cruise: Option<Cruise>,
}

impl Scenario {
    /// Decode and validate a versioned scenario document.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let mut spec: Self = serde_json::from_str(json)?;
        spec.prepare()?;
        Ok(spec)
    }

    /// Built-in two-flight capacity experiment with exact, noise-free reports.
    pub fn two_flights() -> Result<Self, Error> {
        Self::from_json(include_str!("../scenarios/two_flights.json"))
    }

    /// Built-in synthetic NY/NJ traffic. All schedules and positions are illustrative.
    pub fn ny_nj() -> Result<Self, Error> {
        Self::from_json(include_str!("../scenarios/ny_nj.json"))
    }

    /// Resize scheduled demand by cycling the timetable and issuing fresh ids.
    /// Capacity, times, geometry and any single background episode stay fixed.
    pub fn resize_demand(&mut self, count: usize) -> Result<(), Error> {
        if self.flights.is_empty() || count == 0 {
            return Err(Error::Invalid("positive traffic demand required"));
        }
        let n = self.flights.len();
        let mut flights = Vec::new();
        flights
            .try_reserve_exact(count)
            .map_err(|_| Error::Invalid("fleet too large"))?;
        for (index, original) in self.flights.iter().cycle().take(count).enumerate() {
            let mut copy = original.clone();
            let repeat = index / n;
            if repeat != 0 {
                copy.id = format!("{}-{repeat:06}", original.id);
                copy.aircraft_id = format!("{}-{repeat:06}", original.aircraft_id);
            }
            flights.push(copy);
        }
        self.flights = flights;
        Ok(())
    }

    /// Exact master-clock interval for a decision.
    #[must_use]
    pub fn period(&self) -> TickSpan {
        milliseconds(self.step_ms)
    }

    pub(crate) fn prepare(&mut self) -> Result<SimEpoch, Error> {
        if self.schema_version != AIRSPACE_SCHEMA_VERSION {
            return Err(Error::Schema(self.schema_version));
        }
        if self.step_ms == 0
            || self.horizon_s == 0
            || !(1000 * u64::from(self.horizon_s)).is_multiple_of(self.step_ms.into())
        {
            return Err(Error::Invalid(
                "positive horizon must be an integer number of steps",
            ));
        }
        if !self.position_noise_m.is_finite() {
            return Err(Error::NonFinite("position noise"));
        }
        if !(0.0..=1e6).contains(&self.position_noise_m) || self.dropout_per_mille > 1000 {
            return Err(Error::Invalid("measurement parameters out of range"));
        }
        self.vertiports.sort_by(|a, b| a.id.cmp(&b.id));
        self.flights.sort_by(|a, b| a.id.cmp(&b.id));
        for port in &mut self.vertiports {
            port.pads.sort();
        }
        let mut ports = BTreeSet::new();
        let mut pads = BTreeSet::new();
        for port in &self.vertiports {
            unique(&mut ports, &port.id)?;
            port.position.validate()?;
            if port.pads.is_empty() || port.departure_s == 0 || port.arrival_s == 0 {
                return Err(Error::Invalid("positive capacity and occupancy required"));
            }
            for id in &port.pads {
                unique(&mut pads, id)?;
            }
        }
        self.validate_routes(&ports)?;
        Ok(SimEpoch::builtin_from_utc(UtcTime::from_unix_seconds(
            self.start_utc_unix_s as f64,
        ))?)
    }

    fn validate_routes(&self, ports: &BTreeSet<&str>) -> Result<(), Error> {
        if self.flights.is_empty() {
            return Err(Error::Invalid("empty schedule"));
        }
        let mut flights = BTreeSet::new();
        let mut aircraft = BTreeSet::new();
        for flight in &self.flights {
            unique(&mut flights, &flight.id)?;
            unique(&mut aircraft, &flight.aircraft_id)?;
            for id in [&flight.origin, &flight.destination] {
                if !ports.contains(id.as_str()) {
                    return Err(Error::UnknownResource(id.clone()));
                }
            }
            if flight.origin == flight.destination || flight.duration_s == 0 {
                return Err(Error::Invalid(
                    "leg needs distinct ports and positive duration",
                ));
            }
            for point in &flight.waypoints {
                point.validate()?;
            }
        }
        if let Some(cruise) = &self.cruise {
            unique(&mut aircraft, &cruise.aircraft_id)?;
            cruise.validate()?;
        }
        Ok(())
    }
}

impl Cruise {
    fn validate(&self) -> Result<(), Error> {
        if !self.start_jitter_m.is_finite() {
            return Err(Error::NonFinite("episode scatter"));
        }
        if self.start_jitter_m < 0.0 {
            return Err(Error::Invalid("negative episode scatter"));
        }
        let mut last = None;
        for c in &self.controls {
            if ![c.roll, c.pitch, c.yaw, c.throttle]
                .into_iter()
                .all(f64::is_finite)
            {
                return Err(Error::NonFinite("stick"));
            }
            if last >= Some(c.from_step)
                || c.roll.abs() > 1.0
                || c.pitch.abs() > 1.0
                || c.yaw.abs() > 1.0
                || !(0.0..=1.0).contains(&c.throttle)
            {
                return Err(Error::Invalid("invalid or unordered controls"));
            }
            last = Some(c.from_step);
        }
        Ok(())
    }
}

fn unique<'a>(ids: &mut BTreeSet<&'a str>, id: &'a str) -> Result<(), Error> {
    if id.trim().is_empty() {
        return Err(Error::Invalid("empty id"));
    }
    if !ids.insert(id) {
        return Err(Error::DuplicateId(id.into()));
    }
    Ok(())
}
