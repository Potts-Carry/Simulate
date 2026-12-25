//! The navigation data that the route of a clearance is read with.

use flightdeck_map::cifp::CifpDatabase;
use flightdeck_map::navdata::NavdataStore;
use icao_fpl::RouteData;

use super::FlightDeckSession;

/// Airways of the open procedure database, and the points of the session. What is not open or not
/// current is not known.
pub struct ClearanceRouteData<'a> {
    procedures: Option<&'a CifpDatabase>,
    points: Option<&'a NavdataStore>,
    now_utc_s: f64,
}

impl<'a> ClearanceRouteData<'a> {
    /// The data at `now_utc_s`. A session that is on another body than Earth has no points for it.
    #[must_use]
    pub fn new(
        session: Option<&'a FlightDeckSession>,
        procedures: Option<&'a CifpDatabase>,
        now_utc_s: f64,
    ) -> Self {
        let on_earth = session.filter(|session| session.planet.is_earth_wgs84());
        Self {
            procedures,
            points: on_earth.map(|session| &session.navdata),
            now_utc_s,
        }
    }
}

impl RouteData for ClearanceRouteData<'_> {
    fn airway_points(&self, airway: &str, from: &str, to: &str) -> Option<Vec<String>> {
        let points = self.procedures?.expand_airway(airway, from, to, true)?;
        Some(points.into_iter().map(|point| point.ident).collect())
    }

    fn covers(&self, aerodrome: &str) -> bool {
        self.points
            .is_some_and(|points| points.publishes_airport(aerodrome, self.now_utc_s))
    }

    fn has_point(&self, name: &str) -> bool {
        self.points
            .is_some_and(|points| points.has_designator(name, self.now_utc_s))
    }
}

#[cfg(test)]
mod tests;
