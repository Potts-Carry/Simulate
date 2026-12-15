//! The left console: the engine quadrant's six levers, the elevator tab wheel on the
//! console's inboard face and the landing-gear lever ahead of the quadrant.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, KNOB_IVORY, WORN_STEEL, control, sweep, turn};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed};

/// Height of the console tops above the cockpit datum, m.
pub(crate) const CONSOLE_TOP_Z: f32 = 0.18;
/// The quadrant's lever pivots: fore and aft, and height (inside its housing).
const QUADRANT_PIVOT_Y: f32 = 0.708;
const QUADRANT_PIVOT_Z: f32 = 0.205;
/// Lever length from pivot to knob centre, m.
const LEVER_LENGTH: f32 = 0.164;
/// Throttle travel per unit of the command, rad, forward (open) negative about `+X`.
/// Assumed: no source gives the quadrant's arc; 0.87 rad is a 50° sweep.
const THROTTLE_PER_UNIT: f32 = -0.87;
/// Propeller and mixture travel per unit, rad. Assumed, as for the throttles.
const SMALL_LEVER_PER_UNIT: f32 = -0.70;

/// The six levers inboard to outboard: throttles (the biggest and innermost knobs,
/// light balls), then propeller rpm, then mixture, with small dark knobs; each pair
/// left engine outboard of right.
const LEVERS: [(&str, f32, f32, f32); 6] = [
    ("throttle_right", -0.345, -0.315, THROTTLE_PER_UNIT),
    ("throttle_left", -0.364, -0.359, THROTTLE_PER_UNIT),
    ("propeller_right", -0.383, -0.394, SMALL_LEVER_PER_UNIT),
    ("propeller_left", -0.402, -0.420, SMALL_LEVER_PER_UNIT),
    ("mixture_right", -0.421, -0.446, SMALL_LEVER_PER_UNIT),
    ("mixture_left", -0.440, -0.472, SMALL_LEVER_PER_UNIT),
];

/// Centre and radius of the elevator tab wheel, standing fore and aft against the
/// console's inboard face (01-75FF-1 figure 4 item 35; P-38G photograph from the
/// right wing).
const TAB_WHEEL_CENTRE: Vec3 = Vec3::new(-0.321, 0.815, 0.092);
const TAB_WHEEL_RADIUS: f32 = 0.059;
/// Tab wheel turn per unit of the elevator trim command, rad. JSBSim's positive
/// pitch trim is nose down, which rolls the wheel's top forward (negative about
/// `+X`). Assumed: one and a half turns either way.
const TAB_WHEEL_PER_UNIT: f32 = -1.5 * TAU;

/// The gear lever's pivot, low and forward of the quadrant (01-75FF-1 figure 4
/// items 32 and 33).
const GEAR_PIVOT: Vec3 = Vec3::new(-0.372, 1.00, CONSOLE_TOP_Z + 0.01);
/// Lever swing from down (forward) to up (aft), rad. Assumed.
const GEAR_SWING: f32 = -1.2;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = quadrant();
    prims.extend(tab_wheel());
    prims.extend(gear_lever());
    prims
}

fn quadrant() -> Vec<P38MeshPrim> {
    let mut housing = MeshBuilder::new();
    housing.cuboid(
        Vec3::new(-0.458, QUADRANT_PIVOT_Y - 0.11, CONSOLE_TOP_Z),
        Vec3::new(-0.33, QUADRANT_PIVOT_Y + 0.11, CONSOLE_TOP_Z + 0.05),
    );
    // Friction and vernier knobs on the housing's outboard side (figure 4 items 18, 19).
    let mut knobs = MeshBuilder::new();
    for y in [QUADRANT_PIVOT_Y - 0.07, QUADRANT_PIVOT_Y + 0.06] {
        knobs.tube(
            Vec3::new(-0.458, y, CONSOLE_TOP_Z + 0.03),
            Vec3::new(-0.47, y, CONSOLE_TOP_Z + 0.03),
            0.011,
            0.011,
            10,
        );
    }
    let mut guides = MeshBuilder::new();
    guide_plates(&mut guides, &mut knobs);
    quadrant_edges(&mut guides, &mut knobs);
    let mut prims = vec![
        fixed(
            "/P38g/CockpitInterior/EngineQuadrant/Guides",
            P38PartRole::CabinInterior,
            CADMIUM,
            guides,
        ),
        fixed(
            "/P38g/CockpitInterior/EngineQuadrant",
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            housing,
        ),
        fixed(
            "/P38g/CockpitInterior/EngineQuadrant/Knobs",
            P38PartRole::CabinInterior,
            GRIP_BLACK,
            knobs,
        ),
    ];
    for (channel, x, tip_x, per_unit) in LEVERS {
        let pivot = Vec3::new(x, QUADRANT_PIVOT_Y, QUADRANT_PIVOT_Z);
        let joint = [turn(channel, pivot, Vec3::X, per_unit, 0.5)];
        // The handles splay above the slots so the pairs clear one another at equal settings.
        let bend = pivot + Vec3::Z * 0.082;
        let tip = pivot + Vec3::new(tip_x - x, 0.0, LEVER_LENGTH);
        let mut arm = MeshBuilder::new();
        super::polyline(&mut arm, &[pivot, bend, tip], 0.0042, 10);
        let throttle = channel.starts_with("throttle");
        let (radius, material) = if throttle {
            (0.019, KNOB_IVORY)
        } else {
            (0.011, GRIP_BLACK)
        };
        let mut knob = MeshBuilder::new();
        knob.ellipsoid(
            tip + Vec3::new(0.0, 0.0, radius * 0.7),
            Vec3::splat(radius),
            24,
            14,
        );
        let path = format!("/P38g/CockpitInterior/EngineQuadrant/{channel}");
        // Hands rub the paint off the lever just under the knob.
        let mut wear = MeshBuilder::new();
        wear.tube(tip.lerp(bend, 0.48), tip, 0.0048, 0.0048, 8);
        prims.push(control(&path, ENAMEL_BLACK, arm, &joint));
        prims.push(control(&format!("{path}/Knob"), material, knob, &joint));
        prims.push(control(&format!("{path}/Wear"), WORN_STEEL, wear, &joint));
    }
    prims
}

