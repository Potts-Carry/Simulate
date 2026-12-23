//! Mission-cabin lining as photographed (`cabin_03`, `cabin_04`, `cabin_07`, `cabin_08`): vinyl
//! blankets hung over the ceiling and shoulders, hard panels round the windows, a ledge with a
//! seat track along it, and a tan vinyl dado down to the deck.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3};

use crate::cabin_contract::{
    AFT_PRESSURE_BULKHEAD_FS_IN, CABIN_FLOOR_WL_IN, COCKPIT_AFT_BULKHEAD_FS_IN,
    PORT_ENTRY_DOOR_FS_IN,
};
use crate::drawing::station_to_m;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WindowAperture};
use crate::upholstery::{Opening, QuiltSpan, Section, cushion, padded_run, quilt};

use super::materials::{
    BLANKET_VINYL, CABINET_CREAM, DADO_TAN, JOINT_SHADOW, PANEL_SEAM, TRACK_ALUMINUM, WALL_PANEL,
    inches, inner_wall_normal, wall_half_width_in, wall_point,
};

/// Forward end of the cabin lining.
pub(super) const CABIN_START_FS: f32 = COCKPIT_AFT_BULKHEAD_FS_IN + 0.6;
/// Aft end of the cabin lining.
pub(super) const CABIN_END_FS: f32 = AFT_PRESSURE_BULKHEAD_FS_IN - 0.5;
/// Lining thickness inside the skin, inches.
const WALL_IN: f32 = 3.0;
/// Top of the sidewall ledge, estimated from `cabin_03` against the window sill (+/-3 in).
const LEDGE_WL: f32 = 145.0;
/// Bottom hem of the shoulder blankets, higher to starboard (`cabin_07`, `cabin_08`).
const fn hem_wl(side: f32) -> f32 {
    if side < 0.0 { 185.0 } else { 189.0 }
}
/// Height of the hung ceiling.
pub(super) const CEILING_WL: f32 = 205.0;
/// Head of the port entry doorway.
const DOOR_TOP_WL: f32 = 198.0;
/// Half-width of the ceiling lining in its own coordinates, inches.
const CEILING_HALF_IN: f32 = 34.0;

