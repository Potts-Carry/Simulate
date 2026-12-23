//! Holds the weather received for a plan and evaluates the whole plan at once.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::advisories::{
    Advisory, AdvisoryCoverage, HazardSpan, NearbyPilotReport, PilotReport, SNAPSHOT_HALF_S,
    hazards_along, parse_gairmets, parse_pilot_reports, parse_sigmets, reports_near,
};
use crate::aloft::{AloftForecast, AloftSeries};
use crate::assessment::{AirspaceAlong, Evidence, Finding, alternate_required, assess};
use crate::cruising::FlightRules;
use crate::daylight::Daylight;
use crate::error::{IngestError, NavLogError};
use crate::navlog::{
    AltitudeOption, NavLog, NavLogInput, PlannedFlight, PlanningPerformance, ReserveRule, RouteFix,
    TrackPoint, compare_altitudes, plan_flight,
};
use crate::outlook::AirportOutlook;
use crate::profile::{
    FreezingPoint, ProfileAirSample, TerrainClearance, TerrainSample, freezing_level,
    least_clearance, wind_grid,
};
use crate::terminal::{StationForecast, StationObservation, parse_forecasts, parse_observations};

#[cfg(test)]
mod tests;

/// Altitudes offered for comparison.
const MAX_ALTITUDE_OPTIONS: usize = 6;
/// Two G-AIRMET packages of five snapshots.
const MAX_GAIRMET_SNAPSHOTS: usize = 10;

/// A plan to evaluate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanInput {
    /// Route from departure to destination, without the missed approach.
    pub fixes: Vec<RouteFix>,
    /// Departure elevation in feet.
    pub departure_elevation_ft: f64,
    /// Destination elevation in feet.
    pub destination_elevation_ft: f64,
    /// Planned cruise altitude in feet.
    pub cruise_altitude_ft: f64,
    /// Highest altitude the aircraft is planned at in feet.
    pub ceiling_ft: f64,
    /// Planned take-off in Unix seconds.
    pub departure_unix: i64,
    /// Present time in Unix seconds.
    pub now_unix: i64,
    /// Flight rules.
    pub rules: FlightRules,
    /// Cruise true airspeed in knots.
    pub cruise_tas_kt: f64,
    /// Cruise fuel flow in gallons per hour.
    pub cruise_burn_gph: f64,
    /// Usable fuel at engine start in gallons, when entered.
    #[serde(default)]
    pub fuel_on_board_gal: Option<f64>,
    /// Alternate airport, when planned.
    #[serde(default)]
    pub alternate: Option<RouteFix>,
    /// Terrain along the route, as far as it is loaded.
    #[serde(default)]
    pub terrain: Vec<TerrainSample>,
}

/// Everything the vertical profile draws except terrain, which the caller already has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSlice {
    /// Top of the altitude axis in feet.
    pub top_ft: f64,
    /// Flown path.
    pub track: Vec<TrackPoint>,
    /// Wind and temperature samples.
    pub air: Vec<ProfileAirSample>,
    /// Freezing level along the route.
    pub freezing_level: Vec<FreezingPoint>,
    /// Where the path comes closest to the ground, absent without terrain.
    pub least_clearance: Option<TerrainClearance>,
    /// Airspace over and under the route.
    #[serde(flatten)]
    pub airspace: AirspaceAlong,
    /// Advisories on the path.
    pub hazards: Vec<HazardSpan>,
}

/// A plan with everything known about it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    /// Nav log with fuel and times.
    pub log: NavLog,
    /// Other cruising altitudes that fit the rules, lowest first.
    pub altitudes: Vec<AltitudeOption>,
    /// Weather at the departure airport at take-off.
    pub departure: AirportOutlook,
    /// Weather at the destination on arrival.
    pub destination: AirportOutlook,
    /// Weather at the alternate on arrival at the destination.
    pub alternate: Option<AirportOutlook>,
    /// Sun at the destination on arrival.
    pub arrival_daylight: Daylight,
    /// Vertical profile.
    pub profile: ProfileSlice,
    /// Pilot reports near the path, nearest first.
    pub pilot_reports: Vec<NearbyPilotReport>,
    /// What to look at, most serious first.
    pub findings: Vec<Finding>,
}

