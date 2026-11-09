//! The bucket seat, the parachute pack the pilot sits on, the armour plate behind
//! the seat with its headrest pad, and the seat's height lever on its right side
//! (01-75FF-1 "PILOT COMFORT (2)").
//!
//! The armour is the FS 154 plate, 3/8 in face-hardened steel. The bucket's
//! dimensions are not sourced: they are sized to a seated pilot whose eyes are on
//! the contract's design eyepoint. A leather seat cushion is not sourced either: the
//! pilot sat on a seat-type parachute pack in the bucket, drawn in canvas.

use glam::Vec3;

use super::{CADMIUM, FLOOR_Z, WORN_ALUMINIUM};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{COCKPIT_GREEN, LEATHER_BROWN};

/// 3/8 in, m.
const ARMOUR_THICKNESS: f32 = 0.0095;
/// The armour plate's forward face, m.
const ARMOUR_Y: f32 = 0.10;
/// The bucket: its width, the pan's fore and aft extent, and the pan's height.
const BUCKET_HALF_WIDTH: f32 = 0.21;
const PAN_Y: [f32; 2] = [0.14, 0.56];
const PAN_Z: f32 = -0.11;
/// Top of the seat back.
const BACK_TOP_Z: f32 = 0.40;
/// The armour plate, painted in the cockpit colour and darkened by handling.
const ARMOUR_PAINT: crate::mesh::P38Material = mat([0.058, 0.074, 0.05], 0.15, 0.7);
/// Olive canvas of the parachute pack and harness.
const CANVAS_OLIVE: crate::mesh::P38Material = mat([0.17, 0.16, 0.10], 0.0, 0.9);

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let interior = P38PartRole::CabinInterior;
    vec![
        fixed(
            "/P38g/CockpitInterior/BucketSeat",
            interior,
            COCKPIT_GREEN,
            bucket(),
        ),
        fixed(
            "/P38g/CockpitInterior/SeatArmor",
            interior,
            ARMOUR_PAINT,
            armour(),
        ),
        fixed(
            "/P38g/CockpitInterior/Headrest",
            interior,
            LEATHER_BROWN,
            headrest(),
        ),
        fixed(
            "/P38g/CockpitInterior/ParachutePack",
            interior,
            CANVAS_OLIVE,
            pack(),
        ),
        fixed(
            "/P38g/CockpitInterior/SeatHardware",
            interior,
            CADMIUM,
            hardware(),
        ),
        fixed(
            "/P38g/CockpitInterior/SeatWear",
            interior,
            WORN_ALUMINIUM,
            wear(),
        ),
    ]
}

/// Pan, back and the two sides, reclined a little.
fn bucket() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let [y0, y1] = PAN_Y;
    mesh.cuboid(
        Vec3::new(-BUCKET_HALF_WIDTH, y0, PAN_Z - 0.012),
        Vec3::new(BUCKET_HALF_WIDTH, y1, PAN_Z),
    );
    let back_bottom = Vec3::new(0.0, y0 + 0.01, PAN_Z);
    let back_top = Vec3::new(0.0, ARMOUR_Y + 0.025, BACK_TOP_Z);
    let along = (back_top - back_bottom) * 0.5;
    let face = along.cross(Vec3::X).normalize_or(Vec3::Y) * 0.006;
    mesh.slab(
        (back_bottom + back_top) * 0.5,
        Vec3::X * BUCKET_HALF_WIDTH,
        along,
        face,
    );
    for side in [-1.0_f32, 1.0] {
        let x = side * BUCKET_HALF_WIDTH;
        mesh.polygon(
            &[
                Vec3::new(x, y0, PAN_Z),
                Vec3::new(x, y1 - 0.06, PAN_Z),
                Vec3::new(x, y1 - 0.14, PAN_Z + 0.12),
                Vec3::new(x, back_top.y + 0.01, BACK_TOP_Z - 0.04),
                Vec3::new(x, back_bottom.y, PAN_Z),
            ],
            Vec3::X * side,
        );
        mesh.polygon(
            &[
                Vec3::new(x, y0, PAN_Z),
                Vec3::new(x, y1 - 0.06, PAN_Z),
                Vec3::new(x, y1 - 0.14, PAN_Z + 0.12),
                Vec3::new(x, back_top.y + 0.01, BACK_TOP_Z - 0.04),
                Vec3::new(x, back_bottom.y, PAN_Z),
            ],
            -Vec3::X * side,
        );
        // Rolled top edge of each side.
        mesh.tube(
            Vec3::new(x, y1 - 0.06, PAN_Z),
            Vec3::new(x, y1 - 0.14, PAN_Z + 0.12),
            0.008,
            0.008,
            8,
        );
        mesh.tube(
            Vec3::new(x, y1 - 0.14, PAN_Z + 0.12),
            Vec3::new(x, back_top.y + 0.01, BACK_TOP_Z - 0.04),
            0.008,
            0.008,
            8,
        );
    }
    mesh
}

