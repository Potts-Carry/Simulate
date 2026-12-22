//! Splayed carbon-fiber T-frame landing gear, CNC T-clamps, diagonal braces,
//! horizontal skids, and ribbed rubber foot caps resting flush on `Z = -0.215 m`.

use glam::Vec3;

use crate::dimensions::{
    FOOT_CAP_OD_M, LEG_Y_M, SKID_CENTER_Z_M, SKID_FRONT_Y_M, SKID_HALF_TRACK_M, SKID_REAR_Y_M,
    SKID_TUBE_OD_M,
};
use crate::mesh::{
    ANODIZED_BLACK, CARBON_TUBE, MeshBuilder, RUBBER, SILVER_AL, X500MeshPrim, X500PartRole, fixed,
};

/// Generates landing gear leg, clamp, brace, skid, and rubber end-cap prims.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let mut tubes = MeshBuilder::new();
    let mut clamps = MeshBuilder::new();
    let mut caps = MeshBuilder::new();
    let mut bolts = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        add_leg_side(&mut tubes, &mut clamps, &mut caps, &mut bolts, sx);
    }
    vec![
        fixed(
            "/X500/Gear/Skids",
            X500PartRole::GearStruts,
            CARBON_TUBE,
            tubes,
        ),
        fixed(
            "/X500/Gear/Clamps",
            X500PartRole::GearStruts,
            ANODIZED_BLACK,
            clamps,
        ),
        fixed(
            "/X500/Gear/RubberFeet",
            X500PartRole::GearStruts,
            RUBBER,
            caps,
        ),
        fixed(
            "/X500/Gear/Hardware",
            X500PartRole::GearStruts,
            SILVER_AL,
            bolts,
        ),
    ]
}

fn add_leg_side(
    tubes: &mut MeshBuilder,
    clamps: &mut MeshBuilder,
    caps: &mut MeshBuilder,
    bolts: &mut MeshBuilder,
    sx: f32,
) {
    let top = Vec3::new(sx * 0.062, LEG_Y_M, -0.001);
    let bot = Vec3::new(sx * SKID_HALF_TRACK_M, LEG_Y_M, SKID_CENTER_Z_M);
    tubes.tube(top, bot, 0.008, 0.008, 18);

    for by in [-0.056_f32, 0.036] {
        let brace_top = Vec3::new(sx * 0.056, by, -0.001);
        let brace_bot = Vec3::new(
            sx * (SKID_HALF_TRACK_M * 0.72),
            LEG_Y_M,
            SKID_CENTER_Z_M * 0.56,
        );
        tubes.tube(brace_top, brace_bot, 0.004_2, 0.004_2, 12);
        clamps.tube(
            brace_top - Vec3::Z * 0.005,
            brace_top + Vec3::Z * 0.001,
            0.006_2,
            0.006_2,
            12,
        );
    }
    clamps.cuboid(
        Vec3::new(sx * 0.062 - 0.011, LEG_Y_M - 0.013, -0.018),
        Vec3::new(sx * 0.062 + 0.011, LEG_Y_M + 0.013, 0.001),
    );
    clamps.tube(
        Vec3::new(sx * SKID_HALF_TRACK_M, LEG_Y_M - 0.020, SKID_CENTER_Z_M),
        Vec3::new(sx * SKID_HALF_TRACK_M, LEG_Y_M + 0.020, SKID_CENTER_Z_M),
        0.008_5,
        0.008_5,
        16,
    );
    clamps.tube(
        bot,
        bot + Vec3::new(-sx * 0.010, 0.0, 0.024),
        0.011_0,
        0.010_2,
        16,
    );
    bolts.tube(
        Vec3::new(
            sx * SKID_HALF_TRACK_M + sx * 0.008_5,
            LEG_Y_M,
            SKID_CENTER_Z_M,
        ),
        Vec3::new(
            sx * SKID_HALF_TRACK_M + sx * 0.011_2,
            LEG_Y_M,
            SKID_CENTER_Z_M,
        ),
        0.002_2,
        0.002_2,
        8,
    );
    tubes.tube(
        Vec3::new(sx * SKID_HALF_TRACK_M, SKID_REAR_Y_M, SKID_CENTER_Z_M),
        Vec3::new(sx * SKID_HALF_TRACK_M, SKID_FRONT_Y_M, SKID_CENTER_Z_M),
        SKID_TUBE_OD_M * 0.5,
        SKID_TUBE_OD_M * 0.5,
        16,
    );
    add_foot_caps(caps, sx);
}

fn add_foot_caps(caps: &mut MeshBuilder, sx: f32) {
    let r_cap = FOOT_CAP_OD_M * 0.5;
    let x = sx * SKID_HALF_TRACK_M;
    for end_y in [SKID_REAR_Y_M, SKID_FRONT_Y_M] {
        let sign = if end_y > 0.0 { 1.0_f32 } else { -1.0_f32 };
        caps.tube(
            Vec3::new(x, end_y - sign * 0.016, SKID_CENTER_Z_M),
            Vec3::new(x, end_y + sign * 0.008, SKID_CENTER_Z_M),
            r_cap,
            r_cap,
            18,
        );
        caps.tube(
            Vec3::new(x, end_y - sign * 0.022, SKID_CENTER_Z_M),
            Vec3::new(x, end_y - sign * 0.016, SKID_CENTER_Z_M),
            r_cap * 0.94,
            r_cap * 0.94,
            16,
        );
    }
}
