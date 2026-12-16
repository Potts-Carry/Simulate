//! Upper gondola skin with the cockpit cut out under the canopy, and the sill rail
//! along the edge of the opening.
//!
//! Without the opening the dorsal skin runs straight across the cockpit at sill
//! height and the seated pilot looks down onto olive drab instead of the panel.

use std::f32::consts::PI;

use glam::Vec3;

use crate::drawing::{
    HATCH_AFT_FRAME_FS_IN, WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y,
};
use crate::gondola::{
    GONDOLA_SECTIONS, GondolaSection, REAR_RIM_END_FS_IN, gondola_point, opening_edge_theta,
    section_y,
};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{COCKPIT_GREEN, OLIVE_DRAB};

const ARC_STEPS: usize = 20;
const UPPER_HALF_ARC: f32 = 0.54 * PI;
/// Width of the sill rail inboard of the opening's edge.
const SILL_RAIL_M: f32 = 0.025;

fn arc(y: f32, from: f32, to: f32) -> Vec<Vec3> {
    (0..=ARC_STEPS)
        .map(|i| gondola_point(y, from + (to - from) * i as f32 / ARC_STEPS as f32))
        .collect()
}

fn sections(keep: impl Fn(&GondolaSection) -> bool) -> Vec<f32> {
    GONDOLA_SECTIONS
        .iter()
        .filter(|s| keep(s))
        .map(section_y)
        .collect()
}

// Join both half-rings at the tip of the opening. Matching the
// number of samples only over the entire closed arch leaves every
// other vertex of the cut on an unsplit edge of the closed sheet.
fn closed_ring(y: f32) -> Vec<Vec3> {
    let mut ring = arc(y, 0., -UPPER_HALF_ARC);
    ring.reverse();
    ring.extend(arc(y, 0., UPPER_HALF_ARC).into_iter().skip(1));
    ring
}

// The three sheets keep their independent texture charts, but the
// skin is continuous across the two cut-out stations.
fn fair_joins(skin: &mut P38MeshPrim) {
    for station in [WINDSCREEN_BASE_FS_IN, REAR_RIM_END_FS_IN] {
        let y = fs_to_y(station);
        let mut normals = std::collections::BTreeMap::<_, Vec3>::new();
        let key = |p: [f32; 3]| p.map(|v| if v == 0. { 0 } else { v.to_bits() });
        for v in &skin.vertices {
            if (Vec3::from(v.position).y - y).abs() < 1e-6 {
                *normals.entry(key(v.position)).or_default() += Vec3::from(v.normal);
            }
        }
        for v in &mut skin.vertices {
            if let Some(n) = normals.get(&key(v.position)) {
                v.normal = n.normalize_or(Vec3::Z).to_array();
            }
        }
    }
}

/// Upper olive skin: closed ahead of the windscreen and behind the canopy, a strip
/// either side of the cockpit up to the canopy sill, and the sill rails.
pub(crate) fn upper_gondola_skin(prims: &mut Vec<P38MeshPrim>) {
    let fwd: Vec<Vec<Vec3>> = sections(|s| s.fs_in <= WINDSCREEN_BASE_FS_IN)
        .into_iter()
        .map(closed_ring)
        .collect();
    let aft: Vec<Vec<Vec3>> = sections(|s| s.fs_in >= REAR_RIM_END_FS_IN)
        .into_iter()
        .map(closed_ring)
        .collect();
    let cockpit = sections(|s| (WINDSCREEN_BASE_FS_IN..=REAR_RIM_END_FS_IN).contains(&s.fs_in));
    let mid_y = fs_to_y(0.5 * (WINDSCREEN_BASE_FS_IN + REAR_RIM_END_FS_IN));
    let mut skin = MeshBuilder::new();
    skin.loft_open(&fwd, Inside::Axis);
    skin.loft_open(&aft, Inside::Axis);
    let mut sills = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let mut strip = Vec::with_capacity(cockpit.len());
        let mut front = Vec::new();
        let mut aft = Vec::new();
        for &y in &cockpit {
            let edge = opening_edge_theta(y);
            strip.push(arc(y, side * edge, side * UPPER_HALF_ARC));
            let lip = gondola_point(y, side * edge);
            let width = if y >= fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN)
                && y <= fs_to_y(crate::gondola::POST_FOOT)
            {
                crate::canopy_frames::quarter_rail_width(side, y)
            } else {
                SILL_RAIL_M
            };
            let inboard = (lip.x.abs() - width).max(0.0);
            // The side lights pass through the opening between these
            // two trims. Twin flanges along it leave a running slot.
            let row = vec![lip, Vec3::new(side * inboard, y, lip.z)];
            if y >= fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN) {
                front.push(row);
            } else if y <= fs_to_y(HATCH_AFT_FRAME_FS_IN) {
                aft.push(row);
            }
        }
        // A longitudinal reference point far from the steep return can
        // flip the last few faces. The centre of each local section
        // stays inside the convex arc.
        skin.loft_open(&strip, Inside::Axis);
        for rail in [front, aft] {
            sills.loft_open(&rail, Inside::Point(Vec3::new(0.0, mid_y, 0.2)));
        }
    }
    let mut upper = fixed(
        "/P38g/Gondola/UpperOlive",
        P38PartRole::CabinExterior,
        OLIVE_DRAB,
        skin,
    );
    fair_joins(&mut upper);
    prims.push(upper);
    let mut rails = fixed(
        "/P38g/Gondola/CockpitSillRails",
        P38PartRole::CabinExterior,
        COCKPIT_GREEN,
        sills,
    );
    rails.double_sided = true;
    prims.push(rails);
}

#[cfg(test)]
mod tests;
