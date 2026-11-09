//! The control column on the right of the floor, its arm running inboard to the hub,
//! and the open-top wheel the arm carries in front of the pilot.

use std::f32::consts::PI;

use glam::Vec3;

use super::{
    BOSS_BLACK, CADMIUM, CANVAS, ENAMEL_BLACK, GRIP_BLACK, GRIP_WORN, control, polyline, sweep,
    turn,
};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{MeshBuilder, P38ControlJoint, P38MeshPrim, P38PartRole, fixed};

/// Centre of the wheel's hub: on the pilot's centreline, about 0.5 m ahead of the
/// design eye and 0.26 m below it, clear of the panel's column cut-out
/// (`controls.json`, inferred from the period photographs).
pub(super) const HUB: Vec3 = Vec3::new(0.0, 0.92, 0.42);
/// Radius of the rim's centreline: the research scales the rim's outside diameter
/// to 0.38 m (±20 %) against the 3-1/8 in gauges.
const RIM_RADIUS: f32 = 0.176;
/// Half the opening at the top of the rim, from twelve o'clock, rad: the
/// G photographs show the rim open over its upper third, its ends rising to
/// the horn grips.
const RIM_GAP: f32 = 1.0;
/// Where the arm leaves the top of the column.
const COLUMN_TOP: Vec3 = Vec3::new(0.36, 0.89, 0.40);
/// Column pitch per unit of the pitch command, rad, back positive. Assumed: no
/// source gives the travel; ±0.17 rad moves the hub about ±0.09 m fore and aft.
const PITCH_PER_UNIT: f32 = 0.17;
/// Wheel roll per unit of the roll command, rad, clockwise (right) positive as the
/// pilot sees it. Assumed: no source gives the travel.
const ROLL_PER_UNIT: f32 = 1.05;

/// The ultraviolet instrument flood lamp, on the arm beside the hub and aimed up at
/// the panel: P-38H/J/L pilot's instructions (01-75FF-1) put the fluorescent
/// instrument lights there, and a period P-38G photograph shows a cylindrical unit
/// in that spot
/// (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>).
const UV_LAMP_BASE: Vec3 = Vec3::new(0.075, 0.95, 0.425);
const UV_LAMP_LENS: Vec3 = Vec3::new(0.075, 1.01, 0.455);

/// Where the ultraviolet flood lamp's lens is with the column centred, aircraft
/// frame, m.
#[must_use]
pub fn p38g_uv_flood_lamp_m() -> [f32; 3] {
    UV_LAMP_LENS.to_array()
}

fn pivot() -> Vec3 {
    Vec3::from_array(p38g_cockpit_contract().control_girder_pivot_m)
}

/// A point on the rim's centreline `angle` clockwise from twelve o'clock as the
/// pilot sees it, `inset` inside the centreline.
fn rim_point(angle: f32, inset: f32) -> Vec3 {
    let r = RIM_RADIUS - inset;
    HUB + Vec3::new(angle.sin() * r, 0.0, angle.cos() * r)
}

fn rim_arc(from: f32, to: f32) -> Vec<Vec3> {
    let steps = (((to - from) / 0.08).ceil() as usize).max(1);
    (0..=steps)
        .map(|i| rim_point(from + (to - from) * i as f32 / steps as f32, 0.0))
        .collect()
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let pitch = turn("pitch", pivot(), Vec3::X, PITCH_PER_UNIT, 0.0);
    let roll = turn("roll", HUB, Vec3::Y, ROLL_PER_UNIT, 0.0);
    let mut prims = column_prims(pitch);
    prims.extend(wheel_prims([pitch, roll]));
    prims
}

