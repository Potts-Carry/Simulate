//! Why a set could not listen.

/// A radio path that could not be worked out.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TransponderError {
    /// The world between a ground radar and the aircraft could not be read.
    #[error("no signal path from the radar at {ident}")]
    Radar {
        /// The airport the radar stands at.
        ident: String,
        /// The underlying failure.
        #[source]
        source: sim_rf::RfError,
    },
    /// The world between another aircraft and this one could not be read.
    #[error("no signal path from the aircraft with address {address:06X}")]
    Broadcast {
        /// The address the other aircraft sends.
        address: u32,
        /// The underlying failure.
        #[source]
        source: sim_rf::RfError,
    },
}
