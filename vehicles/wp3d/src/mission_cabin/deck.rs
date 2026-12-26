//! Mission-cabin deck (`cabin_03`, `cabin_07`): worn brown honeycomb panels screwed down along
//! their joints, with flush slotted seat tracks. The photographs show short panels whose cross
//! joints do not line up from one lane to the next, pale fastener heads, and square tie-down
//! fittings; where each joint and fitting lies is an estimate.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::cabin_contract::FLOOR_SEAT_TRACK_BL_IN;
use crate::drawing::station_to_m;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::liner::{CABIN_END_FS, CABIN_START_FS, floor_wl, track_strip};
use super::materials::{
    DECK_BROWN, DECK_DIRTY, DECK_WORN, JOINT_SHADOW, TRACK_ALUMINUM, inches, wall_half_width_in,
};

/// Length of one deck panel, inches.
const PANEL_IN: f32 = 48.0;
/// Longitudinal joints between deck panels, buttock lines.
const JOINT_BL_IN: [f32; 4] = [-31.0, -9.0, 9.0, 31.0];
/// Lanes between those joints `[port, starboard]` and the shift of their cross joints, inches.
const LANES: [([f32; 2], f32); 5] = [
    ([-70.0, -31.0], 19.0),
    ([-31.0, -9.0], 34.0),
    ([-9.0, 9.0], 6.0),
    ([9.0, 31.0], 27.0),
    ([31.0, 70.0], 41.0),
];

/// Builds the deck, its joints and fasteners, and the seat tracks.
pub(super) fn deck_prims() -> Vec<Wp3dMeshPrim> {
    let mut plates: [MeshBuilder; 3] = Default::default();
    let mut joints = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    for (n, (lane, shift)) in LANES.into_iter().enumerate() {
        let mut from = CABIN_START_FS;
        let mut to = CABIN_START_FS + shift;
        let mut k = 0_usize;
        while from < CABIN_END_FS - 0.1 {
            // The aisle is walked pale; elsewhere a few plates are newer or dirtier.
            let shade = match (n, (5 * k + 3 * n) % 7) {
                (2, 0..=4) | (_, 2) => 1,
                (_, 5) => 2,
                _ => 0,
            };
            if let Some(mesh) = plates.get_mut(shade) {
                lay_plate(mesh, [from, to.min(CABIN_END_FS)], lane);
            }
            from = to;
            to += PANEL_IN;
            k = k.wrapping_add(1);
        }
    }
    for (fs, bl, long) in [(806.0_f32, -21.0_f32, 14.0_f32), (712.0, 6.0, 9.0)] {
        loose_rail(&mut metal, fs, bl, long);
    }
    for (lane, shift) in LANES {
        let mut fs = CABIN_START_FS + shift;
        while fs < 1040.0 {
            joint_across(&mut joints, &mut metal, fs, lane);
            fs += PANEL_IN;
        }
    }
    for fs in [446.0_f32, 662.0, 712.0, 822.0, 905.0] {
        for bl in [-19.0_f32, 21.0] {
            tie_down(&mut joints, &mut metal, fs, bl);
        }
    }
    for bl in JOINT_BL_IN {
        joint_along(&mut joints, &mut metal, bl);
    }
    for bl in FLOOR_SEAT_TRACK_BL_IN {
        let aft = if bl.abs() > 30.0 { 985.0 } else { 1060.0 };
        track_strip(&mut metal, &mut joints, [298.0, aft], |fs| {
            (bl, floor_wl(fs))
        });
    }
    let [base, worn, dark] = plates;
    [
        ("Floor/NonSkidDeck", DECK_BROWN, base),
        ("Floor/WornPlates", DECK_WORN, worn),
        ("Floor/DirtyPlates", DECK_DIRTY, dark),
        ("Floor/PanelJoints", JOINT_SHADOW, joints),
        ("Floor/SeatTracks", TRACK_ALUMINUM, metal),
    ]
    .into_iter()
    .map(|(sub, mat, mesh)| {
        fixed(
            &format!("/Wp3d/MissionCabin/{sub}"),
            Wp3dPartRole::CabinInterior,
            mat,
            mesh,
        )
    })
    .collect()
}

/// Half-width of the deck at `fs`, inches.
fn deck_half_in(fs: f32) -> f32 {
    wall_half_width_in(fs, floor_wl(fs), 3.1).max(6.0)
}

