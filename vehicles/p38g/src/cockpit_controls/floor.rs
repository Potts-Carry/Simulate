//! On the floor: the rudder pedals sliding fore and aft with the rudder command, and
//! the fuel selector valves ahead of the seat.

use glam::Vec3;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, control};
use crate::mesh::{MeshBuilder, P38ControlJoint, P38MeshPrim, P38PartRole, fixed};

/// Lateral position of each pedal's centre, m.
const PEDAL_X: f32 = 0.15;
/// Each pedal's centre at rest.
const PEDAL_Y: f32 = 1.10;
const PEDAL_Z: f32 = -0.10;
/// Pedal travel per unit of the rudder command, m, the right pedal forward for
/// right rudder. Assumed: no source gives the travel.
const PEDAL_PER_UNIT: f32 = 0.075;
/// Backward lean of the pedal plates from vertical, rad.
const PEDAL_LEAN: f32 = 0.45;

/// The fuel selector valves' centres, on the floor ahead of the seat and left of the
/// column (P-38G photographs; which valve selects which tanks is not known).
const SELECTORS: [Vec3; 2] = [
    Vec3::new(-0.15, 0.80, -0.205),
    Vec3::new(-0.04, 0.84, -0.205),
];
const SELECTOR_RADIUS: f32 = 0.048;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = Vec::new();
    for side in [-1.0_f32, 1.0] {
        prims.extend(pedal(side));
    }
    prims.extend(fuel_selectors());
    prims
}

fn pedal(side: f32) -> Vec<P38MeshPrim> {
    let joint = [P38ControlJoint {
        channel: "yaw",
        origin_m: [0.0; 3],
        axis: [0.0, 1.0, 0.0],
        per_unit: side * PEDAL_PER_UNIT,
        rest: 0.0,
        slides: true,
    }];
    let centre = Vec3::new(side * PEDAL_X, PEDAL_Y, PEDAL_Z);
    let up = Vec3::new(0.0, -PEDAL_LEAN.sin(), PEDAL_LEAN.cos());
    let face = Vec3::new(0.0, -PEDAL_LEAN.cos(), -PEDAL_LEAN.sin());
    let mut frame = MeshBuilder::new();
    frame.slab(centre, Vec3::X * 0.052, up * 0.09, face * 0.008);
    // The pedal's arm runs forward and down to its rail at the floor.
    let foot = centre - up * 0.08 + face * 0.01;
    frame.tube(
        foot,
        Vec3::new(foot.x, PEDAL_Y + 0.16, -0.20),
        0.012,
        0.012,
        8,
    );
    // Rubber treads across the plate, and the toe-brake bar along its top.
    let mut treads = MeshBuilder::new();
    for k in -2..=2 {
        let at = centre + up * (k as f32 * 0.03) - face * 0.009;
        treads.slab(at, Vec3::X * 0.048, up * 0.006, face * 0.003);
    }
    treads.tube(
        centre + up * 0.1 - Vec3::X * 0.05,
        centre + up * 0.1 + Vec3::X * 0.05,
        0.009,
        0.009,
        8,
    );
    let name = if side < 0.0 { "Left" } else { "Right" };
    let path = format!("/P38g/CockpitInterior/RudderPedal{name}");
    vec![
        control(&path, CADMIUM, frame, &joint),
        control(&format!("{path}/Treads"), GRIP_BLACK, treads, &joint),
    ]
}

/// The selectors have no tank-selection state in the simulation to follow, so they
/// stand fixed, each pointer fore and aft.
fn fuel_selectors() -> Vec<P38MeshPrim> {
    let mut bodies = MeshBuilder::new();
    let mut pointers = MeshBuilder::new();
    for c in SELECTORS {
        bodies.tube(c - Vec3::Z * 0.02, c, SELECTOR_RADIUS, SELECTOR_RADIUS, 20);
        pointers.tube(
            c + Vec3::new(0.0, -0.038, 0.012),
            c + Vec3::new(0.0, 0.038, 0.012),
            0.008,
            0.004,
            8,
        );
        pointers.ellipsoid(c + Vec3::Z * 0.012, Vec3::new(0.014, 0.014, 0.012), 10, 6);
    }
    vec![
        fixed(
            "/P38g/CockpitInterior/FuelSelectors",
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            bodies,
        ),
        fixed(
            "/P38g/CockpitInterior/FuelSelectors/Pointers",
            P38PartRole::CabinInterior,
            CADMIUM,
            pointers,
        ),
    ]
}
