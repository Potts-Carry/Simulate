//! The control column standing on the floor ahead of the seat, right of the
//! pilot's right knee, its arm reaching down and inboard to the hub, and the
//! open-top wheel the arm carries in front of the pilot. Lockheed's negative Z-4972 is the primary evidence for every
//! shape here
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>):
//! a polished column with a large white canvas boot at the floor, a black
//! three-spoke ring, a polished hub boss, and a large black cylindrical housing
//! beside the hub. Sizes are scaled from that photograph against the 3-1/8 in
//! instrument cases, about 15 % uncertain.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{CANVAS, GRIP_BLACK, GRIP_WORN, POLISHED, control, polyline, sweep, turn};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder, P38ControlJoint, P38MeshPrim};

/// The open ends and lower arc in both wing views constrain the diameter
/// and forward lean together. The axle follows the normal to that plane.
const RIM_RADIUS: f32 = 0.164;
const RIM_TUBE_RADIUS: f32 = 0.010;
const RIM_LEAN: f32 = 0.14;
fn axle() -> Vec3 {
    Vec3::new(0.0, RIM_LEAN.cos(), -RIM_LEAN.sin())
}
/// Where the hands hold the ring, clockwise from twelve, each with moulded
/// finger ridges on its inside.
const GRIPS: [(f32, f32); 2] = [(1.68, 2.19), (4.37, 4.99)];
const GRIP_RIDGES: usize = 4;
// Both rim ends stand just above the outboard ends of the upper spokes.
const RIM_START: f32 = 1.105;
const RIM_END: f32 = TAU - RIM_START;
const ARM_ANGLE: f32 = 1.31;
/// The other two spokes, clockwise from twelve: up-left and down.
const SPOKES: [f32; 2] = [TAU - ARM_ANGLE, std::f32::consts::PI];
/// Where the arm leaves the top of the column, from the hub: forward of the
/// ring a little below the hub, over the column's foot.
const COLUMN_TOP_FROM_HUB: Vec3 = Vec3::new(0.0, 0.072, -0.028);
/// Radius of the column tube: about two thirds as wide as a 3-1/8 in bezel
/// beside it in Z-4972, so about 50 mm across. The two are at different
/// ranges from a camera that is not solved, so this is good to a third.
const COLUMN_RADIUS: f32 = 0.025;
/// Column pitch per unit of the pitch command, rad, back positive. Assumed: no
/// source gives the travel; ±0.17 rad moves the hub about ±0.11 m fore and aft.
const PITCH_PER_UNIT: f32 = 0.17;
/// Wheel roll per unit of the roll command, rad, clockwise (right) positive as the
/// pilot sees it. Assumed: no source gives the travel.
const ROLL_PER_UNIT: f32 = 1.05;

/// The large black cylindrical housing beside the hub, its axis across the
/// aircraft: centre, half-length and radius. Read as the ultraviolet instrument
/// flood lamp the P-38H/J/L pilot's instructions (01-75FF-1) put on the column;
/// its function on the G is inferred.
const LAMP_FROM_HUB: Vec3 = Vec3::new(-0.087, 0.081, -0.010);
const LAMP_HALF_LENGTH: f32 = 0.067;
const LAMP_RADIUS: f32 = 0.045;

/// Where the ultraviolet flood lamp's lens is with the column centred, aircraft
/// frame, m: on top of the housing, aimed up at the panel.
#[must_use]
pub fn p38g_uv_flood_lamp_m() -> [f32; 3] {
    (lamp_centre() + Vec3::new(0.0, 0.02, LAMP_RADIUS)).to_array()
}

/// Centre of the wheel's hub, column centred.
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
    let r = RIM_RADIUS - inset;
    hub() + Vec3::X * (angle.sin() * r) + Vec3::X.cross(axle()) * (angle.cos() * r)
}

