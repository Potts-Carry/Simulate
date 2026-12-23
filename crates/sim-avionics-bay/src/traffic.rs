//! The aircraft a traffic receiver hears.

/// Another aircraft on the air.
#[derive(Debug, Clone, PartialEq)]
pub struct HeardTraffic {
    /// Its callsign, or its address where it sends none.
    pub ident: String,
    /// Latitude it reports, degrees north.
    pub latitude_deg: f64,
    /// Longitude it reports, degrees east.
    pub longitude_deg: f64,
    /// Pressure altitude, feet.
    pub pressure_altitude_ft: Option<f64>,
    /// Height above the ellipsoid, feet.
    pub geometric_altitude_ft: Option<f64>,
    /// Vertical speed, feet per minute, climbing positive.
    pub vertical_speed_fpm: Option<f64>,
    /// Track over the ground, or the heading where it sends no track, degrees true.
    pub track_deg: Option<f64>,
    /// Speed over the ground, knots.
    pub ground_speed_kt: Option<f64>,
    /// It says it is on the ground.
    pub on_ground: bool,
    /// Seconds since it was last heard.
    pub age_s: f64,
}
