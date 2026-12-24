//! Why a receiver could not listen.

/// A receiver that could not work out what it hears.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NavaidError {
    /// The world between a station and the aircraft could not be read.
    #[error("no signal path from {ident} on {khz} kHz")]
    Path {
        /// The station's identifier.
        ident: String,
        /// Its frequency, or that of the VHF channel paired with it.
        khz: u32,
        /// The underlying failure.
        #[source]
        source: sim_rf::RfError,
    },
}
