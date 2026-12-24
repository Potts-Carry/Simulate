//! Why a radar could not be built or could not paint.

/// A radar that cannot be built, or a radial that cannot be traced.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RadarError {
    /// A figure of the set is unusable, or the world in its beam cannot be
    /// read.
    #[error("radar: {0}")]
    Rf(#[from] sim_rf::RfError),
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
}