/// Narrow dividers and the large inboard friction disc visible from the right wing.
fn friction_axis() -> Vec3 {
    Vec3::new(-0.33, QUADRANT_PIVOT_Y - 0.006, QUADRANT_PIVOT_Z + 0.058)
}

fn guide_plates(guides: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    let origin = Vec3::new(-0.3355, QUADRANT_PIVOT_Y, QUADRANT_PIVOT_Z);
    for slot in 0..7 {
        let centre = origin - Vec3::X * (slot as f32 * 0.019);
        let at = |i: f32| {
            let a = (i - 12.0) * 0.051;
            Vec3::new(0.0, a.sin(), a.cos())
        };
        for i in 0..24 {
            let a = at(i as f32);
            let b = at(i as f32 + 1.0);
            let radial = (a + b) * 0.5;
            let tangent = (b - a) * 0.5;
            guides.slab(
                centre + radial * 0.072,
                Vec3::X * 0.002,
                tangent * 0.075,
                radial * 0.003,
            );
            enamel.slab(
                centre + radial * 0.048,
                Vec3::X * 0.0025,
                tangent * 0.069,
                radial * 0.021,
            );
        }
    }
    let centre = friction_axis();
    guides.tube(
        centre - Vec3::X * 0.006,
        centre + Vec3::X * 0.001,
        0.015,
        0.015,
        24,
    );
    guides.tube(centre, centre + Vec3::X * 0.006, 0.032, 0.032, 32);
    enamel.tube(
        centre + Vec3::X * 0.006,
        centre + Vec3::X * 0.017,
        0.026,
        0.024,
        28,
    );
    for i in 0..24 {
        let a = TAU * i as f32 / 24.0;
        let point = centre + Vec3::new(0.007, 0.025 * a.sin(), 0.025 * a.cos());
        enamel.tube(point, point + Vec3::X * 0.010, 0.0017, 0.0012, 6);
    }
    for offset in [-0.089, 0.089] {
        let base = origin + Vec3::new(0.0055, offset, 0.014);
        guides.tube(base, base + Vec3::X * 0.004, 0.005, 0.005, 10);
    }
}

fn tab_wheel() -> Vec<P38MeshPrim> {
    let joint = [turn(
        "trim_elevator",
        TAB_WHEEL_CENTRE,
        Vec3::X,
        TAB_WHEEL_PER_UNIT,
        0.0,
    )];
    let at =
        |angle: f32, r: f32| TAB_WHEEL_CENTRE + Vec3::new(0.0, angle.sin() * r, angle.cos() * r);
    let mut rim = MeshBuilder::new();
    let ring: Vec<Vec3> = (0..=48)
        .map(|i| at(i as f32 / 48.0 * TAU, TAB_WHEEL_RADIUS))
        .collect();
    sweep(&mut rim, &ring, 0.0065, Vec3::X, 10);
    for spoke in 0..3 {
        let angle = spoke as f32 / 3.0 * TAU;
        rim.tube(
            at(angle, 0.015),
            at(angle, TAB_WHEEL_RADIUS),
            0.004,
            0.004,
            6,
        );
    }
    let handle = at(TAU / 3.0, TAB_WHEEL_RADIUS);
    rim.tube(handle, handle + Vec3::X * 0.025, 0.006, 0.009, 12);
    rim.ellipsoid(handle + Vec3::X * 0.025, Vec3::splat(0.009), 12, 8);
    let mut hub = MeshBuilder::new();
    tab_bezel(&mut hub);
    hub.tube(
        TAB_WHEEL_CENTRE - Vec3::new(0.012, 0.0, 0.0),
        TAB_WHEEL_CENTRE + Vec3::new(0.008, 0.0, 0.0),
        0.017,
        0.017,
        12,
    );
    vec![
        control(
            "/P38g/CockpitInterior/ElevatorTabWheel",
            ENAMEL_BLACK,
            rim,
            &joint,
        ),
        control(
            "/P38g/CockpitInterior/ElevatorTabWheel/Hub",
            CADMIUM,
            hub,
            &joint,
        ),
    ]
}

