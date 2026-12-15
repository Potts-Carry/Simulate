//! The rim and spoke intersection are constrained by both wing views.
//! Z-4972 and its starboard counterpart give the authored geometry at a
//! forward column setting. The lower arc is shallower than a circle
//! through both grips. Z-4986 shows the column aft with the wheel turned.
//! The pose difference constrains travel, not absolute mechanical stops.

mod pedestal;

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{CANVAS, GRIP_BLACK, GRIP_WORN, POLISHED, control, sweep, turn};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{MeshBuilder, P38ControlJoint, P38MeshPrim};

/// The open ends and lower arc in both wing views constrain the diameter
/// and forward lean together. The axle follows the normal to that plane.
const RIM_RADIUS: f32 = 0.1727;
const LOWER_ARC_RADIUS: f32 = 0.1452;
const RIM_HEIGHT: f32 = 0.0230;
const RIM_TUBE_RADIUS: f32 = 0.0086;
const RIM_LEAN: f32 = 0.2194;
fn axle() -> Vec3 {
    Vec3::new(0.0, RIM_LEAN.cos(), -RIM_LEAN.sin())
}
/// Where the hands hold the ring, clockwise from twelve, each with moulded
/// finger ridges on its inside.
const GRIPS: [(f32, f32); 2] = [(1.30, 2.04), (4.24, 4.98)];
const GRIP_RIDGES: usize = 4;
// Both rim ends stand just above the outboard ends of the upper spokes.
const RIM_START: f32 = 1.0079;
const RIM_END: f32 = TAU - RIM_START;
const ARM_ANGLE: f32 = 1.239;
/// The other two spokes, clockwise from twelve: up-left and down.
const SPOKES: [f32; 2] = [TAU - ARM_ANGLE, std::f32::consts::PI];
/// Where the arm leaves the top of the column, from the hub: forward of the
/// ring a little below the hub, over the column's foot.
const COLUMN_TOP_FROM_HUB: Vec3 = Vec3::new(0.0, 0.097, -0.015);
// An estimated linkage range that contains both photographed poses.
// Keep aerodynamic command limits independent of these visual settings.
const WING_PITCH: f32 = -0.84;
const PITCH_PER_UNIT: f32 = 0.2309;
const ROLL_PER_UNIT: f32 = 1.42;

/// The large black cylindrical housing beside the hub, its axis across the
/// aircraft: centre, half-length and radius. Read as the ultraviolet instrument
/// flood lamp the P-38H/J/L pilot's instructions (01-75FF-1) put on the column;
/// its function on the G is inferred.
const LAMP_FROM_HUB: Vec3 = Vec3::new(-0.081, 0.090, -0.008);
const LAMP_HALF_LENGTH: f32 = 0.052;
const LAMP_RADIUS: f32 = 0.039;

/// Where the ultraviolet flood lamp's lens is with the column centred, aircraft
/// frame, m: on top of the housing, aimed up at the panel.
#[must_use]
pub fn p38g_uv_flood_lamp_m() -> [f32; 3] {
    let lens = lamp_centre() + Vec3::new(0., 0.02, LAMP_RADIUS);
    (pivot() + Quat::from_rotation_x(-WING_PITCH * PITCH_PER_UNIT) * (lens - pivot())).to_array()
}

/// Wheel centre in the wing-view pose.
fn hub() -> Vec3 {
    Vec3::from_array(p38g_cockpit_contract().control_wheel_hub_m)
}

/// Centre of the housing beside the hub.
fn lamp_centre() -> Vec3 {
    hub() + LAMP_FROM_HUB
}

fn pivot() -> Vec3 {
    Vec3::from_array(p38g_cockpit_contract().control_column_base_m)
}

/// The top of the column, straight above its foot's buttock line.
pub(super) fn column_top() -> Vec3 {
    Vec3::new(pivot().x, hub().y, hub().z) + COLUMN_TOP_FROM_HUB
}

