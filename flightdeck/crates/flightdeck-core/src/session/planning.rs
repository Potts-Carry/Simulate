//! Flight planning on [`super::FlightDeckSession`]: received weather, and the evaluation of a plan
//! against it, the airspace and the restrictions in effect along the way.

use super::FlightDeckSession;
use flightdeck_map::airspace::query::{RouteAirspaceReader, RouteSample, trace_crossings};
use flightdeck_planning::assessment::AirspaceAlong;
use flightdeck_planning::barbs::{BarbQuery, wind_barbs};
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
        self.planning
            .evaluate(input, |track| self.airspace_along(track, input.now_unix))
    }

    /// GeoJSON wind barbs for the visible map, from the forecast held for planning.
    #[must_use]
    pub fn wind_barbs_geojson(&self, query: &BarbQuery) -> String {
        wind_barbs(query, self.planning.winds()).to_string()
    }

    fn airspace_along(&self, track: &[TrackPoint], now_unix: i64) -> AirspaceAlong {
        let samples: Vec<RouteSample> = track
            .iter()
            .map(|point| RouteSample {
                distance_nm: point.distance_nm,
                lat_deg: point.latitude_deg,
                lon_deg: point.longitude_deg,
            })
            .collect();
        let mut index = self.airspace_index.lock().ok();
        let mut charted = index
            .as_mut()
            .and_then(|guard| guard.as_mut())
            .map(RouteAirspaceReader::new);
        let restrictions = self.notam.route_hits(now_unix);
        let airspace_charted = charted.is_some();
        let airspaces = trace_crossings(&samples, |sample| {
            let at_unix = track
                .iter()
                .find(|point| point.distance_nm >= sample.distance_nm)
                .map_or(now_unix, |point| point.at_unix);
            let mut hits = charted
                .as_mut()
                .map(|reader| reader.hits_at(sample))
                .unwrap_or_default();
            hits.extend(restrictions(at_unix, sample.lat_deg, sample.lon_deg));
            hits
        });
        AirspaceAlong {
            airspace_charted,
            airspaces,
        }
    }
}

#[cfg(test)]
mod tests;