fn rim_arc(from: f32, to: f32) -> Vec<Vec3> {
    let steps = (((to - from) / 0.08).ceil() as usize).max(1);
    (0..=steps)
        .map(|i| rim_point(from + (to - from) * i as f32 / steps as f32, 0.0))
        .collect()
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let pitch = turn("pitch", pivot(), Vec3::X, PITCH_PER_UNIT, 0.0);
    let roll = turn("roll", hub(), axle(), ROLL_PER_UNIT, 0.0);
    let mut prims = column_prims(pitch);
    prims.extend(wheel_prims([pitch, roll]));
    prims
}

/// The column, its arm to the hub, the lamp housing and the boot, pitching
/// about the pivot at the floor.
fn column_prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let path = "/P38g/CockpitInterior/ControlColumn";
    let p = pivot();
    let mut column = MeshBuilder::new();
    polyline(&mut column, &[p, column_top()], COLUMN_RADIUS, 16);
    column.ellipsoid(column_top(), Vec3::splat(COLUMN_RADIUS * 1.1), 14, 8);
    upright_rivets(&mut column, p);
    // The polished hub boss, about 60 mm across.
    column.tube(
        hub() - axle() * 0.015,
        hub() + axle() * 0.080,
        0.03,
        0.026,
        18,
    );
    column.ellipsoid(hub() - axle() * 0.015, Vec3::new(0.03, 0.01, 0.03), 18, 6);
    let mut housing = MeshBuilder::new();
    housing.tube(
        hub() - 0.027 * axle(),
        hub() - 0.028 * axle(),
        0.013,
        0.013,
        32,
    );
    column.slab(
        hub() - 0.028 * axle(),
        Vec3::X * 0.012,
        Vec3::Y * 0.001,
        Vec3::Z * 0.0012,
    );
    let along = Vec3::X * LAMP_HALF_LENGTH;
    housing.tube(
        lamp_centre() - along,
        lamp_centre() + along,
        LAMP_RADIUS,
        LAMP_RADIUS,
        20,
    );
    // The heavy box-section arm from the column's head inboard to the hub,
    // black like the housing, and the switch plate on its aft face: Z-4986
    // shows both from behind the wheel.
    let (head, hub) = (column_top(), hub() + Vec3::new(0.0, 0.064, 0.0));
    let reach = 0.5 * (head - hub);
    let across = reach.cross(Vec3::Y).normalize_or(Vec3::Z);
    housing.slab(hub + reach, reach, Vec3::Y * 0.022, across * 0.032);
    housing.slab(
        hub + reach * 1.1 - Vec3::Y * 0.024,
        reach.normalize_or(Vec3::X) * 0.045,
        Vec3::Y * 0.002,
        across * 0.022,
    );
    // The large canvas boot over the floor opening, 0.18 m across at the floor.
    let mut boot = MeshBuilder::new();
    boot_folds(&mut boot, p);
    vec![
        control(path, POLISHED, column, &[pitch]),
        control(
            &format!("{path}/Ferrules"),
            super::CADMIUM,
            ferrules(),
            &[pitch],
        ),
        control(
            &format!("{path}/LampHousing"),
            GRIP_BLACK,
            housing,
            &[pitch],
        ),
        control(&format!("{path}/Boot"), CANVAS, boot, &[pitch]),
    ]
}

fn upright_rivets(column: &mut MeshBuilder, p: Vec3) {
    // Z-4972 shows two rows of rivets down the aft face of the upright.
    let axis = column_top() - p;
    for row in 0..8 {
        let mid = column_top() - axis.normalize() * (0.044 + 0.033 * row as f32);
        for side in [-1.0, 1.0] {
            let normal = Vec3::new(side * 0.59, -0.807, 0.0);
            column.ellipsoid(
                mid + normal * (COLUMN_RADIUS - 0.0006),
                Vec3::splat(0.0022),
                10,
                6,
            );
        }
    }
}

