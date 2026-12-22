//! Dual chamfered carbon-fiber center plates, integrated PDB, CNC hex standoffs,
//! M3 fasteners, under-frame payload rails, and 4S LiPo battery pack.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::dimensions::{
    BOTTOM_PLATE_THICKNESS_M, PLATE_HALF_M, RAIL_CENTER_Z_M, RAIL_FRONT_Y_M, RAIL_HALF_X_M,
    RAIL_OD_M, RAIL_REAR_Y_M, TOP_PLATE_BOTTOM_Z_M, TOP_PLATE_TOP_Z_M,
};
use crate::mesh::shapes::chamfered_rect;
use crate::mesh::{
    ANODIZED_BLACK, CARBON, CARBON_TUBE, COPPER, LIPO_WRAP, MeshBuilder, PDB_GREEN, POLYMER,
    SAFETY_ORANGE, SILVER_AL, VELCRO, X500MeshPrim, X500PartRole, XT60_YELLOW, fixed,
};

/// Generates center frame, PDB, hardware, rails, and 4S LiPo pack prims.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let f = |path, mat, mesh| fixed(path, X500PartRole::CabinExterior, mat, mesh);
    vec![
        f(
            "/X500/Frame/BottomPlate",
            CARBON,
            center_plate(0.0, BOTTOM_PLATE_THICKNESS_M, PLATE_HALF_M, 0.032),
        ),
        f("/X500/Frame/TopPlate", CARBON, top_plate()),
        f("/X500/Frame/Pdb", PDB_GREEN, pdb_board()),
        f("/X500/Frame/PdbCopper", COPPER, pdb_copper_pads()),
        f("/X500/Frame/Standoffs", ANODIZED_BLACK, standoffs()),
        f("/X500/Frame/Fasteners", SILVER_AL, fasteners()),
        f("/X500/Frame/PayloadRails", CARBON_TUBE, payload_rails()),
        f("/X500/Frame/RailClamps", ANODIZED_BLACK, rail_clamps()),
        f("/X500/Frame/BatteryTray", CARBON, battery_tray()),
        f("/X500/Power/LipoPack", LIPO_WRAP, lipo_pack()),
        f("/X500/Power/LipoAccent", SAFETY_ORANGE, lipo_accent()),
        f("/X500/Power/LipoStraps", VELCRO, lipo_straps()),
        f("/X500/Power/Xt60Connectors", XT60_YELLOW, xt60_connectors()),
        f("/X500/Power/PowerLeads", POLYMER, power_leads()),
    ]
}

fn center_plate(z0: f32, z1: f32, half: f32, chamfer: f32) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let profile = chamfered_rect(half, half, chamfer);
    mesh.beveled_plate(&profile, z0, z1, 0.000_4);
    mesh
}

fn top_plate() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let profile = chamfered_rect(PLATE_HALF_M * 0.90, PLATE_HALF_M * 0.98, 0.028);
    mesh.beveled_plate(&profile, TOP_PLATE_BOTTOM_Z_M, TOP_PLATE_TOP_Z_M, 0.000_35);
    mesh
}

fn pdb_board() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let profile = chamfered_rect(0.052, 0.052, 0.012);
    mesh.beveled_plate(&profile, 0.005_5, 0.007_5, 0.000_2);
    mesh
}

fn pdb_copper_pads() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            let cx = sx * 0.030;
            let cy = sy * 0.030;
            mesh.cuboid(
                Vec3::new(cx - 0.006, cy - 0.004, 0.007_4),
                Vec3::new(cx + 0.006, cy + 0.004, 0.008_4),
            );
        }
    }
    mesh
}

fn standoffs() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let ring = [
        (0.054, 0.018),
        (0.054, -0.018),
        (-0.054, 0.018),
        (-0.054, -0.018),
        (0.024, 0.060),
        (-0.024, 0.060),
        (0.024, -0.060),
        (-0.024, -0.060),
    ];
    for (x, y) in ring {
        // Knurled/hex anodized aluminum spacer between bottom and top plate.
        mesh.tube(
            Vec3::new(x, y, BOTTOM_PLATE_THICKNESS_M),
            Vec3::new(x, y, TOP_PLATE_BOTTOM_Z_M),
            0.003_8,
            0.003_8,
            6,
        );
    }
    // PDB nylon/aluminum short standoffs.
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            let p = Vec3::new(sx * 0.022, sy * 0.022, BOTTOM_PLATE_THICKNESS_M);
            mesh.tube(p, p + Vec3::Z * 0.003_8, 0.002_6, 0.002_6, 6);
        }
    }
    mesh
}