/// The column, its arm, the hub boss and the boot, pitching about the pivot.
fn column_prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let column_path = "/P38g/CockpitInterior/ControlColumn";
    let mut column = MeshBuilder::new();
    polyline(&mut column, &[pivot(), COLUMN_TOP], 0.021, 12);
    let arm_end = Vec3::new(0.03, 0.955, HUB.z);
    polyline(
        &mut column,
        &[
            COLUMN_TOP,
            COLUMN_TOP + Vec3::new(-0.04, 0.03, 0.02),
            arm_end,
        ],
        0.016,
        10,
    );
    // The lamp's housing rides the arm.
    column.tube(UV_LAMP_BASE, UV_LAMP_LENS, 0.019, 0.017, 12);

    let mut boss = MeshBuilder::new();
    // The centre boss: a dark cap over the spokes' hub, 50 mm across as the
    // photographs scale it against the 3-1/8 in cases.
    boss.tube(
        HUB + Vec3::new(0.0, -0.012, 0.0),
        HUB + Vec3::new(0.0, 0.04, 0.0),
        0.025,
        0.022,
        18,
    );
    boss.ellipsoid(
        HUB + Vec3::new(0.0, -0.012, 0.0),
        Vec3::new(0.025, 0.009, 0.025),
        18,
        6,
    );
    column.tube(
        COLUMN_TOP + Vec3::new(0.0, 0.0, -0.03),
        COLUMN_TOP + Vec3::new(0.0, 0.0, 0.022),
        0.024,
        0.024,
        12,
    );
    column.ellipsoid(
        COLUMN_TOP + Vec3::new(0.0, 0.0, 0.022),
        Vec3::new(0.024, 0.024, 0.01),
        12,
        4,
    );
    let mut boot = MeshBuilder::new();
    let p = pivot();
    boot.tube(
        p + Vec3::new(0.0, 0.0, -0.16),
        p + Vec3::new(0.0, 0.008, 0.10),
        0.07,
        0.026,
        14,
    );
    let mut mount = MeshBuilder::new();
    mount.cuboid(
        p + Vec3::new(-0.05, -0.06, -0.17),
        p + Vec3::new(0.05, 0.06, -0.12),
    );
    vec![
        control(column_path, ENAMEL_BLACK, column, &[pitch]),
        control(&format!("{column_path}/Boss"), BOSS_BLACK, boss, &[pitch]),
        control(&format!("{column_path}/Boot"), CANVAS, boot, &[pitch]),
        fixed(
            "/P38g/CockpitInterior/ControlColumnMount",
            P38PartRole::CabinInterior,
            CADMIUM,
            mount,
        ),
    ]
}

/// The rim, spokes, horns and their worn grips, rolling about the hub on the
/// pitching column.
fn wheel_prims(both: [P38ControlJoint; 2]) -> Vec<P38MeshPrim> {
    let wheel_path = "/P38g/CockpitInterior/ControlWheel";
    let mut rim = MeshBuilder::new();
    sweep(&mut rim, &rim_arc(PI * 0.5, PI * 1.5), 0.0135, Vec3::Y, 14);
    // Three spokes: across to each side and down to six o'clock.
    let mut spokes = MeshBuilder::new();
    for angle in [PI * 0.5, PI, PI * 1.5] {
        spokes.tube(
            rim_point(angle, RIM_RADIUS - 0.03),
            rim_point(angle, 0.008),
            0.0085,
            0.007,
            8,
        );
    }
    // The horns rise from the sides to the gap at the top; the rectangular switch
    // housing on the right horn carries the firing switches (01-75FF-1 figure 4).
    let mut horns = MeshBuilder::new();
    sweep(&mut horns, &rim_arc(RIM_GAP, PI * 0.5), 0.016, Vec3::Y, 14);
    sweep(
        &mut horns,
        &rim_arc(PI * 1.5, 2.0 * PI - RIM_GAP),
        0.016,
        Vec3::Y,
        14,
    );
    // Each rim end turns up into a short grip; the right grip carries the
    // rectangular switch housing the G photographs show, the left the cannon
    // trigger button on top (01-75FF-1 figure 4 item 12), and the machine-gun
    // button sits on the forward side of the right grip.
    for side in [1.0_f32, -1.0] {
        let end = rim_point(
            side * RIM_GAP + if side < 0.0 { 2.0 * PI } else { 0.0 },
            0.0,
        );
        let top = end + Vec3::new(-side * 0.006, 0.0, 0.045);
        polyline(&mut horns, &[end, top], 0.017, 12);
        horns.ellipsoid(top, Vec3::splat(0.017), 12, 6);
        if side > 0.0 {
            spokes.cuboid(
                top + Vec3::new(-0.017, -0.014, 0.008),
                top + Vec3::new(0.017, 0.018, 0.042),
            );
            spokes.tube(
                top + Vec3::new(0.0, 0.016, 0.0),
                top + Vec3::new(0.0, 0.026, 0.0),
                0.006,
                0.006,
                10,
            );
        } else {
            spokes.tube(
                top + Vec3::new(0.0, 0.0, 0.012),
                top + Vec3::new(0.0, 0.0, 0.022),
                0.007,
                0.006,
                10,
            );
        }
    }
    // Hands wear the horns' black down to the hard rubber's brown-grey at the grip.
    let mut grip_wear = MeshBuilder::new();
    for (a, b) in [(1.05_f32, 1.4_f32), (2.0 * PI - 1.4, 2.0 * PI - 1.05)] {
        sweep(&mut grip_wear, &rim_arc(a, b), 0.0163, Vec3::Y, 14);
    }

    vec![
        control(wheel_path, GRIP_BLACK, rim, &both),
        control(&format!("{wheel_path}/Spokes"), ENAMEL_BLACK, spokes, &both),
        control(&format!("{wheel_path}/Horns"), GRIP_BLACK, horns, &both),
        control(
            &format!("{wheel_path}/GripWear"),
            GRIP_WORN,
            grip_wear,
            &both,
        ),
    ]
}
