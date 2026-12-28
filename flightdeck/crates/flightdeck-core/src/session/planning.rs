//! Flight planning on [`super::FlightDeckSession`]: received weather, and the evaluation of a plan
//! against it, the airspace and the restrictions in effect along the way.

use super::FlightDeckSession;
use flightdeck_map::airspace::query::{
    AirspacePmTilesIndex, GeoBounds, RouteAirspaceReader, trace_crossings,
};
use flightdeck_map::navdata::NavdataStore;
use flightdeck_notam::NotamCoordinator;
use flightdeck_planning::airspace::CorridorAirspace;
use flightdeck_planning::barbs::{BarbQuery, wind_barbs};
use flightdeck_planning::corridor::Lane;
use flightdeck_planning::desk::{Evaluation, PlanInput, PlanningDesk, PlanningProduct};
use flightdeck_planning::error::{IngestError, NavLogError};
use flightdeck_planning::navlog::TrackPoint;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

type SharedAirspace = Arc<Mutex<AirspacePmTilesIndex>>;

/// What the session keeps for planning.
#[derive(Debug, Default)]
pub(super) struct PlanningState {
    desk: Arc<PlanningDesk>,
    /// A reader of the airspace archive of its own. An evaluation uses it for longer than an
    /// inspection of the map may wait.
    airspace: Mutex<Option<SharedAirspace>>,
}

impl PlanningState {
    /// Evaluations from now on read the archive at `path`.
    pub(super) fn open_airspace(&self, path: &Path) {
        self.set_airspace(AirspacePmTilesIndex::open(path).ok());
    }

    /// Evaluations from now on read no airspace.
    pub(super) fn close_airspace(&self) {
        self.set_airspace(None);
    }

    fn set_airspace(&self, index: Option<AirspacePmTilesIndex>) {
        *self.airspace.lock().unwrap_or_else(PoisonError::into_inner) =
            index.map(|index| Arc::new(Mutex::new(index)));
    }
}

/// All that a plan is evaluated against, as the session holds it at one time.
///
/// It costs next to nothing to take. An evaluation takes so long that nothing may wait for it: not
/// the screen, and not the position reports that come in meanwhile. So the session answers no plan
/// itself.
#[derive(Clone)]
pub struct PlanningSnapshot {
    desk: Arc<PlanningDesk>,
    notam: Arc<NotamCoordinator>,
    navdata: NavdataStore,
    airspace: Option<SharedAirspace>,
}

impl FlightDeckSession {
    /// Adds received weather and returns how many records were read.
    ///
    /// # Errors
    ///
    /// Returns [`IngestError`] when the bytes are not the named product. What was held before
    /// stays.
    pub fn ingest_planning(
        &mut self,
        product: PlanningProduct,
        bytes: &[u8],
    ) -> Result<usize, IngestError> {
        Arc::make_mut(&mut self.planning.desk).ingest(product, bytes)
    }

    /// Everything received so far, to evaluate plans against while the session goes on.
    #[must_use]
    pub fn planning_snapshot(&self) -> PlanningSnapshot {
        PlanningSnapshot {
            desk: Arc::clone(&self.planning.desk),
            notam: Arc::clone(&self.notam),
            navdata: self.navdata.clone(),
            airspace: self
                .planning
                .airspace
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        }
    }
}

impl PlanningSnapshot {
    /// Evaluates a plan.
    ///
    /// # Errors
    ///
    /// Returns [`NavLogError`] when the route or performance cannot be flown.
    pub fn evaluate(&self, input: &PlanInput) -> Result<Evaluation, NavLogError> {
        self.desk.evaluate(input, |track, lanes| {
            self.corridor_airspace(track, lanes, input.now_unix)
        })
    }

    /// GeoJSON wind barbs for the visible map.
    #[must_use]
    pub fn wind_barbs_geojson(&self, query: &BarbQuery) -> String {
        wind_barbs(query, self.desk.winds()).to_string()
    }

    /// Looks up the airspace over and under every lane, each at the time the flight is there.
    fn corridor_airspace(
        &self,
        track: &[TrackPoint],
        lanes: &[Lane],
        now_unix: i64,
    ) -> CorridorAirspace {
        let mut index = self
            .airspace
            .as_ref()
            .map(|index| index.lock().unwrap_or_else(PoisonError::into_inner));
        let mut charted = index
            .as_mut()
            .map(|index| RouteAirspaceReader::new(index, self.navdata.comms()));
        let is_charted = charted.is_some();
        let looked_at = GeoBounds::around(
            lanes
                .iter()
                .flat_map(|lane| &lane.samples)
                .map(|sample| (sample.lat_deg, sample.lon_deg)),
        );
        let mut restrictions = self.notam.route_restrictions(now_unix, &looked_at);
        let at_unix = |distance_nm: f64| {
            let next = track.partition_point(|point| point.distance_nm < distance_nm);
            track.get(next).map_or(now_unix, |point| point.at_unix)
        };
        let lanes = lanes
            .iter()
            .map(|lane| {
                let crossings = trace_crossings(&lane.samples, |sample| {
                    let mut hits = match &mut charted {
                        Some(reader) if lane.is_restrictions_only => reader.restrictions_at(sample),
                        Some(reader) => reader.hits_at(sample),
                        None => Vec::new(),
                    };
                    hits.extend(restrictions.hits_at(
                        at_unix(sample.distance_nm),
                        sample.lat_deg,
                        sample.lon_deg,
                    ));
                    hits
                });
                (lane.offset_nm, crossings)
            })
            .collect();
        CorridorAirspace { is_charted, lanes }
    }
}

#[cfg(test)]
mod tests;
