//! Dual Captain & Co-Pilot flight controls:
//! - Floor-mounted steel control columns with pleated rubber boots (`pitch` ControlJoint)
//! - Authentic Lockheed W-shaped control yokes with center checklist clipboards,
//!   horn PTT triggers & electric trim thumb switches (`[pitch, roll]` ControlJoints)
//! - Dual suspended rudder pedals with ribbed aluminum toe-brake plates (`yaw` ControlJoint)

use glam::Vec3;

use super::{
    BRUSHED_STEEL, CADMIUM, COAMING_VINYL, COLUMN_GREY, CONSOLE_SLATE, GRIP_WORN, GUARD_RED,
    MACHINED_ALU, POINTER_WHITE, control, interior, turn,
};
use crate::cabin_contract::{PILOT_BL_IN, RUDDER_PEDAL_FS_IN, wp3d_cockpit_contract};
use crate::drawing::{INCH_M, station_to_m};
use crate::mesh::{MeshBuilder, Wp3dControlJoint, Wp3dMeshPrim, fair_curve};

/// Column pitch sensitivity (radians per unit pitch input; +1 = pull aft).
const PITCH_PER_UNIT_RAD: f32 = 0.24;
/// Lockheed W-yoke roll sensitivity (radians per unit roll input; ±70°).
const ROLL_PER_UNIT_RAD: f32 = 1.22;
/// Rudder pedal swing angle per unit yaw input.
const YAW_PER_UNIT_RAD: f32 = 0.34;

/// Builds all Captain & Co-Pilot control column, W-yoke, clipboard, and rudder pedal prims.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let contract = wp3d_cockpit_contract();
    let mut out = Vec::with_capacity(28);
    for (idx, label) in ["Captain", "CoPilot"].into_iter().enumerate() {
        let Some(&base_arr) = contract.control_column_bases_m.get(idx) else {
            continue;
        };
        let Some(&hub_arr) = contract.control_wheel_hubs_m.get(idx) else {
            continue;
        };
        let side = if idx == 0 { -1.0_f32 } else { 1.0_f32 };
        out.extend(build_column_and_yoke(
            label,
            side,
            Vec3::from_array(base_arr),
            Vec3::from_array(hub_arr),
        ));
        out.extend(build_rudder_pedals(label, side));
    }
    out
}

/// Direction of the axles both wheels turn on, forward along the shaft.
fn yoke_axle() -> Vec3 {
    Vec3::new(0.0, 0.985, -0.174).normalize_or(Vec3::Y)
}

/// The column's fore-and-aft swing about `base`, then the wheel's turn about `hub`.
fn yoke_joints(base: Vec3, hub: Vec3) -> [Wp3dControlJoint; 2] {
    [
        turn("pitch", base, Vec3::X, PITCH_PER_UNIT_RAD, 0.0),
        turn("roll", hub, yoke_axle(), ROLL_PER_UNIT_RAD, 0.0),
    ]
}

/// Half width and half height of the paper on the wheel at `side`, metres: a card on the
/// captain's hub, and loose sheets under a binder clip on the co-pilot's (`cockpit_01`). The
/// sheets there are about a fifth larger, and hide the displays.
const fn sheet_half_m(side: f32) -> [f32; 2] {
    if side < 0.0 {
        [0.036, 0.052]
    } else {
        [0.066, 0.084]
    }
}

/// Middle of the clipboard on the wheel at `hub`, and the direction up it.
fn clipboard_frame(hub: Vec3) -> [Vec3; 2] {
    let axle = yoke_axle();
    let up = Vec3::X.cross(axle).normalize_or(Vec3::Z);
    // The captain's card is fixed to the port side of the hub (`cockpit_01`).
    let [x, z] = if hub.x < 0.0 {
        [-0.066, 0.055]
    } else {
        [0.0, 0.012]
    };
    [hub - axle * 0.034 + Vec3::X * x + up * z, up]
}

