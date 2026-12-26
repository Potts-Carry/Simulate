//! Seams, snap studs, and hanging tapes of the vinyl blankets (`cabin_07`, `cabin_08`): each
//! shoulder blanket is a separate length with a doubled edge, held by studs along its hem and
//! along the ceiling, and the ceiling panels are stitched across at every batten.
//!
//! Stud pitch is measured by eye in `cabin_08` against the diffuser frames (+/-1 in).

use glam::Vec3;

use crate::cabin_contract::PORT_ENTRY_DOOR_FS_IN;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};

use super::folds::{duct_ties, shoulder_sag_in};
use super::liner::{
    CABIN_END_FS, CABIN_START_FS, CEILING_HALF_IN, CEILING_WL, DUCTS, WALL_IN, ceiling_wl, hem_wl,
};
use super::materials::{
    SHADE_CANVAS, TRACK_ALUMINUM, inches, inner_wall_normal, wall_half_width_in, wall_point,
};
use crate::drawing::station_to_m;
use crate::upholstery::drape_m;

/// Stitching, a little darker than the vinyl it draws in.
const THREAD_TAN: Wp3dMaterial = mat([0.44, 0.395, 0.31], 0.0, 0.85);
/// Length of one shoulder blanket.
const BLANKET_IN: f32 = 57.0;
/// Pitch of the snap studs along the hem.
const STUD_IN: f32 = 6.3;

/// Builds the seams and studs.
pub(super) fn seam_prims() -> Vec<Wp3dMeshPrim> {
    let mut thread = MeshBuilder::new();
    let mut edge = MeshBuilder::new();
    let mut studs = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let count = ((CABIN_END_FS - CABIN_START_FS) / BLANKET_IN) as u32;
        for k in 0..=count {
            let fs = 302.0 - 13.1 * side + BLANKET_IN * k as f32;
            if clear_of_door(fs, side) {
                shoulder_seam(&mut edge, &mut thread, fs, side);
            }
        }
        stud_row(&mut studs, side);
        long_seam(&mut thread, side);
    }
    for (span, at, half) in DUCTS {
        duct_ties(&mut edge, span, at, half);
    }
    let bays = ((CABIN_END_FS - 300.0) / 24.0) as u32;
    for k in 1..=bays {
        ceiling_seam(&mut thread, 300.0 + 24.0 * k as f32);
    }
    [
        ("SeamThread", THREAD_TAN, thread),
        ("SeamEdges", SHADE_CANVAS, edge),
        ("SnapStuds", TRACK_ALUMINUM, studs),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        fixed(
            &format!("/Wp3d/MissionCabin/Liner/{name}"),
            Wp3dPartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

/// Whether `fs` lies in the lining and away from the port entry doorway.
fn clear_of_door(fs: f32, side: f32) -> bool {
    let (fore, aft) = PORT_ENTRY_DOOR_FS_IN;
    fs > CABIN_START_FS + 1.0
        && fs < CABIN_END_FS - 1.0
        && (side > 0.0 || fs < fore - 2.0 || fs > aft + 2.0)
}

/// Point of the shoulder blanket at height fraction `t`, `lift` inches off it.
fn on_shoulder(fs: f32, t: f32, side: f32, lift: f32) -> Vec3 {
    let wl = hem_wl(side) + (CEILING_WL + 0.6 - hem_wl(side)) * t;
    // The blanket's own drape, and a little for the flats between its mesh points.
    let drape = drape_m(fs * 0.0254, wl * 0.0254, 0.72) / 0.0254;
    let inset = WALL_IN + shoulder_sag_in(fs, t, side) + drape + 0.20 + lift;
    wall_point(fs, wl, side, inset)
}

/// Doubled edge where two blankets meet, with a line of stitching either side.
fn shoulder_seam(edge: &mut MeshBuilder, thread: &mut MeshBuilder, fs: f32, side: f32) {
    let line = |offset: f32, lift: f32| -> Vec<Vec3> {
        (0..=14)
            .map(|i| on_shoulder(fs + offset, i as f32 / 14.0, side, lift))
            .collect()
    };
    edge.conduit(&line(0.0, 0.04), inches(0.20), 6);
    for offset in [-0.9_f32, 0.9] {
        thread.conduit(&line(offset, 0.02), inches(0.05), 3);
    }
}

/// Lengthwise joint half-way up the shoulder blankets, between their cross seams
/// (`csl_2004_at_work_looking_forward`); its height is an estimate.
fn long_seam(thread: &mut MeshBuilder, side: f32) {
    let steps = ((CABIN_END_FS - CABIN_START_FS) / 3.0) as u32;
    let mut run: Vec<Vec3> = Vec::new();
    for k in 1..steps {
        let fs = CABIN_START_FS + 3.0 * k as f32;
        if clear_of_door(fs, side) {
            run.push(on_shoulder(fs, 0.52, side, 0.02));
        } else if !run.is_empty() {
            thread.conduit(&run, inches(0.045), 3);
            run.clear();
        }
    }
    if run.len() > 1 {
        thread.conduit(&run, inches(0.045), 3);
    }
}

/// Snap studs along the hem of the shoulder blankets.
fn stud_row(studs: &mut MeshBuilder, side: f32) {
    let count = ((CABIN_END_FS - CABIN_START_FS) / STUD_IN) as u32;
    for k in 1..count {
        let fs = CABIN_START_FS + STUD_IN * k as f32;
        if clear_of_door(fs, side) {
            let n = inner_wall_normal(fs, hem_wl(side), side);
            let base = on_shoulder(fs, 0.07, side, 0.0);
            studs.tube(base, base + n * 0.003, 0.0055, 0.0038, 7);
        }
    }
}

/// Pair of stitch lines across a ceiling panel at batten `fs`.
fn ceiling_seam(thread: &mut MeshBuilder, fs: f32) {
    for offset in [-0.6_f32, 0.6] {
        let line: Vec<Vec3> = (0..=24)
            .map(|i| {
                let y = CEILING_HALF_IN * (i as f32 / 12.0 - 1.0) * 0.97;
                let at = fs + offset;
                let half = wall_half_width_in(at, CEILING_WL + 0.6, WALL_IN - 1.2);
                station_to_m(at, y * half / CEILING_HALF_IN, ceiling_wl(at, y) - 0.10)
            })
            .collect();
        thread.conduit(&line, inches(0.05), 3);
    }
}
