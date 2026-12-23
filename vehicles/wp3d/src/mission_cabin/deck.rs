//! Mission-cabin deck (`cabin_03`, `cabin_07`): worn brown honeycomb panels screwed down along
//! their joints, with flush slotted seat tracks.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::cabin_contract::FLOOR_SEAT_TRACK_BL_IN;
use crate::drawing::station_to_m;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::liner::{CABIN_END_FS, CABIN_START_FS, floor_wl, track_strip};
use super::materials::{DECK_BROWN, JOINT_SHADOW, TRACK_ALUMINUM, wall_half_width_in};

/// Length of one deck panel, inches.
const PANEL_IN: f32 = 48.0;
/// Longitudinal joints between deck panels, buttock lines.
const JOINT_BL_IN: [f32; 4] = [-31.0, -9.0, 9.0, 31.0];

/// Builds the deck, its joints and fasteners, and the seat tracks.
pub(super) fn deck_prims() -> Vec<Wp3dMeshPrim> {
    let mut deck = MeshBuilder::new();
    let mut joints = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut fs = CABIN_START_FS;
    while fs < CABIN_END_FS - 0.1 {
        let next = (fs + PANEL_IN).min(CABIN_END_FS);
        lay_panel(&mut deck, [fs, next]);
        joint_across(&mut joints, &mut metal, next);
        fs = next;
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
    [
        ("Floor/NonSkidDeck", DECK_BROWN, deck),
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

/// One deck panel, meshed in cells of about four inches to carry contact shading.
fn lay_panel(deck: &mut MeshBuilder, [from, to]: [f32; 2]) {
    const ACROSS: u32 = 30;
    let along = ((to - from) / 4.0).ceil().max(1.0) as u32;
    let at = |i: u32, j: u32| {
        let fs = from + (to - from) * i as f32 / along as f32;
        let side = 2.0 * j as f32 / ACROSS as f32 - 1.0;
        station_to_m(fs, side * deck_half_in(fs), floor_wl(fs))
    };
    let rows: Vec<Vec<u32>> = (0..=along)
        .map(|i| {
            (0..=ACROSS)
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
        at(0, ACROSS) - drop,
        at(along, ACROSS) - drop,
        at(along, 0) - drop,
    ];
    deck.polygon(&under, Vec3::NEG_Z);
}

/// Countersunk fastener head flush with the deck.
fn fastener(metal: &mut MeshBuilder, fs: f32, bl: f32) {
    if FLOOR_SEAT_TRACK_BL_IN.iter().any(|t| (t - bl).abs() < 1.1) {
        return;
    }
    let rim: Vec<Vec3> = (0..8)
        .map(|k| {
            let (s, c) = (TAU * k as f32 / 8.0).sin_cos();
            station_to_m(fs + 0.24 * c, bl + 0.24 * s, floor_wl(fs) + 0.045)
        })
        .collect();
    metal.polygon(&rim, Vec3::Z);
}

fn joint_across(joints: &mut MeshBuilder, metal: &mut MeshBuilder, fs: f32) {
    if fs > CABIN_END_FS - 4.0 {
        return;
    }
    let half = deck_half_in(fs) - 1.5;
    let at = |dx: f32, side: f32| station_to_m(fs + dx, side * half, floor_wl(fs) + 0.03);
    joints.polygon(
        &[
            at(-0.05, -1.0),
            at(-0.05, 1.0),
            at(0.05, 1.0),
            at(0.05, -1.0),
        ],
        Vec3::Z,
    );
    let count = (half / 5.0) as i32;
    for i in -count..=count {
        for dx in [-1.1_f32, 1.1] {
            fastener(metal, fs + dx, i as f32 * 5.0 + 2.0);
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