/// A point on the rim's centreline `angle` clockwise from twelve o'clock as the
/// pilot sees it, `inset` inside the centreline.
fn rim_point(angle: f32, inset: f32) -> Vec3 {
    let shape = Vec3::X * (angle.sin() * RIM_RADIUS)
        + Vec3::X.cross(axle()) * (angle.cos() * LOWER_ARC_RADIUS + RIM_HEIGHT);
    hub() + shape - shape.normalize_or(Vec3::X) * inset
}

fn rim_arc(from: f32, to: f32) -> Vec<Vec3> {
    let steps = (((to - from) / 0.042).ceil() as usize).max(1);
    (0..=steps)
        .map(|i| rim_point(from + (to - from) * i as f32 / steps as f32, 0.0))
        .collect()
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let pitch = turn("pitch", pivot(), Vec3::X, PITCH_PER_UNIT, WING_PITCH);
    let roll = turn("roll", hub(), axle(), ROLL_PER_UNIT, 0.0);
    let mut prims = column_prims(pitch);
    prims.extend(wheel_prims([pitch, roll]));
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
    pedestal::arm(&mut column, &mut metal, &mut black);
    metal.tube(
        hub() + axle() * 0.071,
        hub() + axle() * 0.026,
        0.030,
        0.030,
        40,
    );
    lamp(&mut metal, &mut black);
    vec![
        control(path, POLISHED, column, &[pitch]),
        control(&format!("{path}/Ferrules"), super::CADMIUM, metal, &[pitch]),
        control(&format!("{path}/LampHousing"), GRIP_BLACK, black, &[pitch]),
        control(
            &format!("{path}/Boot"),
            CANVAS,
            pedestal::gaiter(),
            &[pitch],
        ),
        super::fixed(
            &format!("{path}/Skirt"),
            super::P38PartRole::CabinInterior,
            CANVAS,
            pedestal::skirt(),
        ),
    ]
}

// A sequence of lands leaves the slotted button and polished boss
// legible both in the side reflections and from the pilot's eyepoint.
fn hub_stack(metal: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    let p = hub();
    let n = -axle();
    metal.revolve(
        p,
        n,
        &[
            [-0.027, 0.],
            [-0.027, 0.030],
            [-0.024, 0.034],
            [-0.018, 0.035],
            [-0.016, 0.031],
            [0.008, 0.034],
            [0.010, 0.035],
            [0.014, 0.035],
            [0.016, 0.033],
            [0.018, 0.032],
            [0.018, 0.026],
            [0.022, 0.026],
            [0.024, 0.024],
            [0.024, 0.017],
            [0.033, 0.017],
            [0.034, 0.016],
            [0.034, 0.013],
        ],
        48,
    );
    enamel.revolve(
        p,
        n,
        &[
            [-0.015, 0.034],
            [-0.013, 0.037],
            [0.005, 0.037],
            [0.008, 0.035],
            [0.008, 0.031],
            [0.007, 0.031],
        ],
        44,
    );
    enamel.tube(p + n * 0.031, p + n * 0.035, 0.014, 0.014, 32);
    metal.screw(p + n * 0.035, n, 0.011, 0.);
    for a in [0.2_f32, 2.29, 4.38] {
        let q = p + (Vec3::X * a.cos() + Vec3::X.cross(axle()) * a.sin()) * 0.029;
        metal.screw(q + n * 0.018, n, 0.0018, a * 3.1);
    }
}

fn lamp(metal: &mut MeshBuilder, body: &mut MeshBuilder) {
    let p = lamp_centre();
    let half = LAMP_HALF_LENGTH;
    let r = LAMP_RADIUS;
    body.revolve(
        p,
        Vec3::X,
        &[
            [-half, 0.001],
            [-half, r - 0.004],
            [-half + 0.006, r],
            [-half + 0.012, r],
            [-half + 0.014, r - 0.002],
            [half - 0.007, r - 0.002],
            [half - 0.005, r],
            [half, r],
            [half + 0.001, r - 0.003],
            [half + 0.001, 0.001],
        ],
        36,
    );
    let socket = p - Vec3::X * half;
    metal.revolve(
        socket,
        Vec3::NEG_X,
        &[
            [-0.005, 0.036],
            [0., 0.037],
            [0.002, 0.034],
            [0.002, 0.022],
            [0.007, 0.018],
            [0.010, 0.018],
            [0.010, 0.009],
        ],
        36,
    );
    body.tube(
        socket - Vec3::X * 0.009,
        socket - Vec3::X * 0.012,
        0.013,
        0.013,
        24,
    );
    lamp_ribs(metal);
}