/// One deck plate of a lane, meshed in cells of about four inches to carry contact shading.
fn lay_plate(deck: &mut MeshBuilder, [from, to]: [f32; 2], lane: [f32; 2]) {
    let [port, starboard] = lane;
    let along = ((to - from) / 4.0).ceil().max(1.0) as u32;
    let across = ((starboard - port) / 4.0).ceil().max(1.0) as u32;
    let at = |i: u32, j: u32| {
        let fs = from + (to - from) * i as f32 / along as f32;
        let half = deck_half_in(fs);
        let [a, b] = lane.map(|bl| bl.clamp(-half, half));
        station_to_m(fs, a + (b - a) * j as f32 / across as f32, floor_wl(fs))
    };
    let rows: Vec<Vec<u32>> = (0..=along)
        .map(|i| {
            (0..=across)
                .map(|j| {
                    let p = at(i, j);
                    deck.push_vertex(p, Vec3::Z, p.truncate())
                })
                .collect()
        })
        .collect();
    for pair in rows.windows(2) {
        let [near, far] = pair else { continue };
        for (a, b) in near.windows(2).zip(far.windows(2)) {
            if let (&[a0, a1], &[b0, b1]) = (a, b) {
                let _ = deck.push_oriented([a0, b0, b1], Vec3::Z);
                let _ = deck.push_oriented([a0, b1, a1], Vec3::Z);
            }
        }
    }
    let drop = Vec3::Z * 0.023;
    let under = [
        at(0, 0) - drop,
        at(0, across) - drop,
        at(along, across) - drop,
        at(along, 0) - drop,
    ];
    deck.polygon(&under, Vec3::NEG_Z);
}

/// Spare length of channel rail lying across the deck (`cabin_03`, `cabin_07`), `long` inches
/// each way from `[fs, bl]`; its place is an estimate.
fn loose_rail(metal: &mut MeshBuilder, fs: f32, bl: f32, long: f32) {
    let c = station_to_m(fs, bl, floor_wl(fs) + 0.2);
    let along = Vec3::new(0.985, 0.17, 0.0);
    let side = Vec3::new(-0.17, 0.985, 0.0);
    metal.slab(
        c,
        along * inches(long),
        side * inches(1.0),
        Vec3::Z * inches(0.1),
    );
    for lip in [-0.9_f32, 0.9] {
        metal.slab(
            c + side * inches(lip) + Vec3::Z * inches(0.45),
            along * inches(long),
            side * inches(0.12),
            Vec3::Z * inches(0.45),
        );
    }
}

/// Countersunk fastener head flush with the deck.
fn fastener(metal: &mut MeshBuilder, fs: f32, bl: f32) {
    if FLOOR_SEAT_TRACK_BL_IN.iter().any(|t| (t - bl).abs() < 1.1) {
        return;
    }
    let rim: Vec<Vec3> = (0..8)
        .map(|k| {
            let (s, c) = (TAU * k as f32 / 8.0).sin_cos();
            station_to_m(fs + 0.32 * c, bl + 0.32 * s, floor_wl(fs) + 0.045)
        })
        .collect();
    metal.polygon(&rim, Vec3::Z);
}

/// Flat patch of the deck `[fs, bl]` with half sizes `[along, across]`, `lift` inches proud.
fn patch(mesh: &mut MeshBuilder, [fs, bl]: [f32; 2], half: [f32; 2], lift: f32) {
    let [along, across] = half;
    let at = |a: f32, b: f32| station_to_m(fs + a, bl + b, floor_wl(fs) + lift);
    mesh.polygon(
        &[
            at(-along, -across),
            at(-along, across),
            at(along, across),
            at(along, -across),
        ],
        Vec3::Z,
    );
}

/// Square tie-down fitting let into the deck.
fn tie_down(joints: &mut MeshBuilder, metal: &mut MeshBuilder, fs: f32, bl: f32) {
    patch(joints, [fs, bl], [1.35, 1.35], 0.03);
    patch(metal, [fs, bl], [1.2, 1.2], 0.045);
    patch(joints, [fs, bl], [0.5, 0.35], 0.06);
}

fn joint_across(joints: &mut MeshBuilder, metal: &mut MeshBuilder, fs: f32, lane: [f32; 2]) {
    let limit = deck_half_in(fs) - 1.5;
    let [port, starboard] = lane.map(|bl| bl.clamp(-limit, limit));
    let half = 0.5 * (starboard - port);
    if half < 3.0 {
        return;
    }
    let mid = 0.5 * (starboard + port);
    patch(joints, [fs, mid], [0.05, half], 0.03);
    let count = (half / 5.0) as i32;
    for i in -count..=count {
        for dx in [-1.1_f32, 1.1] {
            fastener(metal, fs + dx, mid + i as f32 * 5.0);
        }
    }
}

fn joint_along(joints: &mut MeshBuilder, metal: &mut MeshBuilder, bl: f32) {
    let (from, to) = (CABIN_START_FS + 1.0, 1040.0);
    let mut fs = from;
    while fs < to - 0.1 {
        let next = (fs + PANEL_IN).min(to);
        let at = |fs: f32, dx: f32| station_to_m(fs, bl + dx, floor_wl(fs) + 0.03);
        joints.polygon(
            &[at(fs, -0.05), at(fs, 0.05), at(next, 0.05), at(next, -0.05)],
            Vec3::Z,
        );
        for k in 0..6_u32 {
            for dx in [-1.1_f32, 1.1] {
                fastener(metal, fs + 4.0 + 8.0 * k as f32, bl + dx);
            }
        }
        fs = next;
    }
}
