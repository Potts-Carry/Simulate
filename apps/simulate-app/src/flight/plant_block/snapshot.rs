//! What a rewind of the free-flight plant puts back.

use sim_avionics_bay::ServoDemand;
#[cfg(test)]
use sim_core::{Block, IcingBlock, IcingConfig, TurbulenceBlock, TurbulenceConfig};
use sim_core::{IcingSnapshot, TickSpan, TurbulenceSnapshot};
use sim_geo::UtcTime;

use super::{conventional, fitted};
use crate::vehicles::PlantSnapshot;

/// Bit-exact snapshot of [`PlantBlock`](super::PlantBlock) across plant dynamics, turbulence, icing, and weather UTC.
#[derive(Debug, Clone)]
pub struct PlantBlockSnapshot {
    pub(super) plant: PlantSnapshot,
    pub(super) turbulence: Option<TurbulenceSnapshot>,
    pub(super) icing: IcingSnapshot,
    pub(super) utc: UtcTime,
    /// What installed avionics have asked of the servos, not yet done.
    pub(super) servos: Option<(ServoDemand, TickSpan)>,
    /// The aircraft's systems, in one that has them.
    pub(super) systems: Option<fitted::SavedSystems>,
    /// The conventional engine instruments, in an aircraft that has them.
    pub(super) bank: Option<Box<conventional::Installation>>,
}

impl PlantBlockSnapshot {
    /// Wraps a bare [`PlantSnapshot`] for snapshot-mismatch testing.
    #[cfg(test)]
    pub(crate) fn from_plant(plant: PlantSnapshot) -> Self {
        Self {
            plant,
            turbulence: TurbulenceBlock::new(TurbulenceConfig::default())
                .ok()
                .map(|b| b.snapshot()),
            icing: IcingBlock::new(IcingConfig::default()).snapshot(),
            utc: UtcTime::from_unix_seconds(0.0),
            servos: None,
            systems: None,
            bank: None,
        }
    }
}
