//! Flight planning on [`super::FlightDeckSession`]: received weather, and the evaluation of a plan
//! against it, the airspace and the restrictions in effect along the way.

use super::FlightDeckSession;
use flightdeck_map::airspace::query::{GeoBounds, RouteAirspaceReader, trace_crossings};
use flightdeck_planning::airspace::CorridorAirspace;
use flightdeck_planning::barbs::{BarbQuery, wind_barbs};
use flightdeck_planning::corridor::Lane;
use flightdeck_planning::desk::{Evaluation, PlanInput, PlanningProduct};
use flightdeck_planning::error::{IngestError, NavLogError};
use flightdeck_planning::navlog::TrackPoint;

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
        self.planning.ingest(product, bytes)
    }

    /// Evaluates a plan against everything received so far.
    ///
    /// # Errors
    ///
    /// Returns [`NavLogError`] when the route or performance cannot be flown.
    pub fn evaluate_plan(&self, input: &PlanInput) -> Result<Evaluation, NavLogError> {
        self.planning.evaluate(input, |track, lanes| {
            self.corridor_airspace(track, lanes, input.now_unix)
        })
    }

    /// GeoJSON wind barbs for the visible map, from the forecast held for planning.
    #[must_use]
    pub fn wind_barbs_geojson(&self, query: &BarbQuery) -> String {
        wind_barbs(query, self.planning.winds()).to_string()
    }

    /// Looks up the airspace over and under every lane, each at the time the flight is there.
    fn corridor_airspace(
        &self,
        track: &[TrackPoint],
        lanes: &[Lane],
        now_unix: i64,
    ) -> CorridorAirspace {
        let mut index = self.airspace_index.lock().ok();
        let mut charted = index
            .as_mut()
            .and_then(|guard| guard.as_mut())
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