/// The plate behind the seat, from the spar box to above the pilot's head.
fn armour() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.cuboid(
        Vec3::new(-0.24, ARMOUR_Y - ARMOUR_THICKNESS, -0.12),
        Vec3::new(0.24, ARMOUR_Y, 0.74),
    );
    // Its supports down to the floor.
    for x in [-0.20_f32, 0.20] {
        mesh.cuboid(
            Vec3::new(x - 0.015, ARMOUR_Y - 0.05, FLOOR_Z),
            Vec3::new(x + 0.015, ARMOUR_Y - ARMOUR_THICKNESS, 0.70),
        );
    }
    mesh
}

fn headrest() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.cuboid(
        Vec3::new(-0.10, ARMOUR_Y, 0.56),
        Vec3::new(0.10, ARMOUR_Y + 0.06, 0.71),
    );
    mesh.ellipsoid(
        Vec3::new(0.0, ARMOUR_Y + 0.06, 0.635),
        Vec3::new(0.10, 0.025, 0.075),
        16,
        8,
    );
    mesh
}

/// The seat-type parachute pack in the bucket and the back pad, the harness
/// straps over the seat's front edge.
fn pack() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let [y0, y1] = PAN_Y;
    mesh.cuboid(
        Vec3::new(-0.18, y0 + 0.03, PAN_Z),
        Vec3::new(0.18, y1 - 0.03, PAN_Z + 0.085),
    );
    mesh.ellipsoid(
        Vec3::new(0.0, (y0 + y1) * 0.5, PAN_Z + 0.08),
        Vec3::new(0.17, 0.18, 0.02),
        14,
        6,
    );
    mesh.cuboid(
        Vec3::new(-0.17, y0 + 0.012, PAN_Z + 0.09),
        Vec3::new(0.17, y0 + 0.05, 0.34),
    );
    for x in [-0.09_f32, 0.09] {
        mesh.cuboid(
            Vec3::new(x - 0.022, y1 - 0.04, PAN_Z - 0.10),
            Vec3::new(x + 0.022, y1 - 0.025, PAN_Z + 0.09),
        );
    }
    mesh
}

/// The height lever on the seat's right side and the mounting rails.
fn hardware() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let pivot = Vec3::new(BUCKET_HALF_WIDTH + 0.012, 0.42, PAN_Z + 0.02);
    mesh.tube(pivot, pivot + Vec3::new(0.01, 0.10, 0.08), 0.007, 0.006, 8);
    for x in [-0.15_f32, 0.15] {
        mesh.cuboid(
            Vec3::new(x - 0.012, PAN_Y[0], FLOOR_Z),
            Vec3::new(x + 0.012, PAN_Y[1] - 0.05, PAN_Z - 0.012),
        );
    }
    mesh
}

/// Bare metal on the bucket's front lip where legs and boots rub on entry.
fn wear() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let [_, y1] = PAN_Y;
    mesh.tube(
        Vec3::new(-BUCKET_HALF_WIDTH + 0.02, y1, PAN_Z - 0.006),
        Vec3::new(BUCKET_HALF_WIDTH - 0.02, y1, PAN_Z - 0.006),
        0.0075,
        0.0075,
        8,
    );
    mesh
}