/// Weather a plan is evaluated against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanningProduct {
    /// GFS winds, temperature and humidity as GRIB2.
    WindsAloft,
    /// AWC METAR JSON.
    Observations,
    /// AWC TAF JSON.
    Forecasts,
    /// AWC SIGMET JSON.
    Sigmets,
    /// AWC G-AIRMET JSON.
    Gairmets,
    /// AWC PIREP JSON.
    PilotReports,
}

/// Weather received for planning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanningDesk {
    winds: AloftSeries,
    observations: BTreeMap<String, StationObservation>,
    forecasts: BTreeMap<String, StationForecast>,
    sigmets: Option<Vec<Advisory>>,
    /// By the time each snapshot is valid at.
    gairmets: BTreeMap<i64, Vec<Advisory>>,
    pilot_reports: Vec<PilotReport>,
}

impl PlanningDesk {
    /// Adds received weather and returns how many records were read.
    ///
    /// # Errors
    ///
    /// Returns [`IngestError`] when the bytes are not the named product. What was held before
    /// stays.
    pub fn ingest(&mut self, product: PlanningProduct, bytes: &[u8]) -> Result<usize, IngestError> {
        match product {
            PlanningProduct::WindsAloft => self.ingest_aloft(bytes),
            PlanningProduct::Observations => self.ingest_observations(bytes),
            PlanningProduct::Forecasts => self.ingest_forecasts(bytes),
            PlanningProduct::Sigmets => self.ingest_sigmets(bytes),
            PlanningProduct::Gairmets => self.ingest_gairmets(bytes),
            PlanningProduct::PilotReports => self.ingest_pilot_reports(bytes),
        }
    }

    /// Adds a GRIB2 forecast hour.
    fn ingest_aloft(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        self.winds.insert(AloftForecast::from_grib2(bytes)?);
        Ok(1)
    }

    /// Adds station observations and returns how many were read. Newer reports replace older ones.
    fn ingest_observations(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        let received = parse_observations(bytes)?;
        let count = received.len();
        for observation in received {
            let held = self.observations.get(&observation.station);
            if held.is_none_or(|held| held.observed_unix <= observation.observed_unix) {
                self.observations
                    .insert(observation.station.clone(), observation);
            }
        }
        Ok(count)
    }

    /// Adds terminal forecasts and returns how many were read. Newer issues replace older ones.
    fn ingest_forecasts(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        let received = parse_forecasts(bytes)?;
        let count = received.len();
        for forecast in received {
            let held = self.forecasts.get(&forecast.station);
            if held.is_none_or(|held| held.issued_unix <= forecast.issued_unix) {
                self.forecasts.insert(forecast.station.clone(), forecast);
            }
        }
        Ok(count)
    }

    /// Replaces the SIGMETs with a complete list and returns how many were read.
    fn ingest_sigmets(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        let received = parse_sigmets(bytes)?;
        let count = received.len();
        self.sigmets = Some(received);
        Ok(count)
    }

    /// Adds G-AIRMET snapshots and returns how many hazard areas were read.
    ///
    /// A snapshot is a complete list for its time, so it replaces what was held for that time.
    fn ingest_gairmets(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        let received = parse_gairmets(bytes)?;
        for valid_unix in received.valid_unix {
            let at_that_time = received
                .advisories
                .iter()
                .filter(|advisory| advisory.from_unix == valid_unix - SNAPSHOT_HALF_S)
                .cloned()
                .collect();
            self.gairmets.insert(valid_unix, at_that_time);
        }
        while self.gairmets.len() > MAX_GAIRMET_SNAPSHOTS {
            self.gairmets.pop_first();
        }
        Ok(received.advisories.len())
    }

