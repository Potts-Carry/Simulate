//! Raised-bar treadplate on the floor between the pedestal and the engineer's seat
//! (`cockpit_01`). Its edges were cast from that photograph onto the deck; the pitch of the bars
//! is estimated.

use std::f32::consts::FRAC_PI_4;

use glam::Vec3;

use crate::cabin_contract::FLIGHT_DECK_FLOOR_WL_IN;
use crate::drawing::{INCH_M, station_to_m};
use crate::mesh::MeshBuilder;

/// Forward and aft edges, fuselage stations in inches.
const FS_IN: [f32; 2] = [223.4, 237.6];
/// Port edge, the seam between the two plates, and starboard edge, buttlines in inches.
const BL_IN: [f32; 3] = [-18.6, 2.4, 18.6];
/// Distance between neighbouring bars, inches.
const PITCH_IN: f32 = 0.95;
/// Top of the plate above the deck, inches.
const PLATE_IN: f32 = 0.10;

/// Two plates with bars leaning alternately to port and to starboard.
pub(super) fn build() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let [fore, aft] = FS_IN;
    let top = FLIGHT_DECK_FLOOR_WL_IN + PLATE_IN;
    let [port, seam, starboard] = BL_IN;
    for [from, to] in [[port, seam - 0.05], [seam + 0.05, starboard]] {
        mesh.cuboid(
            station_to_m(aft, from, FLIGHT_DECK_FLOOR_WL_IN - 0.05),
            station_to_m(fore, to, top),
        );
        let (columns, rows) = ((to - from) / PITCH_IN, (aft - fore) / PITCH_IN);
        for column in 0..columns as u32 {
            for row in 0..rows as u32 {
                let lean = if (column + row) % 2 == 0 {
                    FRAC_PI_4
                } else {
                    -FRAC_PI_4
                };
                let (sin, cos) = lean.sin_cos();
                let bl = from + PITCH_IN * (column as f32 + 0.5);
                let fs = fore + PITCH_IN * (row as f32 + 0.5);
                mesh.slab(
                    station_to_m(fs, bl, top + 0.01),
                    Vec3::new(cos, sin, 0.0) * (0.40 * INCH_M),
                    Vec3::new(-sin, cos, 0.0) * (0.075 * INCH_M),
                    Vec3::Z * (0.035 * INCH_M),
                );
            }
        }
    }
    mesh
}