/// The ring, its two spokes and the switch housing on the right, rolling about
/// the hub on the pitching column.
fn wheel_prims(both: [P38ControlJoint; 2]) -> Vec<P38MeshPrim> {
    let path = "/P38g/CockpitInterior/ControlWheel";
    let mut rim = MeshBuilder::new();
    sweep(
        &mut rim,
        &rim_arc(RIM_START, RIM_END),
        RIM_TUBE_RADIUS,
        axle(),
        14,
    );
    for end in [RIM_START, RIM_END] {
        rim.ellipsoid(rim_point(end, 0.0), Vec3::splat(RIM_TUBE_RADIUS), 12, 6);
    }
    // Finger grips moulded into the inside of the ring where each hand holds it.
    for (from, to) in GRIPS {
        for k in 0..GRIP_RIDGES {
            let angle = from + (to - from) * (k as f32 + 0.5) / GRIP_RIDGES as f32;
            rim.ellipsoid(
                rim_point(angle, RIM_TUBE_RADIUS * 0.55),
                Vec3::splat(RIM_TUBE_RADIUS * 0.75),
                10,
                6,
            );
        }
    }
    let mut spokes = MeshBuilder::new();
    let mut centre = MeshBuilder::new();
    hub_stack(&mut centre, &mut spokes);
    for angle in SPOKES.into_iter().chain([ARM_ANGLE]) {
        let line = rim_point(angle, 0.) - hub();
        let length = line.length();
        let axis = line.normalize();
        let size = if angle == std::f32::consts::PI {
            0.72
        } else {
            1.
        };
        let profile = [
            (0.024, 0.021),
            (0.032, 0.015),
            (0.046, 0.010),
            (0.064, 0.008),
            (length - 0.026, 0.0067),
            (length - 0.016, 0.0071),
            (length - 0.010, 0.009),
            (length - 0.006, 0.013),
            (length, 0.014),
        ]
        .map(|(d, r)| [d, r * size]);
        spokes.revolve(hub(), axis, &profile, 24);
    }
    // The firing switch housing on the wheel's right, beside the upper spoke
    // (01-75FF-1 figure 4 item 12; the G photographs show a rectangular box).
    let switch = rim_point(ARM_ANGLE, 0.0);
    spokes.cuboid(
        switch - Vec3::new(0.016, 0.02, 0.02),
        switch + Vec3::new(0.016, 0.012, 0.02),
    );
    // Hands polish the black where they hold the ring, either side.
    let mut grip_wear = MeshBuilder::new();
    for (a, b) in GRIPS {
        sweep(
            &mut grip_wear,
            &rim_arc(a, b),
            RIM_TUBE_RADIUS + 0.0003,
            axle(),
            14,
        );
    }
    vec![
        control(path, GRIP_BLACK, rim, &both),
        control(&format!("{path}/Boss"), super::CADMIUM, centre, &both),
        control(&format!("{path}/Spokes"), GRIP_BLACK, spokes, &both),
        control(&format!("{path}/GripWear"), GRIP_WORN, grip_wear, &both),
    ]
}

/// Narrow retaining bands and recessed screws on the lamp barrel.
fn lamp_ribs(metal: &mut MeshBuilder) {
    for sign in [-1.0, 1.0] {
        let side = Vec3::X * sign;
        let cap = lamp_centre() + side * LAMP_HALF_LENGTH;
        let bead = cap - side * 0.009;
        metal.tube(
            bead,
            bead + side * 0.0014,
            LAMP_RADIUS + 0.0006,
            LAMP_RADIUS + 0.0006,
            36,
        );
        for i in 0..6 {
            let a = TAU * i as f32 / 6.0;
            let at = cap + Vec3::new(0.0, a.sin(), a.cos()) * 0.032;
            metal.tube(at, at + side * 0.0018, 0.0025, 0.0021, 10);
        }
    }
}
