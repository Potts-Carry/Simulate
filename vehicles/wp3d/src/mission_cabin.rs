//! Mission cabin of the WP-3D (`FS 295..1117`): vinyl-hung lining and panelled deck, ceiling
//! fittings, window surrounds and the port entry door, the scientific workstations, the
//! starboard dropsonde station, crew seats, and the aft stowage and galley.

mod aft_cabin;
mod apertures;
mod blanket_seams;
mod ceiling;
mod deck;
mod dropsonde_station;
mod floor_plan;
mod folds;
mod galley_goods;
mod lettering;
mod liner;
mod load_centre;
mod loose_gear;
mod materials;
mod racks;
mod seats;
mod stowage;
#[cfg(test)]
mod tests;
mod workstations;

use crate::mesh::Wp3dMeshPrim;

/// Builds all mission-cabin interior mesh prims.
pub(crate) fn mission_cabin_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(160);
    prims.extend(liner::liner_prims());
    prims.extend(blanket_seams::seam_prims());
    prims.extend(deck::deck_prims());
    prims.extend(ceiling::ceiling_prims());
    prims.extend(apertures::aperture_prims());
    prims.extend(workstations::workstation_prims());
    prims.extend(dropsonde_station::dropsonde_station_prims());
    prims.extend(seats::seat_prims(&floor_plan::SEATS));
    prims.extend(stowage::stowage_prims());
    prims.extend(load_centre::load_centre_prims());
    prims.extend(aft_cabin::aft_cabin_prims());
    prims.extend(loose_gear::loose_gear_prims());
    prims
}
