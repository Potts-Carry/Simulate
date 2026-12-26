//! Window surrounds with their rolled canvas shades (`cabin_03`, `cabin_08`), the inner face of
//! the port entry door with its stowed airstair (`ext_13`), the port emergency-exit handle, and
//! the bulkheads closing the two ends of the mission cabin.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::cabin_contract::{
    AFT_PRESSURE_BULKHEAD_FS_IN, CABIN_FLOOR_WL_IN, COCKPIT_AFT_BULKHEAD_FS_IN,
    PORT_ENTRY_DOOR_FS_IN,
};
use crate::drawing::{bl_to_x, fs_to_y, station_to_m, wl_to_z};
use crate::faceplate::Face;
use crate::mesh::{Inside, MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};
use crate::stations::{
    PORT_CABIN_WINDOWS, RESCUE_YELLOW, STARBOARD_CABIN_WINDOWS, WindowAperture,
    interpolate_fuselage,
};
use crate::upholstery::{Section, cushion};

use super::lettering::letter;
use super::liner::CEILING_WL;
use super::materials::{
    BEZEL_CHARCOAL, CABINET_CREAM, PAPER_WHITE, SHADE_CANVAS, TRACK_ALUMINUM, VALVE_SAFETY_RED,
    WALL_PANEL, inches, inner_wall_normal, station_cuboid, wall_half_width_in, wall_point,
};
use super::racks::fine_sheet;

/// Woven tan lining cloth of the flight-deck bulkhead, judged by eye in `cabin_05`.
const BULKHEAD_CLOTH: Wp3dMaterial = mat([0.37, 0.30, 0.20], 0.0, 0.88);

#[derive(Default)]
struct Surrounds {
    reveal: MeshBuilder,
    frame: MeshBuilder,
    ring: MeshBuilder,
    shade: MeshBuilder,
    strap: MeshBuilder,
}

