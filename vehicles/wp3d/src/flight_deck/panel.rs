//! Punched matte-charcoal WP-3D main & center instrument panel board (`FS 206`, 8° rake):
//! - Both pilots' flight instruments: two square displays each, with columns of round dials
//! - Center 4×4 Allison `T56-A-14` engine matrix (16 live Indicate slots + 4 red/amber flag pods)
//! - Dual live wing fuel quantity gauges (`fuel_qty_left`, `fuel_qty_right`)
//! - Weather radar screen, master caution annunciator, and landing gear indicator
//! - Articulated wheel-shaped Landing Gear Handle (`gear_lever`)

use glam::{DMat4, DVec3, Quat, Vec3};

use super::panel_bezels::{
    BEZEL_PROUD_M, DialSpec, FRONT_Y_M, PANEL_KNOB_METAL, PANEL_SCREW_METAL, PANEL_SUBFRAME_GREY,
    STOCK_M, add_cover_glass, add_instrument_knobs, add_stepped_bezel, dial_face,
    magnetic_compass_prims, rectangular_display_prim,
};
use super::panel_displays::{self, WINDOW_HALF_M};
use super::panel_layout::{
    ENGINE_COLUMN_BL_IN, RADAR_BL_WL_IN, RADAR_HALF_IN, TORQUE_WL_IN, board_contour, board_dials,
    board_xz, electronic_displays, fixed_display_slots,
};
use super::{BEZEL_BLACK, BOARD_CHARCOAL, COAMING_VINYL, COVER_GLASS, control, turn};
use crate::cabin_contract::wp3d_cockpit_contract;
use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, mat, part, plate};

/// Panel-local rigid frame to aircraft (`+X` right, `+Z` up tilted face, `-Y` toward crew).
pub(super) fn panel_frame() -> DMat4 {
    let p = wp3d_cockpit_contract().main_instrument_panel;
    let [x, y, z] = p.center_m.map(f64::from);
    DMat4::from_translation(DVec3::new(x, y, z))
        * DMat4::from_rotation_x(-f64::from(p.tilt_deg).to_radians())
}

/// Builds all main & center instrument panel prims, bezels, live dials, and gear lever.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let frame = panel_frame();
    let dials = board_dials();
    let displays = fixed_display_slots();

    let holes: Vec<([f32; 2], f32)> = dials.iter().map(|d| (d.centre, d.hole_radius())).collect();
    let screens = electronic_displays();
    let slots: Vec<([f32; 2], [f32; 2])> = displays
        .iter()
        .map(|&(_, c, h)| (c, h))
        .chain(screens.iter().map(|d| (d.centre, [WINDOW_HALF_M; 2])))
        .collect();
    let board = plate::slotted_plate(&board_contour(), 0.5 * STOCK_M, &holes, &slots)
        .placed(Vec3::Y * (FRONT_Y_M + 0.5 * STOCK_M), Quat::IDENTITY);

    let mut prims = vec![panel_part("Board", BOARD_CHARCOAL, frame, board)];
    prims.extend(build_dials_and_displays(frame, &dials, &displays));
    prims.extend(panel_displays::prims(frame, &screens));
    prims.extend(build_engine_flags_and_radar_hood(frame));
    prims.extend(build_landing_gear_handle(frame));
    prims.extend(magnetic_compass_prims());
    prims
}

pub(super) fn panel_part(
    name: &str,
    mat: Wp3dMaterial,
    frame: DMat4,
    mesh: MeshBuilder,
) -> Wp3dMeshPrim {
    part(
        &format!("/Wp3d/FlightDeck/InstrumentPanel/{name}"),
        Wp3dPartRole::CabinInterior,
        mat,
        frame,
        mesh,
    )
}

#[derive(Default)]
struct DialMeshes {
    bezels: MeshBuilder,
    screws: MeshBuilder,
    glass: MeshBuilder,
    knobs: MeshBuilder,
    stems: MeshBuilder,
}

