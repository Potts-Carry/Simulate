//! Why a set could not be built or could not look at the world.

/// A set that cannot be built, or a world that cannot be read.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RfError {
    /// A figure of a set is outside what the model covers.
    #[error("{field} = {value} is unusable: {requirement}")]
    InvalidFigure {
        /// The figure refused.
        field: &'static str,
        /// Its value.
        value: f64,
        /// What it has to satisfy.
        requirement: &'static str,
    },
    /// The air at a point in the beam could not be sampled.
    #[error("no air state in the beam at {range_m:.0} m, height {height_m:.0} m")]
    Air {
        /// Slant range of the point.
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
        /// Slant range of the point.
        range_m: f64,
        /// The underlying scenery failure.
        #[source]
        source: sim_scenery::SceneryError,
    },
    /// The loss over a path could not be worked out.
    #[error("no loss for a path {length_m:.0} m long")]
    Path {
        /// Length over the ground.
        length_m: f64,
        /// The underlying propagation failure.
        #[source]
        source: world_propagation::PropagationError,
    },
}

impl RfError {
    /// Refuses the figure `field` unless `holds`, saying what it has to
    /// satisfy.
    pub fn unless(
        holds: bool,
        field: &'static str,
        value: f64,
        requirement: &'static str,
    ) -> Result<(), Self> {
        if holds {
            return Ok(());
        }
        Err(Self::InvalidFigure {
            field,
            value,
            requirement,
        })
    }
}