fn fasteners() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let ring = [
        (0.054, 0.018),
        (0.054, -0.018),
        (-0.054, 0.018),
        (-0.054, -0.018),
        (0.024, 0.060),
        (-0.024, 0.060),
        (0.024, -0.060),
        (-0.024, -0.060),
    ];
    for (x, y) in ring {
        mesh.tube(
            Vec3::new(x, y, TOP_PLATE_TOP_Z_M),
            Vec3::new(x, y, TOP_PLATE_TOP_Z_M + 0.002_2),
            0.002_7,
            0.002_6,
            10,
        );
        mesh.tube(
            Vec3::new(x, y, -0.002_2),
            Vec3::new(x, y, 0.0),
            0.002_6,
            0.002_7,
            10,
        );
    }
    // Rail clamp pinch screws.
    for sx in [-1.0_f32, 1.0] {
        for y in [-0.048_f32, 0.048] {
            let base = Vec3::new(sx * (RAIL_HALF_X_M + 0.008), y, RAIL_CENTER_Z_M);
            mesh.tube(base, base + Vec3::X * sx * 0.002_4, 0.002_2, 0.002_2, 8);
        }
    }
    mesh
}

fn payload_rails() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let r = RAIL_OD_M * 0.5;
    for sx in [-1.0_f32, 1.0] {
        let x = sx * RAIL_HALF_X_M;
        mesh.tube(
            Vec3::new(x, RAIL_REAR_Y_M, RAIL_CENTER_Z_M),
            Vec3::new(x, RAIL_FRONT_Y_M, RAIL_CENTER_Z_M),
            r,
            r,
            18,
        );
    }
    mesh
}

fn rail_clamps() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        let x = sx * RAIL_HALF_X_M;
        for y in [-0.048_f32, 0.048] {
            // Vertical riser joining rail clamp cleanly to bottom plate underside.
            mesh.cuboid(
                Vec3::new(x - 0.007, y - 0.008, RAIL_CENTER_Z_M),
                Vec3::new(x + 0.007, y + 0.008, 0.0),
            );
            // Machined clamp collar wrapping the 10 mm rail tube.
            mesh.tube(
                Vec3::new(x, y - 0.009, RAIL_CENTER_Z_M),
                Vec3::new(x, y + 0.009, RAIL_CENTER_Z_M),
                0.008_2,
                0.008_2,
                16,
            );
        }
        // Molded end caps sealing both ends of each payload rail.
        for (ey, sign) in [(RAIL_REAR_Y_M, -1.0_f32), (RAIL_FRONT_Y_M, 1.0)] {
            mesh.tube(
                Vec3::new(x, ey - sign * 0.002, RAIL_CENTER_Z_M),
                Vec3::new(x, ey + sign * 0.004, RAIL_CENTER_Z_M),
                0.006_2,
                0.005_4,
                14,
            );
        }
    }
    mesh
}

fn battery_tray() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let tray_plate = chamfered_rect(0.036, 0.068, 0.008);
    let mut plate = MeshBuilder::new();
    plate.beveled_plate(&tray_plate, -0.029, -0.026, 0.000_3);
    mesh.append(
        plate,
        glam::Mat4::from_translation(Vec3::new(0.0, -0.026, 0.0)),
    );
    mesh
}

fn lipo_pack() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // 4S 5000 mAh hard-case pack: 44 x 138 x 38 mm, mounted aft to clear gimbal.
    let profile = crate::mesh::shapes::rounded_rect(0.022, 0.069, 0.005, 3);
    let mut pack = MeshBuilder::new();
    pack.beveled_plate(&profile, -0.067, -0.029, 0.002_6);
    mesh.append(
        pack,
        glam::Mat4::from_translation(Vec3::new(0.0, -0.028, 0.0)),
    );
    mesh
}

fn lipo_accent() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Crisp orange trim band wrapping mid-pack for authentic LiPo contrast.
    let profile = crate::mesh::shapes::rounded_rect(0.022_3, 0.010, 0.004_8, 3);
    let mut band = MeshBuilder::new();
    band.beveled_plate(&profile, -0.066_2, -0.029_8, 0.000_5);
    mesh.append(
        band,
        glam::Mat4::from_translation(Vec3::new(0.0, -0.056, 0.0)),
    );
    mesh
}

fn lipo_straps() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for y in [-0.044_f32, -0.004] {
        let profile = crate::mesh::shapes::rounded_rect(0.023_4, 0.007_0, 0.004_5, 3);
        let mut strap = MeshBuilder::new();
        strap.beveled_plate(&profile, -0.068_2, -0.026_0, 0.000_5);
        mesh.append(strap, glam::Mat4::from_translation(Vec3::new(0.0, y, 0.0)));
    }
    mesh
}

fn xt60_connectors() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Main XT60 plug pair tucked cleanly at rear of battery pack -> PDB cavity.
    mesh.cuboid(
        Vec3::new(-0.008_5, -0.106, -0.044),
        Vec3::new(0.008_5, -0.095, -0.032),
    );
    mesh.cuboid(
        Vec3::new(-0.007, -0.072, 0.004_0),
        Vec3::new(0.007, -0.058, 0.012_5),
    );
    mesh
}

fn power_leads() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Curved silicone power lead sweeping from XT60 battery end up to PDB rear.
    let segs = 12_usize;
    let mut prev = Vec3::new(0.0, -0.105, -0.038);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let a = t * TAU * 0.5;
        let next = Vec3::new(
            0.0,
            -0.096 - a.sin() * 0.022,
            -0.038 + (1.0 - a.cos()) * 0.023,
        );
        mesh.tube(prev, next, 0.003_2, 0.003_2, 10);
        prev = next;
    }
    mesh
}