/// Builds the cabin lining and its padded ducts.
pub(super) fn liner_prims() -> Vec<Wp3dMeshPrim> {
    let mut blankets = MeshBuilder::new();
    let mut ducts = MeshBuilder::new();
    let mut panels = MeshBuilder::new();
    let mut dado = MeshBuilder::new();
    let mut ledge = MeshBuilder::new();
    let mut track = MeshBuilder::new();
    let mut joints = MeshBuilder::new();
    let mut slots = MeshBuilder::new();
    for (side, windows) in [(-1.0, PORT_CABIN_WINDOWS), (1.0, STARBOARD_CABIN_WINDOWS)] {
        hang_shoulder(&mut blankets, side);
        fix_wall_panels(&mut panels, side, windows);
        hang_dado(&mut dado, side);
        build_ledge(&mut ledge, &mut track, &mut slots, side);
        build_joints(&mut joints, &mut track, side, windows);
    }
    hang_ceiling(&mut blankets);
    build_padded_ducts(&mut ducts);
    [
        ("Liner/QuiltedBlankets", BLANKET_VINYL, blankets),
        ("Liner/PaddedDucts", BLANKET_VINYL, ducts),
        ("Liner/WallPanels", WALL_PANEL, panels),
        ("Liner/Dado", DADO_TAN, dado),
        ("Liner/Ledge", CABINET_CREAM, ledge),
        ("Liner/LedgeTrack", TRACK_ALUMINUM, track),
        ("Liner/PanelJoints", PANEL_SEAM, joints),
        ("Liner/TrackSlots", JOINT_SHADOW, slots),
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

/// Lengths of wall clear of the port entry doorway.
fn wall_spans(side: f32) -> Vec<[f32; 2]> {
    let (door_fore, door_aft) = PORT_ENTRY_DOOR_FS_IN;
    if side < 0.0 {
        vec![[CABIN_START_FS, door_fore], [door_aft, CABIN_END_FS]]
    } else {
        vec![[CABIN_START_FS, CABIN_END_FS]]
    }
}

/// Lengths of ledge: broken at the doorway, the port emergency exit, and the aft cabin fittings.
fn ledge_spans(side: f32) -> &'static [[f32; 2]] {
    if side < 0.0 {
        &[[298.0, 705.0], [731.0, 827.0], [859.0, 988.0]]
    } else {
        &[[298.0, 988.0]]
    }
}

/// Window cut-outs of one side, opened by `clearance` inches all round.
fn window_openings(windows: &[WindowAperture], clearance: f32) -> Vec<Opening> {
    windows
        .iter()
        .filter(|w| w.fs_in > CABIN_START_FS)
        .map(|w| Opening {
            centre: Vec2::new(w.fs_in, w.wl_in),
            half: Vec2::new(0.5 * w.width_in, 0.5 * w.height_in) + clearance,
            oval: w.oval,
        })
        .collect()
}

/// Slack of the shoulder blankets, inches inboard of the wall, at height fraction `t`: laced
/// along the ceiling, belling out above the hem, and held back at each frame.
fn shoulder_sag_in(fs: f32, t: f32, side: f32) -> f32 {
    let bay = (fs - 302.0) / 57.0 + 0.23 * side;
    let held = (PI * bay.fract().abs()).sin().max(0.0).powf(0.6);
    let bell = (PI * t.clamp(0.0, 1.0).powf(0.62)).sin().max(0.0);
    // Tension folds running down and away from each lacing point.
    let swing = 0.9 * (fs * 0.057).sin();
    let folds = ((fs * 0.46 + 4.2 * swing * t).sin() + 0.6 * (fs * 0.83 - 5.1 * t).sin()).abs();
    let creases = 1.15 * (folds - 0.8);
    0.5 + bell * (1.5 + 2.6 * held + creases)
}

fn hang_shoulder(mesh: &mut MeshBuilder, side: f32) {
    let spans: &[[f32; 3]] = if side < 0.0 {
        let (fore, aft) = PORT_ENTRY_DOOR_FS_IN;
        &[
            [CABIN_START_FS, fore, hem_wl(side)],
            [fore, aft, DOOR_TOP_WL],
            [aft, CABIN_END_FS, hem_wl(side)],
        ]
    } else {
        &[[CABIN_START_FS, CABIN_END_FS, hem_wl(side)]]
    };
    for &[from, to, hem] in spans {
        let span = QuiltSpan {
            from: Vec2::new(from, hem),
            to: Vec2::new(to, CEILING_WL + 0.6),
            step: 1.7,
            pitch_m: 0.72,
            relief: 1.0,
        };
        quilt(mesh, span, &[], |p| {
            let t = (p.y - hem_wl(side)) / (CEILING_WL + 0.6 - hem_wl(side));
            let inset = WALL_IN + shoulder_sag_in(p.x, t, side);
            (
                wall_point(p.x, p.y, side, inset),
                inner_wall_normal(p.x, p.y, side),
            )
        });
    }
    // Rolled hem and the lacing cord along the ceiling edge.
    for [from, to] in wall_spans(side) {
        let line = |wl: f32, t: f32, extra: f32| -> Vec<Vec3> {
            let steps = ((to - from) / 6.0).ceil().max(1.0) as u32;
            (0..=steps)
                .map(|i| {
                    let fs = from + (to - from) * i as f32 / steps as f32;
                    let inset = WALL_IN + shoulder_sag_in(fs, t, side) + extra;
                    wall_point(fs, wl, side, inset)
                })
                .collect()
        };
        mesh.conduit(&line(hem_wl(side), 0.0, 0.1), inches(0.42), 7);
        mesh.conduit(&line(CEILING_WL, 0.97, 0.3), inches(0.34), 6);
    }
}

/// Ceiling height at `(fs, bl)`: panels laced to battens every 24 inches, sagging between them.
fn ceiling_wl(fs: f32, bl: f32) -> f32 {
    let bay = ((fs - 300.0) / 24.0).fract().abs();
    let slack = (4.0 * bay * (1.0 - bay)).max(0.0).powf(0.6);
    let across = (1.0 - (bl / CEILING_HALF_IN).powi(2)).max(0.0);
    CEILING_WL + 0.6 - (0.35 + 0.65 * slack) * across
}

fn hang_ceiling(mesh: &mut MeshBuilder) {
    let span = QuiltSpan {
        from: Vec2::new(CABIN_START_FS, -CEILING_HALF_IN),
        to: Vec2::new(CABIN_END_FS, CEILING_HALF_IN),
        step: 1.9,
        pitch_m: 0.61,
        relief: 0.8,
    };
    quilt(mesh, span, &[], |p| {
        // The ceiling's edges tuck in behind the shoulder blankets.
        let edge = wall_half_width_in(p.x, CEILING_WL + 0.6, WALL_IN - 1.2);
        let bl = p.y * edge / CEILING_HALF_IN;
        (station_to_m(p.x, bl, ceiling_wl(p.x, p.y)), Vec3::NEG_Z)
    });
}

fn fix_wall_panels(mesh: &mut MeshBuilder, side: f32, windows: &[WindowAperture]) {
    let holes = window_openings(windows, 0.75);
    for [from, to] in wall_spans(side) {
        let span = QuiltSpan {
            from: Vec2::new(from, LEDGE_WL - 1.0),
            to: Vec2::new(to, hem_wl(side) + 2.0),
            step: 1.6,
            pitch_m: 1.0,
            relief: 0.0,
        };
        quilt(mesh, span, &holes, |p| {
            (
                wall_point(p.x, p.y, side, WALL_IN),
                inner_wall_normal(p.x, p.y, side),
            )
        });
    }
}

fn hang_dado(mesh: &mut MeshBuilder, side: f32) {
    let holes = window_openings(
        if side < 0.0 {
            PORT_CABIN_WINDOWS
        } else {
            STARBOARD_CABIN_WINDOWS
        },
        0.75,
    );
    for [from, to] in wall_spans(side) {
        let span = QuiltSpan {
            from: Vec2::new(from, 0.0),
            to: Vec2::new(to, LEDGE_WL - CABIN_FLOOR_WL_IN),
            step: 1.7,
            pitch_m: 0.66,
            relief: 0.8,
        };
        let holes: Vec<Opening> = holes
            .iter()
            .map(|o| Opening {
                centre: o.centre - Vec2::Y * CABIN_FLOOR_WL_IN,
                ..*o
            })
            .collect();
        quilt(mesh, span, &holes, |p| {
            let floor = floor_wl(p.x);
            let rise = p.y / (LEDGE_WL - CABIN_FLOOR_WL_IN);
            let wl = floor + (LEDGE_WL - floor) * rise;
            let slack = 0.9 * (PI * rise.clamp(0.0, 1.0)).sin().max(0.0);
            (
                wall_point(p.x, wl, side, WALL_IN + 0.3 + slack),
                inner_wall_normal(p.x, wl, side),
            )
        });
    }
}

/// Deck height at `fs`: level until the tail cone rises through it.
pub(super) fn floor_wl(fs: f32) -> f32 {
    let (_, _, down, centre) = super::materials::wall_section(fs, WALL_IN);
    CABIN_FLOOR_WL_IN.max(centre - down + 2.4)
}

fn build_ledge(
    ledge: &mut MeshBuilder,
    track: &mut MeshBuilder,
    joints: &mut MeshBuilder,
    side: f32,
) {
    // Section as `[inboard of wall, waterline]`: shelf, rolled lip, and return.
    const SECTION: [[f32; 2]; 6] = [
        [2.6, 0.0],
        [7.0, 0.0],
        [7.5, -0.35],
        [7.6, -1.5],
        [7.2, -1.6],
        [7.0, -0.9],
    ];
    let edge = |fs: f32, [inset, rise]: [f32; 2]| {
        let bl = wall_half_width_in(fs, LEDGE_WL, 0.0) - inset;
        station_to_m(fs, side * bl, LEDGE_WL + rise)
    };
    for &[from, to] in ledge_spans(side) {
        let steps = ((to - from) / 24.0).ceil().max(1.0) as u32;
        for i in 0..steps {
            let at = |k: u32| from + (to - from) * k as f32 / steps as f32;
            let (a, b) = (at(i), at(i.wrapping_add(1)));
            for pair in SECTION.windows(2) {
                let &[p, q] = pair else { continue };
                let quad = [edge(a, p), edge(b, p), edge(b, q), edge(a, q)];
                let out = Vec3::new(side * (p[1] - q[1]), 0.0, q[0] - p[0]);
                ledge.polygon(&quad, out.normalize_or(Vec3::Z));
            }
        }
        track_strip(track, joints, [from + 1.0, to - 1.0], |fs| {
            let bl = wall_half_width_in(fs, LEDGE_WL, 0.0) - 6.1;
            (side * bl, LEDGE_WL)
        });
    }
}

/// Flush seat track along `[from, to]`: an aluminium strip slotted and scalloped every inch.
pub(super) fn track_strip(
    track: &mut MeshBuilder,
    slots: &mut MeshBuilder,
    [from, to]: [f32; 2],
    line: impl Fn(f32) -> (f32, f32),
) {
    let strip = |mesh: &mut MeshBuilder, a: f32, b: f32, half: f32, lift: f32| {
        let corner = |fs: f32, offset: f32| {
            let (bl, wl) = line(fs);
            station_to_m(fs, bl + offset, wl + lift)
        };
        let quad = [
            corner(a, -half),
            corner(a, half),
            corner(b, half),
            corner(b, -half),
        ];
        mesh.polygon(&quad, Vec3::Z);
    };
    let mut fs = from;
    while fs < to {
        let next = (fs + 24.0).min(to);
        strip(track, fs, next, 0.58, 0.07);
        strip(slots, fs, next, 0.13, 0.10);
        fs = next;
        if to - fs < 0.05 {
            break;
        }
    }
    for i in 0..((to - from) as u32) {
        let hole = from + 0.5 + i as f32;
        let (bl, wl) = line(hole);
        let rim: Vec<Vec3> = (0..8)
            .map(|k| {
                let (s, c) = (TAU * k as f32 / 8.0).sin_cos();
                station_to_m(hole + 0.31 * c, bl + 0.31 * s, wl + 0.10)
            })
            .collect();
        slots.polygon(&rim, Vec3::Z);
    }
}

/// Butt joints of the hard panels, screwed down either side between the windows.
fn build_joints(
    joints: &mut MeshBuilder,
    screws: &mut MeshBuilder,
    side: f32,
    windows: &[WindowAperture],
) {
    let mut fs = 316.0_f32;
    while fs < 1100.0 {
        let blocked = windows
            .iter()
            .any(|w| (w.fs_in - fs).abs() < 0.5 * w.width_in + 3.0);
        let (door_fore, door_aft) = PORT_ENTRY_DOOR_FS_IN;
        let in_door = side < 0.0 && fs > door_fore - 2.0 && fs < door_aft + 2.0;
        if !blocked && !in_door {
            let line: Vec<Vec3> = (0..=8)
                .map(|i| {
                    let wl = LEDGE_WL + (hem_wl(side) - LEDGE_WL) * i as f32 / 8.0;
                    wall_point(fs, wl, side, WALL_IN + 0.02)
                })
                .collect();
            joints.conduit(&line, inches(0.055), 4);
            for k in 0..7_u32 {
                let wl = LEDGE_WL + 3.0 + 5.4 * k as f32;
                for dx in [-0.9_f32, 0.9] {
                    let n = inner_wall_normal(fs + dx, wl, side);
                    let base = wall_point(fs + dx, wl, side, WALL_IN);
                    screws.screw(base, n, 0.0034, fs + wl + dx);
                }
            }
        }
        fs += 19.0;
    }
}

/// Vinyl-covered air ducts: the square run beside the ceiling panels and the slack hoses bagged
/// along the port shoulder (`cabin_05`, `cabin_07`).
fn build_padded_ducts(mesh: &mut MeshBuilder) {
    let run = |mesh: &mut MeshBuilder, [from, to]: [f32; 2], bl: f32, wl: f32, half: [f32; 2]| {
        padded_run(
            mesh,
            [station_to_m(from, bl, wl), station_to_m(to, bl, wl)],
            Vec3::X * inches(half[0]),
            Vec3::NEG_Z * inches(half[1]),
            inches(57.0),
            inches(0.4),
        );
    };
    run(mesh, [298.0, 340.0], -33.0, 197.0, [8.5, 6.5]);
    run(mesh, [338.0, 982.0], -25.5, 202.6, [4.6, 3.0]);
    run(mesh, [420.0, 668.0], -41.5, 192.5, [4.6, 5.2]);
    run(mesh, [420.0, 640.0], 41.5, 193.5, [4.2, 4.6]);
    // Elbow bringing the forward duct down through the shoulder lining.
    let sections: Vec<Section> = (0..=10_u32)
        .map(|i| {
            let (s, c) = (FRAC_PI_2 * i as f32 / 10.0).sin_cos();
            Section {
                centre: station_to_m(303.0 + 1.5 * s, -36.0 - 12.0 * s, 183.0 + 12.0 * c),
                across: Vec3::Y * inches(4.4),
                through: Vec3::new(c, 0.0, s) * inches(4.0),
            }
        })
        .collect();
    cushion(mesh, &sections);
}
