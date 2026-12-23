//! Mission cabin of the WP-3D (`FS 295..1117`): vinyl-hung lining and panelled deck, ceiling
//! fittings, window surrounds and the port entry door, the scientific workstations, the
//! starboard dropsonde station, crew seats, and the aft stowage and galley.

mod apertures;
mod ceiling;
mod deck;
mod dropsonde_station;
mod lettering;
mod liner;
mod materials;
mod racks;
mod seats;
mod stowage;
#[cfg(test)]
mod tests;
mod workstations;

use crate::mesh::Wp3dMeshPrim;
use seats::SeatPlace;

const fn seat(fs: f32, bl: f32, yaw_deg: f32, vest: bool, arms_up: bool) -> SeatPlace {
    SeatPlace {
        at: [fs, bl],
        yaw_deg,
        vest,
        arms_up,
    }
}

/// Crew seats: one behind each rack and one at each observer window.
const SEATS: [SeatPlace; 10] = [
    seat(350.0, -36.0, -10.0, true, false),
    seat(348.0, 37.0, 48.0, false, true),
    seat(434.0, -36.0, 4.0, false, false),
    seat(494.0, 37.0, 30.0, true, true),
    seat(510.0, -36.0, -16.0, true, true),
    seat(579.0, 36.0, 6.0, false, true),
    seat(636.0, -36.0, -8.0, false, false),
    seat(740.0, -37.0, -14.0, false, true),
    seat(765.0, 40.0, -110.0, true, true),
    seat(894.0, -37.0, -58.0, false, true),
];

/// Builds all mission-cabin interior mesh prims.
pub(crate) fn mission_cabin_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(96);
    prims.extend(liner::liner_prims());
    prims.extend(deck::deck_prims());
    prims.extend(ceiling::ceiling_prims());
    prims.extend(apertures::aperture_prims());
    prims.extend(workstations::workstation_prims());
    prims.extend(dropsonde_station::dropsonde_station_prims());
    prims.extend(seats::seat_prims(&SEATS));
    prims.extend(stowage::stowage_prims());
    prims
}
