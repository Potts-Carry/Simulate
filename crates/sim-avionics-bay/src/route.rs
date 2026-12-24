//! The route a set of avionics shares with the rest of the cockpit.

/// A point of a route.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutePoint {
    /// Its name, as a pilot enters it.
    pub ident: String,
    /// Latitude, degrees north.
    pub latitude_deg: f64,
    /// Longitude, degrees east.
    pub longitude_deg: f64,
}