    /// Replaces the pilot reports and returns how many were read.
    fn ingest_pilot_reports(&mut self, bytes: &[u8]) -> Result<usize, IngestError> {
        self.pilot_reports = parse_pilot_reports(bytes)?;
        Ok(self.pilot_reports.len())
    }

    /// Advisories that have not ended by `now_unix`.
    fn current_advisories(&self, now_unix: i64) -> Vec<Advisory> {
        self.sigmets
            .iter()
            .flatten()
            .chain(self.gairmets.values().flatten())
            .filter(|advisory| advisory.to_unix > now_unix)
            .cloned()
            .collect()
    }

    fn advisory_coverage(&self) -> AdvisoryCoverage {
        AdvisoryCoverage {
            sigmets: self.sigmets.is_some(),
            gairmets_until_unix: self
                .gairmets
                .last_key_value()
                .map(|(valid_unix, _)| valid_unix + SNAPSHOT_HALF_S),
        }
    }

    /// Winds aloft held.
    #[must_use]
    pub const fn winds(&self) -> &AloftSeries {
        &self.winds
    }

    /// Evaluates a plan. `airspace_along` looks up the airspace over and under the flown path.
    ///
    /// # Errors
    ///
    /// Returns [`NavLogError`] when the route or performance cannot be flown.
    pub fn evaluate(
        &self,
        input: &PlanInput,
        airspace_along: impl FnOnce(&[TrackPoint]) -> AirspaceAlong,
    ) -> Result<Evaluation, NavLogError> {
        let (Some(from), Some(to)) = (input.fixes.first(), input.fixes.last()) else {
            return Err(NavLogError::RouteTooShort);
        };
        let nav_input = input.nav_log_input(from, to);
        let PlannedFlight { log, track } = plan_flight(&nav_input, &self.winds)?;
        let airspace = airspace_along(&track);
        let hazards = hazards_along(&track, &self.current_advisories(input.now_unix), |point| {
            self.winds
                .freezing_level_ft(point.latitude_deg, point.longitude_deg, point.at_unix)
        });
        let arrival = log.arrival_unix;
        let departure = self.outlook(
            from,
            input.departure_elevation_ft,
            log.departure_unix,
            input,
        );
        let destination = self.outlook(to, input.destination_elevation_ft, arrival, input);
        let arrival_daylight = Daylight::at(to.latitude_deg, to.longitude_deg, arrival);
        let highest_terrain = input
            .terrain
            .iter()
            .map(|sample| sample.elevation_ft)
            .fold(0.0, f64::max);
        let top_ft = chart_top_ft(log.top_altitude_ft.max(highest_terrain));
        let profile = ProfileSlice {
            top_ft,
            air: wind_grid(&track, &self.winds, top_ft),
            freezing_level: freezing_level(&track, &self.winds),
            least_clearance: least_clearance(&track, &input.terrain),
            airspace,
            hazards,
            track,
        };
        let findings = assess(&Evidence {
            rules: input.rules,
            log: &log,
            track: &profile.track,
            departure: &departure,
            destination: &destination,
            alternate_required: self.alternate_required(to, arrival, input),
            alternate_planned: input.alternate.is_some(),
            arrival_daylight: &arrival_daylight,
            elevations_ft: (input.departure_elevation_ft, input.destination_elevation_ft),
            terrain: &input.terrain,
            airspace: &profile.airspace,
            hazards: &profile.hazards,
            advisory_coverage: self.advisory_coverage(),
            freezing_level: &profile.freezing_level,
            air: &profile.air,
        });
        Ok(Evaluation {
            altitudes: self.altitude_options(input, &nav_input, &log, highest_terrain),
            alternate: input
                .alternate
                .as_ref()
                .map(|alternate| self.outlook(alternate, 0.0, arrival, input)),
            log,
            departure,
            destination,
            arrival_daylight,
            pilot_reports: reports_near(&profile.track, &self.pilot_reports),
            profile,
            findings,
        })
    }