fn build_dials_and_displays(
    frame: DMat4,
    dials: &[DialSpec],
    displays: &[(&'static str, [f32; 2], [f32; 2]); 3],
) -> Vec<Wp3dMeshPrim> {
    let mut m = DialMeshes::default();
    let mut out = Vec::with_capacity(42);
    for &d in dials {
        add_stepped_bezel(&mut m.bezels, &mut m.screws, d);
        add_cover_glass(&mut m.glass, d);
        add_instrument_knobs(&mut m.knobs, &mut m.stems, d);
        out.push(dial_face(frame, d));
    }
    for &(path, centre, half) in displays {
        out.push(rectangular_display_prim(
            frame,
            path,
            centre,
            half,
            &mut m.bezels,
            &mut m.screws,
            &mut m.glass,
        ));
    }
    out.extend(finalize_dial_meshes(frame, m));
    out
}

fn finalize_dial_meshes(frame: DMat4, m: DialMeshes) -> Vec<Wp3dMeshPrim> {
    let mut cover = part(
        "/Wp3d/FlightDeck/InstrumentPanel/CoverGlass",
        Wp3dPartRole::CabinGlass,
        Wp3dMaterial {
            opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        frame,
        m.glass,
    );
    cover.double_sided = true;
    vec![
        panel_part("Bezels", BEZEL_BLACK, frame, m.bezels),
        panel_part("MountingScrews", PANEL_SCREW_METAL, frame, m.screws),
        panel_part("ControlKnobs", COAMING_VINYL, frame, m.knobs),
        panel_part("KnobStems", PANEL_KNOB_METAL, frame, m.stems),
        cover,
    ]
}

/// Red warning glass with no lamp behind it.
const FLAG_RED_UNLIT: Wp3dMaterial = mat([0.150, 0.018, 0.018], 0.0, 0.30);
/// Yellow paint of the engine numbers.
const NUMBER_YELLOW: Wp3dMaterial = mat([0.56, 0.54, 0.24], 0.0, 0.70);

/// Builds the subpanel plates, the four engine warning flag pods above the engine columns
/// (`cockpit_04`), and the radar visor and knobs.
fn build_engine_flags_and_radar_hood(frame: DMat4) -> Vec<Wp3dMeshPrim> {
    let mut subpanel = MeshBuilder::new();
    let mut studs = MeshBuilder::new();
    let mut housings = MeshBuilder::new();
    let mut red = MeshBuilder::new();
    let mut tabs = MeshBuilder::new();

    add_subpanel_edges(&mut subpanel, &mut studs);
    add_engine_numbers(&mut tabs);
    add_engine_stack_flags(&mut housings, &mut red);
    add_radar_visor(&mut housings);

    vec![
        panel_part("SubpanelEdges", PANEL_SUBFRAME_GREY, frame, subpanel),
        panel_part("SubpanelStuds", PANEL_SCREW_METAL, frame, studs),
        panel_part("RadarAndFlagHousings", BEZEL_BLACK, frame, housings),
        panel_part("EngineFlagsRed", FLAG_RED_UNLIT, frame, red),
        panel_part("EngineNumbers", NUMBER_YELLOW, frame, tabs),
    ]
}

/// Raised worn edges and mounting studs of the radar and engine subpanels. The pilots'
/// instruments are let into the board itself (`cockpit_06`).
fn add_subpanel_edges(edges: &mut MeshBuilder, studs: &mut MeshBuilder) {
    for (bl0, bl1, wl0, wl1) in [
        (-15.6_f32, -4.0_f32, 162.0_f32, 175.3_f32),
        (-3.8, 13.45, 162.0, 175.3),
    ] {
        let ([x0, z0], [x1, z1]) = (board_xz(bl0, wl0), board_xz(bl1, wl1));
        let (w, lift) = (0.0012_f32, 0.0012_f32);
        for (a, b) in [
            ([x0, z0], [x1, z0 + w]),
            ([x0, z1 - w], [x1, z1]),
            ([x0, z0], [x0 + w, z1]),
            ([x1 - w, z0], [x1, z1]),
        ] {
            edges.cuboid(
                Vec3::new(a[0], FRONT_Y_M - lift, a[1]),
                Vec3::new(b[0], FRONT_Y_M, b[1]),
            );
        }
        for (k, (x, z)) in [
            (x0 + 0.007, z0 + 0.006),
            (x1 - 0.007, z0 + 0.006),
            (x0 + 0.007, z1 - 0.006),
            (x1 - 0.007, z1 - 0.006),
        ]
        .into_iter()
        .enumerate()
        {
            let turn = 0.6 + 0.9 * k as f32;
            studs.screw(Vec3::new(x, FRONT_Y_M, z), Vec3::NEG_Y, 0.0032, turn);
        }
    }
}

/// The painted corner and number below each horsepower gauge (`cockpit_01`, `cockpit_04`).
fn add_engine_numbers(tabs: &mut MeshBuilder) {
    const NUMBERS: [&[[f32; 2]]; 4] = [
        &[[0.0, 0.0], [0.0, 1.0]],
        &[
            [-0.3, 0.8],
            [-0.1, 1.0],
            [0.2, 0.95],
            [0.3, 0.7],
            [-0.3, 0.0],
            [0.3, 0.0],
        ],
        &[
            [-0.3, 1.0],
            [0.3, 1.0],
            [0.0, 0.6],
            [0.3, 0.4],
            [0.2, 0.05],
            [-0.3, 0.05],
        ],
        &[[0.15, 0.0], [0.15, 1.0], [-0.3, 0.3], [0.32, 0.3]],
    ];
    for (bl, number) in ENGINE_COLUMN_BL_IN.into_iter().zip(NUMBERS) {
        let corner = [[-1.42, -0.85], [-1.42, -1.62], [-0.1, -1.62]];
        let digit: Vec<[f32; 2]> = number
            .iter()
            .map(|[u, v]| [0.28 * u - 1.2, 0.28 * v - 1.5])
            .collect();
        for line in [&corner[..], &digit] {
            for pair in line.windows(2) {
                let &[[u0, v0], [u1, v1]] = pair else {
                    continue;
                };
                add_stroke(
                    tabs,
                    board_xz(bl + u0, TORQUE_WL_IN + v0),
                    board_xz(bl + u1, TORQUE_WL_IN + v1),
                );
            }
        }
    }
}

/// One painted stroke on the board between two panel-local points.
fn add_stroke(mesh: &mut MeshBuilder, from: [f32; 2], to: [f32; 2]) {
    const HALF_WIDTH_M: f32 = 0.0008;
    let on_board = |[x, z]: [f32; 2]| Vec3::new(x, FRONT_Y_M - 0.0002, z);
    let (from, to) = (on_board(from), on_board(to));
    let along = (to - from).normalize_or_zero() * HALF_WIDTH_M;
    let across = along.cross(Vec3::Y);
    let ends = [
        from - along - across,
        to + along - across,
        to + along + across,
        from - along + across,
    ];
    mesh.polygon(&ends, Vec3::NEG_Y);
}

/// Dark warning flag windows above the engine columns, the first bar of each red glass, unlit
/// while the engines run well.
fn add_engine_stack_flags(housings: &mut MeshBuilder, red: &mut MeshBuilder) {
    for bl in ENGINE_COLUMN_BL_IN {
        let [x, z] = board_xz(bl, 174.35);
        housings.cuboid(
            Vec3::new(x - 0.037, FRONT_Y_M - 0.006, z - 0.0145),
            Vec3::new(x + 0.037, FRONT_Y_M, z + 0.0145),
        );
        for bar in 0..6_u32 {
            let bx = x - 0.030 + 0.012 * bar as f32;
            let strip = if bar == 0 { &mut *red } else { &mut *housings };
            strip.cuboid(
                Vec3::new(bx - 0.0042, FRONT_Y_M - 0.0072, z - 0.0105),
                Vec3::new(bx + 0.0042, FRONT_Y_M - 0.005, z + 0.0105),
            );
        }
    }
}

fn add_radar_visor(housings: &mut MeshBuilder) {
    let [radar_bl, radar_wl] = RADAR_BL_WL_IN;
    let [rx, rz] = board_xz(radar_bl, radar_wl);
    let half = RADAR_HALF_IN * INCH_M;
    housings.cuboid(
        Vec3::new(rx - half - 0.008, FRONT_Y_M - 0.024, rz + half + 0.004),
        Vec3::new(rx + half + 0.008, FRONT_Y_M, rz + half + 0.008),
    );
    for side in [-1.0_f32, 1.0] {
        let x = rx + side * (half + 0.006);
        housings.cuboid(
            Vec3::new(x - 0.002, FRONT_Y_M - 0.016, rz - half),
            Vec3::new(x + 0.002, FRONT_Y_M, rz + half + 0.008),
        );
        for (row, r) in [
            (0.75_f32, 0.0085_f32),
            (0.35, 0.0065),
            (-0.05, 0.0065),
            (-0.45, 0.0085),
        ] {
            housings.fluted(
                Vec3::new(rx + side * (half + 0.021), FRONT_Y_M, rz + row * half),
                Vec3::NEG_Y,
                r,
                0.012,
                10,
            );
        }
    }
}

/// Builds the wheel-shaped Landing Gear handle (`gear_lever` ControlJoint) at center-right.
fn build_landing_gear_handle(frame: DMat4) -> Vec<Wp3dMeshPrim> {
    let [lx, lz] = board_xz(15.9, 164.2);
    let pivot = frame
        .transform_point3(DVec3::new(
            f64::from(lx),
            f64::from(FRONT_Y_M + 0.012),
            f64::from(lz),
        ))
        .as_vec3();
    let tip = pivot + Vec3::new(0.0, -0.072, -0.022);
    let joint = [turn("gear_lever", pivot, Vec3::X, 0.55, 1.0)];

    let mut shaft = MeshBuilder::new();
    let mut wheel = MeshBuilder::new();
    let mut guide = MeshBuilder::new();

    guide.cuboid(
        Vec3::new(lx - 0.014, FRONT_Y_M - 0.005, lz - 0.036),
        Vec3::new(lx + 0.014, FRONT_Y_M, lz + 0.036),
    );
    shaft.tube(pivot, tip, 0.0055, 0.0055, 12);
    wheel.fluted(tip - Vec3::X * 0.009, Vec3::X, 0.018, 0.018, 16);

    vec![
        panel_part("GearLeverGate", BEZEL_BLACK, frame, guide),
        control(
            "/Wp3d/FlightDeck/Controls/GearLeverShaft",
            PANEL_KNOB_METAL,
            shaft,
            &joint,
        ),
        control(
            "/Wp3d/FlightDeck/Controls/GearLeverWheel",
            COAMING_VINYL,
            wheel,
            &joint,
        ),
    ]
}

/// Reference station exported for placard alignment on the board face.
pub(super) const BOARD_FACE_OFFSET_M: f32 = FRONT_Y_M - BEZEL_PROUD_M * 0.15;
