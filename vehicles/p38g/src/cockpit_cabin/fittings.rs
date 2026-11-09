//! Boxes and hardware on the walls and sills: the radio control box and the main
//! switch box, the feathering switches, the canopy latches and window cranks, the
//! spotlight, the heat knobs with their placards and the stowed surface control lock.
//!
//! Each is placed where a P-38G photograph shows it (the spotlight, the heat knobs,
//! the boxes and the lock, stencilled `SURFACE CONTROL LOCK` along the right sill) or
//! where the P-38H/J/L pilot's instructions list it (01-75FF-1 figures 4 and 7).

use glam::Vec3;

use super::{CADMIUM, CRACKLE_BLACK, PLACARD_BLACK, sill_z, wall_x};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::INSIGNIA_RED;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let interior = P38PartRole::CabinInterior;
    let (boxes, toggles) = switch_boxes();
    vec![
        fixed(
            "/P38g/CockpitInterior/SwitchBoxes",
            interior,
            CRACKLE_BLACK,
            boxes,
        ),
        fixed("/P38g/CockpitInterior/Toggles", interior, CADMIUM, toggles),
        fixed(
            "/P38g/CockpitInterior/CanopyHardware",
            interior,
            CADMIUM,
            canopy_hardware(),
        ),
        fixed(
            "/P38g/CockpitInterior/Spotlight",
            interior,
            CRACKLE_BLACK,
            spotlight(),
        ),
        fixed(
            "/P38g/CockpitInterior/Placards",
            interior,
            PLACARD_BLACK,
            placards(),
        ),
        fixed(
            "/P38g/CockpitInterior/FeatherSwitches",
            interior,
            INSIGNIA_RED,
            feather_switches(),
        ),
    ]
}

/// The radio control box on the left wall aft of the quadrant, and the main switch
/// box on the right, with their knobs and toggles.
fn switch_boxes() -> (MeshBuilder, MeshBuilder) {
    let mut boxes = MeshBuilder::new();
    let mut toggles = MeshBuilder::new();
    let radio_x = wall_x(0.10);
    boxes.cuboid(
        Vec3::new(-radio_x, 0.10, 0.20),
        Vec3::new(-radio_x + 0.075, 0.29, 0.37),
    );
    for (y, z) in [(0.15_f32, 0.32_f32), (0.24, 0.32), (0.195, 0.25)] {
        boxes.tube(
            Vec3::new(-radio_x + 0.075, y, z),
            Vec3::new(-radio_x + 0.095, y, z),
            0.012,
            0.011,
            12,
        );
    }
    let switch_x = wall_x(0.44);
    boxes.cuboid(
        Vec3::new(switch_x - 0.08, 0.44, 0.18),
        Vec3::new(switch_x, 0.72, 0.33),
    );
    for i in 0..5 {
        let base = Vec3::new(switch_x - 0.08, 0.48 + i as f32 * 0.05, 0.28);
        toggles.tube(base, base + Vec3::new(-0.025, 0.0, 0.01), 0.0035, 0.0025, 6);
        toggles.ellipsoid(
            base + Vec3::new(-0.026, 0.0, 0.01),
            Vec3::splat(0.004),
            6,
            4,
        );
    }
    (boxes, toggles)
}

/// Latches on both sills and the side windows' winding cranks.
fn canopy_hardware() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for y in [0.02_f32, 0.78] {
            let (x, sill) = (side * (wall_x(y) - 0.015), sill_z(y));
            mesh.cuboid(
                Vec3::new(x - 0.015, y - 0.03, sill),
                Vec3::new(x + 0.015, y + 0.03, sill + 0.025),
            );
            mesh.tube(
                Vec3::new(x, y, sill + 0.02),
                Vec3::new(x - side * 0.03, y - 0.05, sill + 0.03),
                0.005,
                0.005,
                6,
            );
        }
        let hub = Vec3::new(side * wall_x(0.52), 0.52, 0.40);
        let arm_end = hub + Vec3::new(-side * 0.02, 0.0, -0.06);
        mesh.tube(
            hub,
            hub - Vec3::new(side * 0.02, 0.0, 0.0),
            0.014,
            0.014,
            10,
        );
        mesh.tube(
            hub - Vec3::new(side * 0.02, 0.0, 0.0),
            arm_end,
            0.006,
            0.006,
            6,
        );
        mesh.tube(
            arm_end,
            arm_end - Vec3::new(side * 0.03, 0.0, 0.0),
            0.007,
            0.007,
            8,
        );
    }
    mesh
}

/// The spotlight on the left windshield support, the heat knobs on the forward
/// frames, and the surface control lock stowed along the right sill.
fn spotlight() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let stalk = Vec3::new(-wall_x(1.20) + 0.02, 1.20, 0.44);
    let lamp = Vec3::new(-0.40, 1.15, 0.52);
    mesh.tube(stalk, lamp, 0.006, 0.006, 6);
    mesh.tube(lamp, lamp + Vec3::new(0.01, 0.05, 0.03), 0.022, 0.024, 14);
    for side in [-1.0_f32, 1.0] {
        let base = Vec3::new(side * wall_x(1.27), 1.27, 0.38);
        mesh.tube(
            base,
            base - Vec3::new(side * 0.035, 0.0, 0.0),
            0.004,
            0.004,
            6,
        );
        mesh.tube(
            base - Vec3::new(side * 0.035, 0.0, 0.0),
            base - Vec3::new(side * 0.05, 0.0, 0.0),
            0.013,
            0.013,
            12,
        );
    }
    let (lock_x, lock_z) = (wall_x(-0.05) - 0.025, sill_z(-0.05) - 0.035);
    mesh.tube(
        Vec3::new(lock_x, -0.05, lock_z),
        Vec3::new(lock_x, 0.90, lock_z),
        0.013,
        0.013,
        10,
    );
    mesh
}

/// Placards beside the heat knobs (`GUN HEAT` left, `COCKPIT HEAT` right) and on
/// the surface control lock.
fn placards() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let wall = side * wall_x(1.27);
        let x = wall - side * 0.002;
        mesh.cuboid(
            Vec3::new(x.min(wall), 1.24, 0.33),
            Vec3::new(x.max(wall), 1.31, 0.35),
        );
    }
    // Along the lock bar's inboard face.
    let (lock_x, lock_z) = (wall_x(-0.05) - 0.025, sill_z(-0.05) - 0.035);
    mesh.cuboid(
        Vec3::new(lock_x - 0.016, 0.30, lock_z - 0.008),
        Vec3::new(lock_x - 0.0125, 0.55, lock_z + 0.008),
    );
    mesh
}

/// The two feathering switches' guards on the left console ahead of the quadrant
/// (01-75FF-1 figure 4 item 13).
fn feather_switches() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for y in [0.90_f32, 0.86] {
        mesh.cuboid(
            Vec3::new(-0.41, y - 0.015, 0.18),
            Vec3::new(-0.37, y + 0.015, 0.21),
        );
    }
    mesh
}
