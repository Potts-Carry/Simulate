//! What a pilot keeps on the device for use without a connection.
//!
//! The pilot chooses products and areas, never files. An area is a named part of the world, the
//! surroundings of a place, or the corridor of a planned route. [`plan_offline`] turns that choice
//! and the published lists into the files to have, so that every app answers alike.

mod named;
mod outline;
mod plan;
mod reach;
mod terrain_cut;

pub use named::{NamedArea, find_areas, named_area};
pub use outline::{Line, Outline};
pub use plan::{
    AreaChoice, AreaReport, KeptFile, OfflineChoice, OfflinePlan, Place, Product, ProductReport,
    PublishedFile, plan_offline,
};
pub use reach::{AreaBox, Reach};
pub use terrain_cut::{ArchiveIndex, ArchiveRead, TerrainCut, cut_terrain};

/// Width of the corridor on each side of a planned route, nautical miles.
pub const ROUTE_SIDE_NM: f64 = 25.0;

/// Radius kept around each airport of a planned route, alternates included, nautical miles.
pub const ROUTE_AIRPORT_NM: f64 = 50.0;

#[cfg(test)]
mod tests;
