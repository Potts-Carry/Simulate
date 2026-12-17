//! The rim and spoke intersection are constrained by both wing views.
//! Z-4972 and its starboard counterpart give the authored geometry at a
//! forward column setting. The lower arc is shallower than a circle
//! through both grips. Z-4986 shows the column aft with the wheel turned.
//! The pose difference constrains travel, not absolute mechanical stops.

mod aileron;
mod boss;
pub(crate) mod cross_arm;
mod flood;
mod gaiter;
mod pedestal;
mod right_lamp;
mod rim;

use glam::{Quat, Vec3};

use super::{CANVAS, GRIP_BLACK, POLISHED, control, turn};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{MeshBuilder, P38ControlJoint, P38MeshPrim, mat};

// The fixed mounting datum is independent of the shallow dish at the rim.
const RIM_RADIUS: f32 = 0.1727;
const LOWER_ARC_RADIUS: f32 = 0.1452;
const RIM_HEIGHT: f32 = 0.0230;

const RIM_LEAN: f32 = 0.2194;
fn axle() -> Vec3 {
    Vec3::new(0.0, RIM_LEAN.cos(), -RIM_LEAN.sin())
}
const ARM_ANGLE: f32 = 1.239;
// An estimated linkage range that contains both photographed poses.
// Keep aerodynamic command limits independent of these visual settings.
const WING_PITCH: f32 = -0.84;
const PITCH_PER_UNIT: f32 = 0.2309;
const ROLL_PER_UNIT: f32 = 1.42;

/// Where the ultraviolet flood lamp's lens is with the column centred, aircraft
/// frame, m: on top of the housing, aimed up at the panel.
#[must_use]
pub fn p38g_uv_flood_lamp_m() -> [f32; 3] {
    let lens = flood::lens();
    (pivot() + Quat::from_rotation_x(-WING_PITCH * PITCH_PER_UNIT) * (lens - pivot())).to_array()
}

/// Wheel centre in the wing-view pose.
fn hub() -> Vec3 {
    Vec3::from_array(p38g_cockpit_contract().control_wheel_hub_m)
}

fn pivot() -> Vec3 {
    Vec3::from_array(p38g_cockpit_contract().control_column_base_m)
}

/// A point on the rim's centreline `angle` clockwise from twelve o'clock as the
/// pilot sees it, `inset` inside the centreline.
fn rim_point(angle: f32, inset: f32) -> Vec3 {
    let shape = Vec3::X * (angle.sin() * RIM_RADIUS)
        + Vec3::X.cross(axle()) * (angle.cos() * LOWER_ARC_RADIUS + RIM_HEIGHT);
    hub() + shape - shape.normalize_or(Vec3::X) * inset
}

pub(crate) fn pitch_joint() -> P38ControlJoint {
    turn("pitch", pivot(), Vec3::X, PITCH_PER_UNIT, WING_PITCH)
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let pitch = pitch_joint();
    let roll = turn("roll", hub(), axle(), ROLL_PER_UNIT, 0.0);
    let mut prims = column_prims(pitch);
    prims.extend(wheel_prims([pitch, roll]));
    prims.extend(aileron::prims(pitch));
    prims.extend(right_lamp::prims(pitch));
    prims.extend(flood::prims(pitch));
    prims
}

/// The column, its arm to the hub, the lamp housing and the boot, pitching
/// about the pivot at the floor.
fn column_prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let path = "/P38g/CockpitInterior/ControlColumn";
    let mut column = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut black = MeshBuilder::new();
    pedestal::upright(&mut column, &mut metal);
    let arm = cross_arm::build(pitch, &mut metal, &mut black);
    boss::spindle(&mut metal);
    vec![
        control(path, POLISHED, column, &[pitch]),
        arm,
        control(
            &format!("{path}/Arm/Ink"),
            super::KNOB_IVORY,
            cross_arm::notice::traces(),
            &[pitch],
        ),
        control(&format!("{path}/Ferrules"), super::CADMIUM, metal, &[pitch]),
        control(&format!("{path}/LampHousing"), GRIP_BLACK, black, &[pitch]),
        control(&format!("{path}/Boot"), CANVAS, gaiter::gaiter(), &[pitch]),
        super::fixed(
            &format!("{path}/Skirt"),
            super::P38PartRole::CabinInterior,
            CANVAS,
            gaiter::skirt(),
        ),
        super::fixed(
            &format!("{path}/Clamps"),
            super::P38PartRole::CabinInterior,
            super::WORN_STEEL,
            gaiter::clamps(),
        ),
    ]
}

/// The ring, its two spokes and the switch housing on the right, rolling about
/// the hub on the pitching column.
fn wheel_prims(both: [P38ControlJoint; 2]) -> Vec<P38MeshPrim> {
    let path = "/P38g/CockpitInterior/ControlWheel";
    // Z-4972 shows a dark polished ring and narrow specular bands on
    // the turned boss. The flat cover scatters more light than either.
    let rim = rim::build();
    let mut spokes = MeshBuilder::new();
    let mut centre = MeshBuilder::new();
    boss::build(&mut centre, &mut spokes);
    rim::arms(&mut spokes);

    // The firing switch housing on the wheel's right, beside the upper spoke
    // (01-75FF-1 figure 4 item 12; the G photographs show a rectangular box).
    let switch = rim_point(ARM_ANGLE, 0.0);
    spokes.cuboid(
        switch - Vec3::new(0.016, 0.02, 0.02),
        switch + Vec3::new(0.016, 0.012, 0.02),
    );
    vec![
        control(path, mat([0.006, 0.0055, 0.005], 0., 0.16), rim, &both),
        control(
            &format!("{path}/Boss"),
            mat([0.42, 0.407, 0.389], 0.95, 0.232),
            centre,
            &both,
        ),
        control(&format!("{path}/Spokes"), GRIP_BLACK, spokes, &both),
    ]
}