/// The canvas boot over the floor opening: about 0.18 m across at the floor,
/// gathered to the column, slack canvas hanging in folds.
fn boot_folds(mesh: &mut MeshBuilder, pivot: Vec3) {
    const FOLDS: f32 = 7.0;
    const SIDES: usize = 42;
    let rings: Vec<Vec<Vec3>> = (0..=6)
        .map(|k| {
            let t = k as f32 / 6.0;
            let z = -0.02 + t * 0.24;
            // Wide and deeply folded at the floor, tight at the collar.
            let radius = 0.09 + (COLUMN_RADIUS + 0.006 - 0.09) * t.powf(0.7);
            let fold = 0.018 * (1.0 - t) * (1.0 + 0.4 * (t * 9.0).sin());
            (0..SIDES)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / SIDES as f32;
                    let r = radius + fold * (FOLDS * a + 1.3 * t).sin();
                    let axis = column_top() - pivot;
                    pivot + axis * (z / axis.z) + Vec3::new(a.cos() * r, a.sin() * r, 0.0)
                })
                .collect()
        })
        .collect();
    mesh.loft(&rings, true, Inside::Axis);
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
    for angle in SPOKES.into_iter().chain([ARM_ANGLE]) {
        spokes.tube(
            rim_point(angle, RIM_RADIUS - 0.028),
            rim_point(angle, 0.008),
            0.010,
            0.0065,
            16,
        );
        spokes.tube(
            rim_point(angle, RIM_RADIUS - 0.025),
            rim_point(angle, RIM_RADIUS - 0.052),
            0.017,
            0.010,
            20,
        );
        spokes.tube(
            rim_point(angle, 0.031),
            rim_point(angle, 0.0),
            0.008,
            0.014,
            20,
        );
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
        control(&format!("{path}/Spokes"), GRIP_BLACK, spokes, &both),
        control(&format!("{path}/GripWear"), GRIP_WORN, grip_wear, &both),
    ]
}

/// Machined rings break the reflection across the hub and lamp end caps.
/// The narrow band at the floor cinches the canvas around the sloping tube.
fn ferrules() -> MeshBuilder {
    let mut metal = MeshBuilder::new();
    let boss = hub();
    for (start, end, radius) in [
        (0.009, 0.015, 0.033),
        (0.016, 0.023, 0.025),
        (0.023, 0.027, 0.018),
    ] {
        metal.tube(
            boss - axle() * start,
            boss - axle() * end,
            radius,
            radius - 0.001,
            32,
        );
    }
    for side in [-1.0, 1.0] {
        let along = Vec3::X * side;
        let edge = lamp_centre() + along * LAMP_HALF_LENGTH;
        metal.tube(
            edge - along * 0.005,
            edge - along * 0.001,
            LAMP_RADIUS + 0.0008,
            LAMP_RADIUS + 0.0008,
            32,
        );
        metal.tube(edge, edge + along * 0.003, 0.019, 0.018, 20);
    }
    lamp_ribs(&mut metal);
    let axis = column_top() - pivot();
    let collar = pivot() + axis * (0.219 / axis.z);
    metal.tube(
        collar - Vec3::Z * 0.005,
        collar + Vec3::Z * 0.002,
        0.034,
        0.033,
        32,
    );
    for i in 0..7 {
        let at = pivot() + axis * (0.40 + i as f32 * 0.078) - Vec3::Y * COLUMN_RADIUS;
        metal.ellipsoid(at, Vec3::splat(0.0036), 10, 6);
    }
    let root = boss + 0.064 * Vec3::Y;
    let along = column_top() - root;
    let across = along.cross(Vec3::Y).normalize();
    let plate = root + 0.55 * along - 0.026 * Vec3::Y;
    for end in [-1.0, 1.0] {
        for edge in [-1.0, 1.0] {
            let at = plate + along.normalize() * (0.039 * end) + across * (0.017 * edge);
            metal.ellipsoid(at, Vec3::new(0.0028, 0.0014, 0.0028), 12, 6);
        }
        let at = boss - axle() * 0.015 + Vec3::X * (0.029 * end);
        metal.tube(at, at - Vec3::Y * 0.002, 0.0026, 0.0025, 10);
    }
    metal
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