/// Printed face of the sheet on the yoke of pilot `crew` (0 the captain): its middle, half
/// width and half height, and the joints it rides on.
pub(super) fn checklist_sheet(crew: usize) -> Option<([Vec3; 3], [Wp3dControlJoint; 2])> {
    let contract = wp3d_cockpit_contract();
    let base = Vec3::from_array(*contract.control_column_bases_m.get(crew)?);
    let hub = Vec3::from_array(*contract.control_wheel_hubs_m.get(crew)?);
    let [board, up] = clipboard_frame(hub);
    let [wide, tall] = sheet_half_m(if crew == 0 { -1.0 } else { 1.0 });
    // Below the clip, and just proud of the paper.
    let middle = board - yoke_axle() * 0.0050 - up * 0.006;
    Some((
        [middle, Vec3::X * (wide - 0.002), up * (tall - 0.007)],
        yoke_joints(base, hub),
    ))
}

fn build_column_and_yoke(label: &str, side: f32, base: Vec3, hub: Vec3) -> Vec<Wp3dMeshPrim> {
    let axle = yoke_axle();
    let both = yoke_joints(base, hub);
    let [pitch, _] = both;

    let (boot, column_tube, collar) = build_column_assembly(base, hub, axle);
    let mut yoke_rim = MeshBuilder::new();
    let mut grips = MeshBuilder::new();
    let mut yoke_boss = MeshBuilder::new();
    let mut clipboard = MeshBuilder::new();
    let mut clip_metal = MeshBuilder::new();
    let mut trim_btn = MeshBuilder::new();
    let mut spokes = MeshBuilder::new();

    build_lockheed_w_yoke(
        &mut yoke_rim,
        &mut grips,
        &mut yoke_boss,
        &mut trim_btn,
        &mut spokes,
        hub,
        axle,
        side,
    );
    let board = clipboard_frame(hub);
    let half = sheet_half_m(side);
    build_yoke_clipboard(&mut yoke_boss, &mut clipboard, &mut clip_metal, board, half);

    let ctl = |suffix: &str, mat, mesh, joints: &[crate::mesh::Wp3dControlJoint]| {
        control(
            &format!("/Wp3d/FlightDeck/Controls/{label}{suffix}"),
            mat,
            mesh,
            joints,
        )
    };
    vec![
        interior(&format!("Controls/{label}ColumnBoot"), COAMING_VINYL, boot),
        ctl("Column", COLUMN_GREY, column_tube, &[pitch]),
        ctl("ColumnHead", CONSOLE_SLATE, collar, &[pitch]),
        ctl("YokeHorns", COAMING_VINYL, yoke_rim, &both),
        ctl("YokeGrips", GRIP_WORN, grips, &both),
        ctl("YokeHub", CONSOLE_SLATE, yoke_boss, &both),
        ctl("YokeSpokes", CONSOLE_SLATE, spokes, &both),
        ctl("YokeChecklist", POINTER_WHITE, clipboard, &both),
        ctl("YokeClip", BRUSHED_STEEL, clip_metal, &both),
        ctl("YokeTrimSwitch", GUARD_RED, trim_btn, &both),
    ]
}

