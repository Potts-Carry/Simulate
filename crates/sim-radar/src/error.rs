//! Why a radar could not be built or could not paint.

/// A radar that cannot be built, or a radial that cannot be traced.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RadarError {
    /// A figure in a [`crate::RadarSpec`] is outside what the model covers.
    #[error("radar spec: {field} = {value} is unusable: {requirement}")]
    InvalidSpec {
        /// The figure refused.
        field: &'static str,
        /// Its value.
        value: f64,
        /// What it has to satisfy.
        requirement: &'static str,
    },
    /// A platform state holds a number that is not finite.
    #[error("radar platform: {field} is not finite")]
    NonFinitePlatform {
        /// The figure refused.
        field: &'static str,
    },
    /// A scope picture of this size cannot be drawn.
    #[error("radar scope of {size_px} pixels is outside {min_px} to {max_px}")]
    InvalidScreen {
        /// Side requested, pixels.
        size_px: u32,
        /// Smallest side drawn.
        min_px: u32,
        /// Largest side drawn.
        max_px: u32,
    },
    /// The air at a point in the beam could not be sampled.
    #[error("no air state in the beam at {range_m:.0} m, height {height_m:.0} m")]
    Air {
        /// Slant range of the gate.
        range_m: f64,
        /// Height of the sample.
        height_m: f64,
        /// The underlying atmosphere failure.
        #[source]
        source: sim_atmosphere::AtmosphereError,
    },
    /// The ground under the beam could not be read.
    #[error("no ground state under the beam at {range_m:.0} m")]
    Surface {
        /// Slant range of the gate.
        range_m: f64,
        /// The underlying scenery failure.
        #[source]
        source: sim_scenery::SceneryError,
    },
}
