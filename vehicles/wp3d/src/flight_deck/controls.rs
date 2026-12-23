//! Dual Captain & Co-Pilot flight controls:
//! - Floor-mounted steel control columns with pleated rubber boots (`pitch` ControlJoint)
//! - Authentic Lockheed W-shaped control yokes with center checklist clipboards,
//!   horn PTT triggers & electric trim thumb switches (`[pitch, roll]` ControlJoints)
//! - Dual suspended rudder pedals with ribbed aluminum toe-brake plates (`yaw` ControlJoint)

use glam::Vec3;

use super::{
    BRUSHED_STEEL, CADMIUM, COAMING_VINYL, CONSOLE_SLATE, DECK_GREY, GUARD_RED, MACHINED_ALU,
    POINTER_WHITE, control, interior, turn,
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

/// Middle of the clipboard on the wheel at `hub`, and the direction up it.
fn clipboard_frame(hub: Vec3) -> [Vec3; 2] {
    let axle = yoke_axle();
    let up = Vec3::X.cross(axle).normalize_or(Vec3::Z);
    [hub - axle * 0.032 + up * 0.012, up]
}

/// Printed face of the sheet on the yoke of pilot `crew` (0 the captain): its middle, half
/// width and half height, and the joints it rides on.
pub(super) fn checklist_sheet(crew: usize) -> Option<([Vec3; 3], [Wp3dControlJoint; 2])> {
    let contract = wp3d_cockpit_contract();
    let base = Vec3::from_array(*contract.control_column_bases_m.get(crew)?);
    let hub = Vec3::from_array(*contract.control_wheel_hubs_m.get(crew)?);
    let [board, up] = clipboard_frame(hub);
    // Below the clip, and just proud of the paper.
    let middle = board - yoke_axle() * 0.0050 - up * 0.006;
    Some((
        [middle, Vec3::X * 0.050, up * 0.058],
        yoke_joints(base, hub),
    ))
}

fn build_column_and_yoke(label: &str, side: f32, base: Vec3, hub: Vec3) -> Vec<Wp3dMeshPrim> {
    let axle = yoke_axle();
    let both = yoke_joints(base, hub);
    let [pitch, _] = both;

    let (boot, column_tube, collar) = build_column_assembly(base, hub, axle);
    let mut yoke_rim = MeshBuilder::new();
    let mut yoke_boss = MeshBuilder::new();
    let mut clipboard = MeshBuilder::new();
    let mut clip_metal = MeshBuilder::new();
    let mut trim_btn = MeshBuilder::new();

    build_lockheed_w_yoke(
        &mut yoke_rim,
        &mut yoke_boss,
        &mut trim_btn,
        hub,
        axle,
        side,
    );
    build_yoke_clipboard(&mut yoke_boss, &mut clipboard, &mut clip_metal, hub, axle);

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
        ctl("Column", DECK_GREY, column_tube, &[pitch]),
        ctl("ColumnHead", CONSOLE_SLATE, collar, &[pitch]),
        ctl("YokeHorns", COAMING_VINYL, yoke_rim, &both),
        ctl("YokeHub", CONSOLE_SLATE, yoke_boss, &both),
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
    collar.casting(head, Vec3::X * 0.044, Vec3::Z * 0.042, axle * 0.040, 0.010);
    collar.tube(head, hub - axle * 0.015, 0.022, 0.020, 20);
    (boot, column_tube, collar)
}

fn build_lockheed_w_yoke(
    rim: &mut MeshBuilder,
    boss: &mut MeshBuilder,
    trim_btn: &mut MeshBuilder,
    hub: Vec3,
    axle: Vec3,
    side: f32,
) {
    let up = Vec3::X.cross(axle).normalize_or(Vec3::Z);
    let hw = 7.75 * INCH_M;
    // Lockheed P-3/Electra open-top W-horn silhouette (sweeps down from hub, curves out & up).
    let raw = [
        hub + Vec3::X * (-hw * 0.96) + up * 0.092 - axle * 0.018,
        hub + Vec3::X * (-hw * 1.00) + up * 0.015 - axle * 0.024,
        hub + Vec3::X * (-hw * 0.86) - up * 0.078 - axle * 0.016,
        hub + Vec3::X * (-hw * 0.45) - up * 0.118 - axle * 0.008,
        hub - up * 0.110 - axle * 0.004,
        hub + Vec3::X * (hw * 0.45) - up * 0.118 - axle * 0.008,
        hub + Vec3::X * (hw * 0.86) - up * 0.078 - axle * 0.016,
        hub + Vec3::X * (hw * 1.00) + up * 0.015 - axle * 0.024,
        hub + Vec3::X * (hw * 0.96) + up * 0.092 - axle * 0.018,
    ];
    let smooth = fair_curve(&raw, 6);
    rim.conduit(&smooth, 0.0145, 16);
    // Tapered upper horn end caps.
    if let (Some(&left_tip), Some(&right_tip)) = (raw.first(), raw.last()) {
        rim.ellipsoid(left_tip, Vec3::splat(0.015), 12, 8);
        rim.ellipsoid(right_tip, Vec3::splat(0.015), 12, 8);
    }
    // Central vertical spoke connecting lower W-arch to the rotary hub boss.
    boss.tube(hub, hub - up * 0.112, 0.022, 0.018, 16);
    boss.casting(
        hub - axle * 0.008,
        Vec3::X * 0.042,
        up * 0.036,
        axle * 0.020,
        0.008,
    );

    // Outboard horn electric pitch-trim thumb switch + AP disconnect red button.
    let outboard = if side < 0.0 {
        hub + Vec3::X * (-hw * 0.96) + up * 0.088 - axle * 0.028
    } else {
        hub + Vec3::X * (hw * 0.96) + up * 0.088 - axle * 0.028
    };
    boss.cuboid(outboard - Vec3::splat(0.015), outboard + Vec3::splat(0.015));
    trim_btn.tube(
        outboard - axle * 0.012,
        outboard - axle * 0.022,
        0.0055,
        0.005,
        10,
    );
}

fn build_yoke_clipboard(
    boss: &mut MeshBuilder,
    paper: &mut MeshBuilder,
    clip: &mut MeshBuilder,
    hub: Vec3,
    axle: Vec3,
) {
    let [board_c, up] = clipboard_frame(hub);
    boss.slab(board_c, Vec3::X * 0.058, up * 0.072, axle * 0.003);
    paper.slab(
        board_c - axle * 0.0035,
        Vec3::X * 0.052,
        up * 0.065,
        axle * 0.001,
    );
    clip.slab(
        board_c - axle * 0.006 + up * 0.062,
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
