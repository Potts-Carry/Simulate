//! Floor, side walls, their frames and stringers, the consoles and the bulkheads.

use glam::Vec3;

use super::{FLOOR_Z, WALL_X, WORN_ALUMINIUM, sill_z, wall_x};
use crate::cockpit_controls::polyline;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{COCKPIT_GREEN, WHEEL_WELL_ZINC};

/// The cockpit's fore and aft ends: the FS 88 firewall and the FS 182 radio bulkhead.
const FORWARD_Y: f32 = 1.36;
const AFT_Y: f32 = -0.92;
/// Frame pitch along the walls, m.
const FRAME_PITCH: f32 = 0.24;
/// Heights of the stringers along the walls, m.
const STRINGER_Z: [f32; 3] = [-0.02, 0.22, 0.40];
/// The consoles' extent: from the wall inboard to this, and fore and aft.
const CONSOLE_INBOARD_X: f32 = 0.29;
const CONSOLE_Y: [f32; 2] = [0.30, 1.12];
const CONSOLE_TOP_Z: f32 = 0.18;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let interior = P38PartRole::CabinInterior;
    vec![
        fixed(
            "/P38g/CockpitInterior/TubAndBulkheads",
            interior,
            COCKPIT_GREEN,
            tub(),
        ),
        fixed(
            "/P38g/CockpitInterior/WallFrames",
            interior,
            COCKPIT_GREEN,
            frames(),
        ),
        fixed(
            "/P38g/CockpitInterior/Consoles",
            interior,
            COCKPIT_GREEN,
            consoles(),
        ),
        fixed(
            "/P38g/CockpitInterior/Wear",
            interior,
            WORN_ALUMINIUM,
            wear(),
        ),
        fixed(
            "/P38g/CockpitInterior/NoseStationFrames",
            interior,
            WHEEL_WELL_ZINC,
            nose_frames(),
        ),
    ]
}

/// Stations the side walls are lofted through, aft to forward.
const WALL_STATIONS: [f32; 7] = [AFT_Y, -0.42, 0.06, 0.58, 1.0, 1.16, FORWARD_Y];

fn tub() -> MeshBuilder {
    let mut tub = MeshBuilder::new();
    tub.cuboid(
        Vec3::new(-WALL_X, AFT_Y, FLOOR_Z - 0.03),
        Vec3::new(WALL_X, FORWARD_Y, FLOOR_Z),
    );
    for side in [-1.0_f32, 1.0] {
        let rows: Vec<Vec<Vec3>> = WALL_STATIONS
            .iter()
            .map(|&y| {
                let x = side * wall_x(y);
                vec![Vec3::new(x, y, FLOOR_Z - 0.03), Vec3::new(x, y, sill_z(y))]
            })
            .collect();
        tub.loft_open(&rows, Inside::Point(Vec3::new(0.0, 0.2, 0.1)));
    }
    // FS 88 firewall, FS 132 spar carry-through under the seat, FS 182 bulkhead.
    for (y, depth) in [(FORWARD_Y, -0.04), (AFT_Y, 0.05)] {
        let (x, top) = (wall_x(y), sill_z(y));
        tub.slab(
            Vec3::new(0.0, y + depth * 0.5, (FLOOR_Z + top) * 0.5),
            Vec3::X * x,
            Vec3::Y * depth.abs() * 0.5,
            Vec3::Z * (top - FLOOR_Z) * 0.5,
        );
    }
    tub.cuboid(
        Vec3::new(-0.42, -0.02, FLOOR_Z),
        Vec3::new(0.42, 0.10, -0.12),
    );
    tub
}

/// Z-section frames down the walls at every frame station, and stringers along them.
fn frames() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let count = ((FORWARD_Y - AFT_Y) / FRAME_PITCH) as usize;
    for side in [-1.0_f32, 1.0] {
        for i in 1..count {
            let y = AFT_Y + i as f32 * FRAME_PITCH;
            let (x, top) = (side * wall_x(y), sill_z(y));
            // The frame's web, and its inner flange.
            mesh.slab(
                Vec3::new(x - side * 0.011, y, (FLOOR_Z + top) * 0.5),
                Vec3::X * 0.011,
                Vec3::Y * 0.008,
                Vec3::Z * (top - FLOOR_Z) * 0.5,
            );
            mesh.slab(
                Vec3::new(x - side * 0.022, y, (FLOOR_Z + top) * 0.5),
                Vec3::X * 0.002,
                Vec3::Y * 0.018,
                Vec3::Z * (top - FLOOR_Z) * 0.5,
            );
        }
        let along = |inset: f32, z: Option<f32>| -> Vec<Vec3> {
            WALL_STATIONS
                .iter()
                .map(|&y| {
                    let top = sill_z(y);
                    Vec3::new(
                        side * (wall_x(y) - inset),
                        y,
                        z.map_or(top, |z| z.min(top - 0.02)),
                    )
                })
                .collect()
        };
        for z in STRINGER_Z {
            polyline(&mut mesh, &along(0.008, Some(z)), 0.007, 6);
        }
        // The sill capping strip under the canopy rail.
        polyline(&mut mesh, &along(0.012, None), 0.013, 8);
    }
    mesh
}

/// Console boxes standing on the floor against each wall.
fn consoles() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (side * CONSOLE_INBOARD_X, side * wall_x(CONSOLE_Y[0]));
        let [y0, y1] = CONSOLE_Y;
        mesh.cuboid(
            Vec3::new(a.min(b), y0, FLOOR_Z),
            Vec3::new(a.max(b), y1, CONSOLE_TOP_Z),
        );
        // The rounded nosing along the console's inboard top edge.
        mesh.tube(
            Vec3::new(a, y0, CONSOLE_TOP_Z - 0.008),
            Vec3::new(a, y1, CONSOLE_TOP_Z - 0.008),
            0.01,
            0.01,
            8,
        );
    }
    mesh
}

/// Where the paint is worn through: the floor under the heels ahead of the seat,
/// and the left console's nosing under the throttle forearm.
fn wear() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        mesh.ellipsoid(
            Vec3::new(side * 0.15, 0.95, FLOOR_Z),
            Vec3::new(0.045, 0.06, 0.0012),
            16,
            4,
        );
    }
    mesh.tube(
        Vec3::new(-CONSOLE_INBOARD_X, 0.52, CONSOLE_TOP_Z - 0.008),
        Vec3::new(-CONSOLE_INBOARD_X, 0.74, CONSOLE_TOP_Z - 0.008),
        0.0105,
        0.0105,
        8,
    );
    mesh
}

/// FS 22 and FS 52 nose gun bay frames, in zinc chromate.
fn nose_frames() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.tube(
        Vec3::new(0.0, 2.98, 0.02),
        Vec3::new(0.0, 2.95, 0.02),
        0.28,
        0.28,
        14,
    );
    mesh.tube(
        Vec3::new(0.0, 2.22, 0.03),
        Vec3::new(0.0, 2.18, 0.03),
        0.44,
        0.44,
        16,
    );
    mesh
}
