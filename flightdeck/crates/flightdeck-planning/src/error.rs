//! Typed failures for decoding weather products and planning a route.

use thiserror::Error;

/// Why a GRIB2 message could not be decoded.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum Grib2Error {
    /// The bytes do not start with a GRIB indicator section.
    #[error("not a GRIB message at byte {offset}")]
    NotGrib {
        /// Byte offset of the expected indicator.
        offset: usize,
    },
    /// The message ended before a declared field.
    #[error("GRIB message truncated: needed byte {needed} of {available}")]
    Truncated {
        /// First byte that was not available.
        needed: usize,
        /// Bytes available.
        available: usize,
    },
    /// The edition number is not 2.
    #[error("unsupported GRIB edition {0}")]
    UnsupportedEdition(u8),
    /// The grid, product or packing template is not one this decoder reads.
    #[error("unsupported GRIB {section} template {template}")]
    UnsupportedTemplate {
        /// Section holding the template (`grid`, `product`, `packing`, `scan mode`, `bitmap`).
        section: &'static str,
        /// Template or flag value found.
        template: u16,
    },
    /// The grid and data sections disagree on the number of points.
    #[error("grid has {grid} points but the data section packs {packed}")]
    PointCount {
        /// Points in the grid definition.
        grid: usize,
        /// Points in the data representation.
        packed: usize,
    },
    /// A header value is outside its physical range.
    #[error("invalid GRIB {0}")]
    InvalidValue(&'static str),
}

/// Why a winds-aloft forecast could not be built.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AloftError {
    /// The GRIB2 bytes could not be decoded.
    #[error("winds aloft forecast: {0}")]
    Grib(#[from] Grib2Error),
    /// No pressure level carried height, temperature and both wind components.
    #[error("the forecast holds no complete wind level")]
    NoWindLevels,
    /// Fields of one forecast disagree on grid or valid time.
    #[error("the forecast mixes grids or valid times")]
    MixedFields,
}

/// Why received weather could not be used.
#[derive(Debug, Error)]
pub enum IngestError {
    /// Winds aloft.
    #[error(transparent)]
    Aloft(#[from] AloftError),
    /// Station reports or forecasts.
    #[error(transparent)]
    Terminal(#[from] TerminalError),
}

/// Why a nav log could not be computed.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum NavLogError {
    /// Fewer than two distinct route points.
    #[error("a nav log needs at least two route points")]
    RouteTooShort,
    /// An aircraft performance figure is missing or not physical.
    #[error("aircraft performance: {0} is not usable")]
    Performance(&'static str),
    /// The wind exceeds what the aircraft can make headway against.
    #[error("no headway near {near}: {wind_kt:.0} kt of wind against {tas_kt:.0} kt true airspeed")]
    NoHeadway {
        /// Route point the leg flies towards.
        near: String,
        /// Wind speed in knots.
        wind_kt: f64,
        /// True airspeed in knots.
        tas_kt: f64,
    },
}

/// Why a terminal weather product could not be read.
#[derive(Debug, Error)]
pub enum TerminalError {
    /// The JSON does not have the published shape.
    #[error("{product} JSON: {source}")]
    Json {
        /// Product name (`METAR`, `TAF`).
        product: &'static str,
        /// Parser failure.
        #[source]
        source: serde_json::Error,
    },
}