fn build_column_assembly(
    base: Vec3,
    hub: Vec3,
    axle: Vec3,
) -> (MeshBuilder, MeshBuilder, MeshBuilder) {
    let mut boot = MeshBuilder::new();
    let mut column_tube = MeshBuilder::new();
    let mut collar = MeshBuilder::new();

    // Fixed pleated rubber gaiter collar bolted to deck floor.
    boot.revolve(
        base,
        Vec3::Z,
        &[
            [0.0, 0.068],
            [0.015, 0.065],
            [0.025, 0.048],
            [0.045, 0.056],
            [0.065, 0.042],
            [0.088, 0.048],
            [0.108, 0.034],
        ],
        24,
    );
    // Pitching floor-mounted cylindrical steel column up to yoke gearbox head.
    let knee = Vec3::new(base.x, base.y - 0.07, base.z + 0.50);
    let head = hub + axle * 0.045;
    column_tube.tube(base + Vec3::Z * 0.04, knee, 0.029, 0.026, 20);
    column_tube.ellipsoid(knee, Vec3::splat(0.028), 14, 8);
    column_tube.tube(knee, head, 0.026, 0.024, 20);
    // The slimmer tube beside it, tied to it at both ends.
    let beside = Vec3::X * (0.058 * if base.x < 0.0 { 1.0 } else { -1.0 });
    let (low, high) = (base + Vec3::Z * 0.13, head - Vec3::Z * 0.075);
    column_tube.tube(low + beside, high + beside, 0.0135, 0.0135, 16);
    for tie in [low, high] {
        column_tube.casting(
            tie + beside * 0.5,
            beside * 0.72,
            Vec3::Y * 0.017,
            Vec3::Z * 0.011,
            0.006,
        );
    }
    collar.casting(head, Vec3::X * 0.044, Vec3::Z * 0.042, axle * 0.040, 0.010);
    collar.tube(head, hub - axle * 0.015, 0.022, 0.020, 20);
    (boot, column_tube, collar)
}

#[allow(clippy::too_many_arguments)]
fn build_lockheed_w_yoke(
    rim: &mut MeshBuilder,
    grips: &mut MeshBuilder,
    boss: &mut MeshBuilder,
    trim_btn: &mut MeshBuilder,
    spokes: &mut MeshBuilder,
    hub: Vec3,
    axle: Vec3,
    side: f32,
) {
    let up = Vec3::X.cross(axle).normalize_or(Vec3::Z);
    let hw = 6.8 * INCH_M;
    // Slim W below the hub, and stout grips where the hands go (`cockpit_01`, `cockpit_02`).
    let at = |x: f32, z: f32, y: f32| hub + Vec3::X * (hw * x) + up * z - axle * y;
    let bottom = [
        at(-1.00, -0.010, 0.022),
        at(-0.86, -0.078, 0.016),
        at(-0.45, -0.116, 0.008),
        at(0.0, -0.108, 0.004),
        at(0.45, -0.116, 0.008),
        at(0.86, -0.078, 0.016),
        at(1.00, -0.010, 0.022),
    ];
    rim.conduit(&fair_curve(&bottom, 6), 0.0092, 14);
    for s in [-1.0_f32, 1.0] {
        let horn = [
            at(s * 0.985, -0.030, 0.021),
            at(s * 1.00, 0.015, 0.024),
            at(s * 0.985, 0.055, 0.022),
            at(s * 0.95, 0.090, 0.018),
        ];
        grips.conduit(&fair_curve(&horn, 6), 0.0145, 16);
        // The switch cord laid along the inside of the grip.
        let cord = [-0.045_f32, -0.01, 0.03, 0.07, 0.10].map(|z| {
            let slack = 0.004 * (z * 70.0 + s).sin();
            at(s * 0.94, z, 0.036 + slack) - Vec3::X * (s * 0.006)
        });
        rim.conduit(&fair_curve(&cord, 6), 0.0024, 7);
        // Moulded finger rests under the switch head.
        for k in 0..3_u8 {
            let rest = at(s * 0.99, -0.004 + 0.019 * f32::from(k), 0.0335);
            grips.ellipsoid(rest, Vec3::new(0.0125, 0.0070, 0.0085), 10, 6);
        }
        let head = at(s * 0.945, 0.103, 0.020);
        grips.casting(head, Vec3::X * 0.019, up * 0.018, axle * 0.017, 0.009);
        boss.tube(head - axle * 0.017, head - axle * 0.021, 0.0075, 0.0068, 14);
        spokes.conduit(
            &fair_curve(
                &[
                    at(s * 0.20, -0.004, 0.006),
                    at(s * 0.62, -0.020, 0.014),
                    at(s * 0.99, 0.000, 0.022),
                ],
                6,
            ),
            0.0066,
            12,
        );
    }
    // Deep hub drum with its cap, and the post down to the W.
    boss.tube(hub + axle * 0.040, hub - axle * 0.020, 0.043, 0.043, 32);
    boss.tube(hub - axle * 0.020, hub - axle * 0.026, 0.043, 0.036, 32);
    boss.tube(hub, hub - up * 0.106, 0.013, 0.010, 16);

    // Electric pitch-trim switch and red autopilot release on the outboard horn.
    let outboard = at(side * 0.945, 0.103, 0.037);
    trim_btn.tube(
        outboard + Vec3::X * (side * 0.010),
        outboard + Vec3::X * (side * 0.010) - axle * 0.008,
        0.0050,
        0.0044,
        10,
    );
}