    fn outlook(
        &self,
        airport: &RouteFix,
        elevation_ft: f64,
        at_unix: i64,
        input: &PlanInput,
    ) -> AirportOutlook {
        AirportOutlook::new(
            airport,
            elevation_ft,
            at_unix,
            input.now_unix,
            self.observations.values(),
            self.forecasts.values(),
        )
    }

    /// Looks at the forecast every half hour from an hour before to an hour after the arrival. No
    /// forecast group is shorter than that.
    fn alternate_required(&self, to: &RouteFix, arrival: i64, input: &PlanInput) -> Option<bool> {
        let window: Vec<AirportOutlook> = (-2..=2)
            .map(|half_hours: i64| {
                self.outlook(
                    to,
                    input.destination_elevation_ft,
                    arrival + half_hours * 1_800,
                    input,
                )
            })
            .collect();
        alternate_required(&window)
    }

    fn altitude_options(
        &self,
        input: &PlanInput,
        nav_input: &NavLogInput,
        log: &NavLog,
        highest_terrain_ft: f64,
    ) -> Vec<AltitudeOption> {
        let Some(longest) = log
            .legs
            .iter()
            .max_by(|a, b| a.distance_nm.total_cmp(&b.distance_nm))
        else {
            return Vec::new();
        };
        let surface = highest_terrain_ft
            .max(input.departure_elevation_ft)
            .max(input.destination_elevation_ft);
        let mut altitudes =
            input
                .rules
                .altitudes(longest.course_magnetic_deg, surface, input.ceiling_ft);
        // Keep the ones nearest the plan when there are more than fit.
        altitudes.sort_by(|a, b| {
            let off = |altitude: f64| (altitude - input.cruise_altitude_ft).abs();
            off(*a).total_cmp(&off(*b))
        });
        altitudes.truncate(MAX_ALTITUDE_OPTIONS);
        altitudes.sort_by(f64::total_cmp);
        let mut options = compare_altitudes(nav_input, &altitudes, &self.winds);
        // An altitude above the first unreachable one changes nothing.
        if let Some(first_unreached) = options.iter().position(|option| !option.reached) {
            options.truncate(first_unreached);
        }
        options
    }
}

impl PlanInput {
    fn nav_log_input(&self, from: &RouteFix, to: &RouteFix) -> NavLogInput {
        // Night is decided at both ends in still air; the few minutes the wind moves the arrival
        // are inside the uncertainty of the take-off time.
        let still_air_s = self
            .fixes
            .windows(2)
            .filter_map(|pair| {
                let [a, b] = pair else { return None };
                Some(crate::navlog::distance_and_course(a, b).0)
            })
            .sum::<f64>()
            / self.cruise_tas_kt.max(1.0)
            * 3_600.0;
        let night_at =
            |fix: &RouteFix, at| Daylight::at(fix.latitude_deg, fix.longitude_deg, at).is_night;
        let night = night_at(from, self.departure_unix)
            || night_at(to, self.departure_unix + still_air_s.round() as i64);
        NavLogInput {
            fixes: self.fixes.clone(),
            departure_elevation_ft: self.departure_elevation_ft,
            destination_elevation_ft: self.destination_elevation_ft,
            cruise_altitude_ft: self.cruise_altitude_ft,
            departure_unix: self.departure_unix,
            performance: PlanningPerformance::from_cruise(self.cruise_tas_kt, self.cruise_burn_gph),
            fuel_on_board_gal: self.fuel_on_board_gal,
            alternate: self.alternate.clone(),
            reserve_rule: match (self.rules, night) {
                (FlightRules::Ifr, _) => ReserveRule::Ifr,
                (FlightRules::Vfr, true) => ReserveRule::VfrNight,
                (FlightRules::Vfr, false) => ReserveRule::VfrDay,
            },
        }
    }
}

/// Whole thousands with room above the path for the airspace and weather over it.
fn chart_top_ft(highest_ft: f64) -> f64 {
    ((highest_ft * 1.35).max(highest_ft + 2_000.0) / 1_000.0).ceil() * 1_000.0
}