fn gear_lever() -> Vec<P38MeshPrim> {
    let joint = [turn("gear_lever", GEAR_PIVOT, Vec3::X, GEAR_SWING, 1.0)];
    // Modelled down: forward and low.
    let tip = GEAR_PIVOT + Vec3::new(0.0, 0.075, 0.07);
    let mut arm = MeshBuilder::new();
    arm.tube(GEAR_PIVOT, tip, 0.006, 0.006, 8);
    arm.cuboid(
        GEAR_PIVOT - Vec3::new(0.012, 0.02, 0.012),
        GEAR_PIVOT + Vec3::new(0.012, 0.02, 0.012),
    );
    let mut knob = MeshBuilder::new();
    knob.ellipsoid(tip, Vec3::new(0.022, 0.016, 0.016), 14, 8);
    vec![
        control("/P38g/CockpitInterior/GearLever", CADMIUM, arm, &joint),
        control(
            "/P38g/CockpitInterior/GearLever/Knob",
            GRIP_BLACK,
            knob,
            &joint,
        ),
    ]
}

/// Rolled edges, recessed end fasteners and knurling on the friction disc.
/// The wing photographs establish the arrangement, not the thread sizes.
fn quadrant_edges(bright: &mut MeshBuilder, enamel: &mut MeshBuilder) {
    for side in [-1.0, 1.0] {
        let y = QUADRANT_PIVOT_Y + side * 0.11;
        let face = Vec3::new(-0.394, y, QUADRANT_PIVOT_Z);
        enamel.slab(face, Vec3::X * 0.060, Vec3::Y * 0.0015, Vec3::Z * 0.021);
        for edge in [-1.0, 1.0] {
            let end = face + Vec3::Z * (edge * 0.023);
            bright.tube(
                end - Vec3::X * 0.063,
                end + Vec3::X * 0.063,
                0.0019,
                0.0019,
                12,
            );
            for x in [-0.053, 0.053] {
                let pos = face + Vec3::new(x, 0.0015 * side, edge * 0.014);
                bright.ellipsoid(pos, Vec3::new(0.0032, 0.0017, 0.0032), 12, 6);
                enamel.slab(
                    pos + Vec3::Y * (0.00165 * side),
                    Vec3::X * 0.002,
                    Vec3::Y * 0.0002,
                    Vec3::Z * 0.00038,
                );
            }
        }
    }
    let hub = friction_axis();
    for i in 0..40 {
        let t = TAU * i as f32 / 40.0;
        let r = Vec3::new(0.0, t.sin(), t.cos());
        enamel.tube(
            hub + 0.006 * Vec3::X + r * 0.026,
            hub + 0.017 * Vec3::X + r * 0.024,
            0.0011,
            0.0011,
            8,
        );
    }
    bright.tube(
        hub + Vec3::X * 0.017,
        hub + Vec3::X * 0.018,
        0.006,
        0.0055,
        24,
    );
}

/// Formed spokes with a raised rolled edge on the inboard face.
fn tab_bezel(hub: &mut MeshBuilder) {
    let centre = TAB_WHEEL_CENTRE + Vec3::X * 0.005;
    let rim: Vec<_> = (0..=48)
        .map(|i| {
            let a = TAU * i as f32 / 48.0;
            centre + Vec3::new(0.0, a.sin(), a.cos()) * TAB_WHEEL_RADIUS
        })
        .collect();
    sweep(hub, &rim, 0.0024, Vec3::X, 10);
    for i in 0..3 {
        let a = TAU * i as f32 / 3.0;
        let dir = Vec3::new(0.0, a.sin(), a.cos());
        hub.slab(
            centre + dir * 0.035,
            Vec3::X * 0.002,
            dir * 0.023,
            Vec3::X.cross(dir) * 0.005,
        );
    }
    hub.tube(centre, centre + Vec3::X * 0.007, 0.009, 0.007, 8);
}