/// Builds the window surrounds, the entry door interior, and the end bulkheads.
pub(super) fn aperture_prims() -> Vec<Wp3dMeshPrim> {
    let mut s = Surrounds::default();
    let mut yellow_frame = MeshBuilder::new();
    let mut door_panel = MeshBuilder::new();
    let mut stair_metal = MeshBuilder::new();
    let mut red_handle = MeshBuilder::new();
    let mut placard = MeshBuilder::new();
    let mut dome = MeshBuilder::new();
    let mut lining = MeshBuilder::new();
    for (side, windows) in [(-1.0, PORT_CABIN_WINDOWS), (1.0, STARBOARD_CABIN_WINDOWS)] {
        for w in windows
            .iter()
            .filter(|w| w.fs_in >= COCKPIT_AFT_BULKHEAD_FS_IN)
        {
            build_surround(&mut s, w, side);
        }
    }
    build_port_entry_door(
        &mut yellow_frame,
        &mut door_panel,
        &mut stair_metal,
        &mut red_handle,
    );
    build_exit_handle(&mut red_handle, &mut placard);
    build_forward_bulkhead(&mut lining);
    build_aft_pressure_dome(&mut dome, &mut s.ring);
    [
        ("Windows/RevealTunnels", WALL_PANEL, s.reveal),
        ("Windows/MouldedFrames", CABINET_CREAM, s.frame),
        ("Windows/BubbleRings", TRACK_ALUMINUM, s.ring),
        ("Windows/RolledShades", SHADE_CANVAS, s.shade),
        ("Windows/ShadeStraps", BEZEL_CHARCOAL, s.strap),
        ("EntryDoor/YellowFrame", RESCUE_YELLOW, yellow_frame),
        ("EntryDoor/PlugPanel", CABINET_CREAM, door_panel),
        ("EntryDoor/StowedAirstair", TRACK_ALUMINUM, stair_metal),
        ("EntryDoor/LatchHandles", VALVE_SAFETY_RED, red_handle),
        ("EntryDoor/ExitPlacard", PAPER_WHITE, placard),
        ("Bulkheads/ForwardLining", BULKHEAD_CLOTH, lining),
        ("Bulkheads/AftPressureDome", CABINET_CREAM, dome),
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

/// Generates a CCW 2D `(fs_in, wl_in)` loop around `window` expanded by `clearance_in`.
fn window_loop_2d(window: &WindowAperture, clearance_in: f32) -> Vec<Vec2> {
    let rx = 0.5 * window.width_in + clearance_in;
    let rz = 0.5 * window.height_in + clearance_in;
    if window.oval {
        let segs = 56_usize;
        return (0..segs)
            .map(|i| {
                let a = TAU * i as f32 / segs as f32;
                Vec2::new(window.fs_in + rx * a.cos(), window.wl_in + rz * a.sin())
            })
            .collect();
    }
    let cr = 3.2_f32.min(0.45 * rx.min(rz));
    let corners = [
        (rx - cr, rz - cr, 0.0_f32),
        (-(rx - cr), rz - cr, std::f32::consts::FRAC_PI_2),
        (-(rx - cr), -(rz - cr), std::f32::consts::PI),
        (rx - cr, -(rz - cr), 3.0 * std::f32::consts::FRAC_PI_2),
    ];
    let arc_steps = 8_usize;
    let mut loop_pts = Vec::with_capacity(corners.len() * (arc_steps + 1));
    for (cx, cz, a0) in corners {
        for s in 0..=arc_steps {
            let a = a0 + std::f32::consts::FRAC_PI_2 * (s as f32 / arc_steps as f32);
            loop_pts.push(Vec2::new(
                window.fs_in + cx + cr * a.cos(),
                window.wl_in + cz + cr * a.sin(),
            ));
        }
    }
    loop_pts
}

/// Reveal through the wall, a raised frame round it, and a canvas shade rolled above.
fn build_surround(s: &mut Surrounds, window: &WindowAperture, side: f32) {
    let ring = |clearance: f32, inset: f32| -> Vec<Vec3> {
        window_loop_2d(window, clearance)
            .iter()
            .map(|p| wall_point(p.x, p.y, side, inset))
            .collect()
    };
    let tunnel = if side < 0.0 {
        Inside::ReverseWinding
    } else {
        Inside::Winding
    };
    // The tunnel runs out to the rubber seal, behind which the hull's own window wall ends.
    s.reveal
        .loft(&[ring(0.45, 3.4), ring(0.0, 0.3)], false, tunnel);
    let mut closed = |mesh_is_ring: bool, clearance: f32, inset: f32, radius: f32| {
        let mut points = ring(clearance, inset);
        if let Some(&first) = points.first() {
            points.push(first);
        }
        let mesh = if mesh_is_ring {
            &mut s.ring
        } else {
            &mut s.frame
        };
        mesh.conduit(&points, inches(radius), 9);
    };
    if window.bubble_protrusion_in > 0.0 {
        closed(true, 0.85, 3.25, 0.50);
        closed(false, 1.75, 3.1, 0.55);
    } else {
        closed(false, 0.85, 3.3, 0.50);
        closed(false, 1.65, 3.1, 0.50);
    }
    if window.oval && window.bubble_protrusion_in <= 0.0 {
        return;
    }
    // Loosely rolled canvas, fatter where it sags, tied up with two tapes.
    let wl = window.wl_in + 0.5 * window.height_in + 3.0;
    let half = 0.5 * window.width_in + 1.6;
    let roll: Vec<Section> = (0..=18_u32)
        .map(|i| {
            let t = -1.0 + i as f32 / 9.0;
            let fs = window.fs_in + half * t;
            let lump = 0.16 * (t * 9.0 + window.fs_in).sin();
            let r = inches(1.05 + 0.28 * (1.0 - t * t) + lump);
            Section {
                centre: wall_point(fs, wl - 0.5 * (1.0 - t * t), side, 4.4),
                across: Vec3::Z * r,
                through: inner_wall_normal(fs, wl, side) * r,
            }
        })
        .collect();
    cushion(&mut s.shade, &roll);
    for x in [-0.62_f32, 0.62] {
        let fs = window.fs_in + half * x;
        let around: Vec<Vec3> = [(1.9_f32, 3.2_f32), (1.0, 5.7), (-0.8, 6.1), (-1.9, 4.8)]
            .into_iter()
            .map(|(up, inset)| wall_point(fs, wl - 0.3 + up, side, inset))
            .collect();
        s.strap.conduit(&around, inches(0.16), 6);
    }
}

/// Red release handle and placard over the port emergency exit (`cabin_07`).
fn build_exit_handle(red: &mut MeshBuilder, placard: &mut MeshBuilder) {
    let (fs, wl) = (709.0, 168.5);
    let n = inner_wall_normal(fs, wl, -1.0);
    let c = wall_point(fs, wl, -1.0, 3.0);
    let up = n.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = if up.z < 0.0 { -up } else { up };
    red.casting(
        c + n * inches(1.0),
        Vec3::Y * inches(0.7),
        up * inches(3.0),
        n * inches(0.55),
        inches(0.3),
    );
    for end in [-2.4_f32, 2.4] {
        red.tube(
            c + up * inches(end),
            c + up * inches(end) + n * inches(1.0),
            inches(0.4),
            inches(0.4),
            10,
        );
    }
    let card = wall_point(718.0, 167.2, -1.0, 3.0);
    let face = Face::new(card + n * 0.002, Vec3::Y, up);
    placard.slab(card, Vec3::Y * inches(4.4), up * inches(1.5), n * 0.0018);
    letter(red, face, [0.0, 0.0], 1.8, "EXIT");
}

/// Builds the interior face of the port aft entry plug door (`FS 755..782`, `WL 126..198`)
/// with bright safety-yellow perimeter trim, plug door panel, overhead gas-strut track,
/// emergency escape rope pouch, and stowed folding aluminum airstair ladder (`ext_13`).
fn build_port_entry_door(
    yellow_frame: &mut MeshBuilder,
    door_panel: &mut MeshBuilder,
    stair_metal: &mut MeshBuilder,
    red_handle: &mut MeshBuilder,
) {
    let (d0, d1) = PORT_ENTRY_DOOR_FS_IN;
    let d_mid = 0.5 * (d0 + d1);
    let top_wl = 198.0_f32;

    // 1. Curved recessed door plug panel (inset 1.2" from outer skin so it sits behind trim).
    let steps = 12_usize;
    let mut rows = Vec::with_capacity(steps.wrapping_add(1));
    for i in 0..=steps {
        // It runs a little past the reveal on every side.
        let (low, high) = (CABIN_FLOOR_WL_IN - 1.5, top_wl + 0.8);
        let wl = low + (high - low) * (i as f32 / steps as f32);
        rows.push(vec![
            wall_point(d0 - 0.6, wl, -1.0, 1.4),
            wall_point(d_mid, wl, -1.0, 1.4),
            wall_point(d1 + 0.6, wl, -1.0, 1.4),
        ]);
    }
    door_panel.loft_open(&rows, Inside::ReverseWinding);

    // 2. Iconic safety-yellow (`RESCUE_YELLOW`) inner door surround frame (`ext_13`).
    for &jamb_fs in &[d0 + 0.6, d1 - 0.6] {
        let mut pts = Vec::with_capacity(11);
        for k in 0..=10_usize {
            let wl =
                CABIN_FLOOR_WL_IN + 1.0 + (top_wl - CABIN_FLOOR_WL_IN - 2.0) * (k as f32 / 10.0);
            pts.push(wall_point(jamb_fs, wl, -1.0, 7.8));
        }
        yellow_frame.conduit(&pts, inches(1.35), 8);
    }
    let sill_a = wall_point(d0, CABIN_FLOOR_WL_IN + 1.0, -1.0, 7.8);
    let sill_b = wall_point(d1, CABIN_FLOOR_WL_IN + 1.0, -1.0, 7.8);
    let hdr_a = wall_point(d0, top_wl - 1.0, -1.0, 7.8);
    let hdr_b = wall_point(d1, top_wl - 1.0, -1.0, 7.8);
    yellow_frame.tube(sill_a, sill_b, inches(1.4), inches(1.4), 8);
    yellow_frame.tube(hdr_a, hdr_b, inches(1.4), inches(1.4), 8);

    // Reveal closing the wall lining round the doorway.
    for (fs, facing) in [(d0, Vec3::NEG_Y), (d1, Vec3::Y)] {
        for k in 0..16_u32 {
            let wl =
                |k: u32| CABIN_FLOOR_WL_IN + (CEILING_WL - CABIN_FLOOR_WL_IN) * k as f32 / 16.0;
            let (low, high) = (wl(k), wl(k.wrapping_add(1)));
            let quad = [
                wall_point(fs, low, -1.0, 0.9),
                wall_point(fs, low, -1.0, 7.6),
                wall_point(fs, high, -1.0, 7.6),
                wall_point(fs, high, -1.0, 0.9),
            ];
            door_panel.polygon(&quad, facing);
            door_panel.polygon(&quad, -facing);
        }
    }
    let head = [
        wall_point(d0, top_wl, -1.0, 0.9),
        wall_point(d1, top_wl, -1.0, 0.9),
        wall_point(d1, top_wl, -1.0, 7.6),
        wall_point(d0, top_wl, -1.0, 7.6),
    ];
    door_panel.polygon(&head, Vec3::NEG_Z);

    // 3. Stowed folding aluminum airstair ladder, overhead gas-strut hinge, and red latch lever.
    build_door_hardware(d0, d1, top_wl, stair_metal, red_handle);
}

/// Builds the stowed folding airstair ladder, overhead hinge arm, red latch, and rope pack.
fn build_door_hardware(
    d0: f32,
    d1: f32,
    top_wl: f32,
    stair_metal: &mut MeshBuilder,
    red_handle: &mut MeshBuilder,
) {
    let d_mid = 0.5 * (d0 + d1);
    for &rail_fs in &[d0 + 4.8, d1 - 4.8] {
        let bot = wall_point(rail_fs, CABIN_FLOOR_WL_IN + 4.0, -1.0, 4.6);
        let mid = wall_point(rail_fs, 158.0, -1.0, 5.2);
        let top = wall_point(rail_fs, 182.0, -1.0, 5.6);
        stair_metal.tube(bot, mid, inches(0.85), inches(0.85), 8);
        stair_metal.tube(mid, top, inches(0.85), inches(0.85), 8);
    }
    for rung in 0..7_usize {
        let r_wl = CABIN_FLOOR_WL_IN + 8.0 + rung as f32 * 8.2;
        let a = wall_point(d0 + 4.8, r_wl, -1.0, 5.0);
        let b = wall_point(d1 - 4.8, r_wl, -1.0, 5.0);
        stair_metal.slab(
            0.5 * (a + b),
            Vec3::Y * inches(8.8),
            Vec3::Z * inches(0.55),
            Vec3::X * inches(1.8),
        );
    }
    let hinge_wall = wall_point(d0 + 2.0, top_wl - 4.0, -1.0, 4.2);
    let hinge_inboard = station_to_m(d0 + 6.0, -40.0, top_wl - 3.0);
    let hinge_aft = wall_point(d1 - 2.0, top_wl - 4.0, -1.0, 4.2);
    stair_metal.tube(hinge_wall, hinge_inboard, inches(0.65), inches(0.65), 8);
    stair_metal.tube(hinge_inboard, hinge_aft, inches(0.55), inches(0.55), 8);
    let latch_c = wall_point(d_mid, 164.0, -1.0, 4.8);
    red_handle.casting(
        latch_c + Vec3::X * inches(1.0),
        Vec3::Y * inches(4.5),
        Vec3::Z * inches(1.1),
        Vec3::X * inches(0.7),
        inches(0.4),
    );
    stair_metal.tube(
        wall_point(d_mid, 134.0, -1.0, 3.8),
        wall_point(d_mid, 192.0, -1.0, 3.8),
        inches(0.42),
        inches(0.42),
        8,
    );
}

/// Cloth-lined cabin side of the flight-deck bulkhead, open at the doorway (`cabin_05`).
fn build_forward_bulkhead(panel: &mut MeshBuilder) {
    const DOOR_HALF_IN: f32 = 13.0;
    const DOOR_TOP_WL: f32 = 197.4;
    let fs = COCKPIT_AFT_BULKHEAD_FS_IN + 0.5;
    let half = |wl: f32| wall_half_width_in(fs, wl, 3.0);
    for side in [-1.0_f32, 1.0] {
        let mut points = vec![
            station_to_m(fs, side * DOOR_HALF_IN, CABIN_FLOOR_WL_IN),
            station_to_m(fs, side * DOOR_HALF_IN, 206.0),
        ];
        points.extend((0..=10_u32).map(|i| {
            let wl = 206.0 - (206.0 - CABIN_FLOOR_WL_IN) * i as f32 / 10.0;
            station_to_m(fs, side * half(wl), wl)
        }));
        panel.polygon(&points, Vec3::NEG_Y);
        station_cuboid(
            panel,
            [fs, fs + 1.2],
            [side * 13.0, side * 14.4],
            [CABIN_FLOOR_WL_IN, DOOR_TOP_WL],
        );
    }
    station_cuboid(panel, [fs, fs + 0.3], [-14.4, 14.4], [DOOR_TOP_WL, 206.0]);
}

/// Builds the domed `FS 1117` aft pressure bulkhead with radial stiffeners and access hatch. No
/// photograph shows it: its ribs, hatch, and latch are estimates.
fn build_aft_pressure_dome(frames: &mut MeshBuilder, latch: &mut MeshBuilder) {
    let aft_fs = AFT_PRESSURE_BULKHEAD_FS_IN;
    let st = interpolate_fuselage(aft_fs);
    let rx = (st.half_width_in - 3.4).max(20.0);
    let rz = ((st.upper_wl_in - st.lower_wl_in) * 0.5 - 3.4).max(20.0);
    let dome_c = Vec3::new(0.0, fs_to_y(aft_fs), wl_to_z(st.center_wl_in));
    // Dished web in rings, so that light can fall off across it.
    let rings: Vec<Vec<u32>> = (0..=9_u32)
        .map(|j| {
            let r = j as f32 / 9.0;
            (0..=48_u32)
                .map(|i| {
                    let (sin, cos) = (TAU * i as f32 / 48.0).sin_cos();
                    let p = Vec3::new(
                        bl_to_x(rx * r * cos),
                        fs_to_y(aft_fs + 6.0 * (1.0 - r * r)),
                        wl_to_z(st.center_wl_in + rz * r * sin),
                    );
                    let slope = Vec3::new(-0.18 * r * cos, 1.0, -0.18 * r * sin);
                    frames.push_vertex(p, slope, Vec2::new(p.x, p.z))
                })
                .collect()
        })
        .collect();
    for pair in rings.windows(2) {
        let [near, far] = pair else { continue };
        for (a, b) in near.windows(2).zip(far.windows(2)) {
            if let (&[a0, a1], &[b0, b1]) = (a, b) {
                let _ = frames.push_oriented([a0, b0, b1], Vec3::Y);
                let _ = frames.push_oriented([a0, b1, a1], Vec3::Y);
            }
        }
    }
    for k in 0..8_usize {
        let a = TAU * k as f32 / 8.0;
        let outer = Vec3::new(
            bl_to_x(rx * 0.92 * a.cos()),
            fs_to_y(aft_fs - 0.6),
            wl_to_z(st.center_wl_in + rz * 0.92 * a.sin()),
        );
        frames.tube(
            dome_c + Vec3::Y * inches(0.8),
            outer,
            inches(0.8),
            inches(0.7),
            6,
        );
    }
    let hatch = Vec3::new(0.0, fs_to_y(aft_fs - 1.2), wl_to_z(168.0));
    frames.casting(
        hatch,
        Vec3::X * inches(11.0),
        Vec3::Z * inches(14.0),
        Vec3::Y * inches(1.0),
        inches(2.5),
    );
    let corner = hatch + Vec3::new(inches(8.5), inches(1.02), inches(-11.5));
    let sheet = Face::new(corner, Vec3::NEG_X, Vec3::Z);
    fine_sheet(frames, sheet, Vec3::Y, [17.0, 23.0]);
    let pull = hatch + Vec3::new(inches(8.0), inches(1.0), 0.0);
    latch.conduit(
        &[
            pull - Vec3::Z * inches(2.0),
            pull + Vec3::new(0.0, inches(1.2), inches(-2.0)),
            pull + Vec3::new(0.0, inches(1.2), inches(2.0)),
            pull + Vec3::Z * inches(2.0),
        ],
        inches(0.25),
        8,
    );
}