fn build_yoke_clipboard(
    boss: &mut MeshBuilder,
    paper: &mut MeshBuilder,
    clip: &mut MeshBuilder,
    [board_c, up]: [Vec3; 2],
    [wide, tall]: [f32; 2],
) {
    let axle = yoke_axle();
    boss.slab(
        board_c,
        Vec3::X * (wide + 0.004),
        up * (tall + 0.004),
        axle * 0.003,
    );
    paper.slab(
        board_c - axle * 0.0035,
        Vec3::X * wide,
        up * tall,
        axle * 0.001,
    );
    clip.slab(
        board_c - axle * 0.006 + up * (tall - 0.003),
        Vec3::X * 0.022,
        up * 0.009,
        axle * 0.004,
    );
}

fn build_rudder_pedals(label: &str, crew_side: f32) -> Vec<Wp3dMeshPrim> {
    let centre_bl = crew_side * PILOT_BL_IN;
    let mut out = Vec::with_capacity(6);
    for (p_side, p_name) in [(-1.0_f32, "Left"), (1.0_f32, "Right")] {
        let bl = centre_bl + p_side * 6.0;
        let pivot = station_to_m(RUDDER_PEDAL_FS_IN, bl, 147.0);
        let pad_c = station_to_m(RUDDER_PEDAL_FS_IN + 0.5, bl, 138.5);
        // Right rudder (+1) swings right pedal forward (+Y) about +X.
        let joint = [turn("yaw", pivot, Vec3::X, p_side * YAW_PER_UNIT_RAD, 0.0)];

        let mut arm = MeshBuilder::new();
        let mut plate = MeshBuilder::new();
        arm.tube(pivot, pad_c + Vec3::Y * 0.015, 0.011, 0.009, 12);
        arm.tube(
            pivot - Vec3::X * 0.035,
            pivot + Vec3::X * 0.035,
            0.012,
            0.012,
            12,
        );
        // Cast ribbed rudder & differential toe-brake pedal plate.
        plate.slab(
            pad_c,
            Vec3::X * 0.052,
            Vec3::new(0.0, 0.28, 0.96).normalize_or(Vec3::Z) * 0.088,
            Vec3::new(0.0, -0.96, 0.28).normalize_or(Vec3::NEG_Y) * 0.007,
        );
        for rib in -2..=2_i32 {
            let dz = rib as f32 * 0.028;
            plate.cuboid(
                pad_c + Vec3::new(-0.045, -0.010, dz - 0.004),
                pad_c + Vec3::new(0.045, -0.004, dz + 0.004),
            );
        }
        out.push(control(
            &format!("/Wp3d/FlightDeck/Controls/{label}RudderArm{p_name}"),
            CADMIUM,
            arm,
            &joint,
        ));
        out.push(control(
            &format!("/Wp3d/FlightDeck/Controls/{label}RudderPedal{p_name}"),
            MACHINED_ALU,
            plate,
            &joint,
        ));
    }
    out
}
