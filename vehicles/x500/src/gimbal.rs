//! Full 3-axis articulated EO/IR camera gimbal slung under the front payload rails.
//!
//! Hierarchy:
//! `/X500/Gimbal/Base` -> `/X500/Gimbal/Yaw` (Z pan, `gimbal_pan_rad`)
//!   -> `/X500/Gimbal/Roll` (Y roll, `gimbal_roll_rad`)
//!   -> `/X500/Gimbal/Pitch` (X tilt, `gimbal_tilt_rad`).

use glam::{Mat4, Vec3};

use crate::dimensions::{
    GIMBAL_PITCH_PIVOT_M, GIMBAL_ROLL_PIVOT_M, GIMBAL_YAW_PIVOT_M, RAIL_CENTER_Z_M, RAIL_HALF_X_M,
};
use crate::mesh::shapes::{chamfered_rect, rounded_rect};
use crate::mesh::{
    ANODIZED_BLACK, BAFFLE_BLACK, CARBON, COPPER, EO_GLASS, GUNMETAL, IR_GERMANIUM, LED_STATUS,
    MeshBuilder, RUBBER, SILVER_AL, X500ControlJoint, X500MeshPrim, X500PartRole, fixed,
};

fn yaw_joint() -> X500ControlJoint {
    X500ControlJoint {
        channel: "gimbal_pan",
        origin_m: GIMBAL_YAW_PIVOT_M.to_array(),
        axis: [0.0, 0.0, 1.0],
        per_unit: -1.0,
        rest: 0.0,
        slides: false,
    }
}

fn roll_joint() -> X500ControlJoint {
    X500ControlJoint {
        channel: "gimbal_roll",
        origin_m: GIMBAL_ROLL_PIVOT_M.to_array(),
        axis: [0.0, 1.0, 0.0],
        per_unit: 1.0,
        rest: 0.0,
        slides: false,
    }
}

fn pitch_joint() -> X500ControlJoint {
    X500ControlJoint {
        channel: "gimbal_tilt",
        origin_m: GIMBAL_PITCH_PIVOT_M.to_array(),
        axis: [1.0, 0.0, 0.0],
        per_unit: 1.0,
        rest: 0.0,
        slides: false,
    }
}

fn with_joints(mut prim: X500MeshPrim, joints: Vec<X500ControlJoint>) -> X500MeshPrim {
    prim.control_joints = joints;
    prim
}

/// Generates Base, Yaw, Roll, and Pitch gimbal prims with authentic joint chains.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let mut out = Vec::with_capacity(20);
    out.extend(base_prims());
    out.extend(yaw_prims());
    out.extend(roll_prims());
    out.extend(pitch_prims());
    out
}

fn base_prims() -> Vec<X500MeshPrim> {
    let y = GIMBAL_YAW_PIVOT_M.y;
    let mut rail_plate = MeshBuilder::new();
    let prof = chamfered_rect(0.036, 0.025, 0.006);
    let mut p = MeshBuilder::new();
    p.beveled_plate(&prof, -0.032, -0.027, 0.000_5);
    rail_plate.append(p, Mat4::from_translation(Vec3::new(0.0, y, 0.0)));

    // Two rail hanger clamps wrapping front 10 mm carbon payload rails.
    let mut clamps = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        clamps.tube(
            Vec3::new(sx * RAIL_HALF_X_M, y - 0.012, RAIL_CENTER_Z_M),
            Vec3::new(sx * RAIL_HALF_X_M, y + 0.012, RAIL_CENTER_Z_M),
            0.007_8,
            0.007_8,
            16,
        );
        clamps.cuboid(
            Vec3::new(sx * RAIL_HALF_X_M - 0.006, y - 0.010, -0.028),
            Vec3::new(sx * RAIL_HALF_X_M + 0.006, y + 0.010, RAIL_CENTER_Z_M),
        );
    }

    // 4 elastomeric silicone anti-vibration isolation balls.
    let mut balls = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            balls.ellipsoid(
                Vec3::new(sx * 0.020, y + sy * 0.014, -0.038_5),
                Vec3::new(0.006_8, 0.006_8, 0.006_8),
                14,
                8,
            );
        }
    }

    // Lower suspended carbon damper plate.
    let mut damper_plate = MeshBuilder::new();
    let prof2 = chamfered_rect(0.030, 0.021, 0.005);
    let mut p2 = MeshBuilder::new();
    p2.beveled_plate(&prof2, -0.048_5, -0.044_5, 0.000_4);
    damper_plate.append(p2, Mat4::from_translation(Vec3::new(0.0, y, 0.0)));

    vec![
        fixed(
            "/X500/Gimbal/Base/RailPlate",
            X500PartRole::CabinExterior,
            ANODIZED_BLACK,
            rail_plate,
        ),
        fixed(
            "/X500/Gimbal/Base/RailClamps",
            X500PartRole::CabinExterior,
            ANODIZED_BLACK,
            clamps,
        ),
        fixed(
            "/X500/Gimbal/Base/IsolationBalls",
            X500PartRole::CabinExterior,
            RUBBER,
            balls,
        ),
        fixed(
            "/X500/Gimbal/Base/DamperPlate",
            X500PartRole::CabinExterior,
            CARBON,
            damper_plate,
        ),
    ]
}

fn yaw_prims() -> Vec<X500MeshPrim> {
    let p = GIMBAL_YAW_PIVOT_M;
    let joints = vec![yaw_joint()];

    let mut motor = MeshBuilder::new();
    // Cylindrical Yaw brushless gimbal motor housing under damper plate.
    motor.tube(
        p + Vec3::Z * 0.008,
        p - Vec3::Z * 0.009,
        0.016_5,
        0.016_5,
        28,
    );
    // Horizontal yoke arm sweeping aft cleanly to carry the Roll motor.
    let arm_pts = rounded_rect(0.011, 0.028, 0.005, 3);
    let mut arm = MeshBuilder::new();
    arm.beveled_plate(&arm_pts, p.z - 0.018, p.z - 0.009, 0.000_8);
    motor.append(
        arm,
        Mat4::from_translation(Vec3::new(0.0, p.y - 0.016, 0.0)),
    );
    // Vertical drop post behind camera center down to Roll motor mount.
    motor.cuboid(
        Vec3::new(-0.011, p.y - 0.043, GIMBAL_ROLL_PIVOT_M.z - 0.011),
        Vec3::new(0.011, p.y - 0.031, p.z - 0.009),
    );

    let mut copper = MeshBuilder::new();
    copper.collar(p - Vec3::Z * 0.001, p + Vec3::Z * 0.003, 0.014, 0.016_7, 28);

    let mut trim = MeshBuilder::new();
    trim.collar(
        p - Vec3::Z * 0.009_5,
        p - Vec3::Z * 0.007_5,
        0.012,
        0.016_8,
        28,
    );

    vec![
        with_joints(
            fixed(
                "/X500/Gimbal/Yaw/MotorAndArm",
                X500PartRole::CabinExterior,
                ANODIZED_BLACK,
                motor,
            ),
            joints.clone(),
        ),
        with_joints(
            fixed(
                "/X500/Gimbal/Yaw/MotorCoilRing",
                X500PartRole::CabinExterior,
                COPPER,
                copper,
            ),
            joints.clone(),
        ),
        with_joints(
            fixed(
                "/X500/Gimbal/Yaw/TrimRing",
                X500PartRole::CabinExterior,
                SILVER_AL,
                trim,
            ),
            joints,
        ),
    ]
}

fn roll_prims() -> Vec<X500MeshPrim> {
    let p = GIMBAL_ROLL_PIVOT_M;
    let joints = vec![yaw_joint(), roll_joint()];

    let mut yoke = MeshBuilder::new();
    // Rear Roll brushless gimbal motor.
    yoke.tube(
        Vec3::new(0.0, p.y - 0.034, p.z),
        Vec3::new(0.0, p.y - 0.018, p.z),
        0.014_5,
        0.014_5,
        24,
    );
    // Horizontal cross-beam behind camera pod.
    yoke.cuboid(
        Vec3::new(-0.041, p.y - 0.031, p.z - 0.009),
        Vec3::new(0.041, p.y - 0.023, p.z + 0.009),
    );
    // Twin forward U-yoke arms cradling the camera turret on ±X.
    for sx in [-1.0_f32, 1.0] {
        yoke.cuboid(
            Vec3::new(sx * 0.034 - 0.003_2, p.y - 0.030, p.z - 0.008_5),
            Vec3::new(sx * 0.034 + 0.003_2, p.y + 0.006, p.z + 0.008_5),
        );
        // Sleek chamfered Pitch motor housing on +X and matching bearing cap on -X.
        yoke.tube(
            Vec3::new(sx * 0.031, p.y, p.z),
            Vec3::new(sx * 0.039, p.y, p.z),
            0.010_8,
            0.010_2,
            24,
        );
    }

    let mut trim = MeshBuilder::new();
    for sx in [-1.0_f32, 1.0] {
        trim.collar(
            Vec3::new(sx * 0.036_8, p.y, p.z),
            Vec3::new(sx * 0.038_4, p.y, p.z),
            0.007_8,
            0.010_7,
            24,
        );
    }
    trim.collar(
        Vec3::new(0.0, p.y - 0.022, p.z),
        Vec3::new(0.0, p.y - 0.019_5, p.z),
        0.011,
        0.014_8,
        24,
    );

    vec![
        with_joints(
            fixed(
                "/X500/Gimbal/Roll/UYoke",
                X500PartRole::CabinExterior,
                GUNMETAL,
                yoke,
            ),
            joints.clone(),
        ),
        with_joints(
            fixed(
                "/X500/Gimbal/Roll/TrimRings",
                X500PartRole::CabinExterior,
                SILVER_AL,
                trim,
            ),
            joints,
        ),
    ]
}

fn camera_body_mesh(p: Vec3, eo_c: Vec3, ir_c: Vec3) -> MeshBuilder {
    let mut body = MeshBuilder::new();
    let prof = rounded_rect(0.028, 0.022, 0.006, 4);
    let mut shell = MeshBuilder::new();
    shell.beveled_plate(&prof, -0.021, 0.021, 0.003);
    let rot = Mat4::from_translation(p) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    body.append(shell, rot);
    for sx in [-1.0_f32, 1.0] {
        body.tube(
            Vec3::new(sx * 0.027, p.y, p.z),
            Vec3::new(sx * 0.034, p.y, p.z),
            0.005_8,
            0.005_8,
            16,
        );
    }
    for k in -4_i32..=4 {
        let fx = k as f32 * 0.005_2;
        body.cuboid(
            Vec3::new(fx - 0.001_1, p.y - 0.025_5, p.z - 0.015),
            Vec3::new(fx + 0.001_1, p.y - 0.020, p.z + 0.015),
        );
    }
    body.collar(eo_c, eo_c + Vec3::Y * 0.011, 0.011_2, 0.014_4, 28);
    body.collar(ir_c, ir_c + Vec3::Y * 0.008, 0.006_2, 0.008_6, 22);
    body
}

fn pitch_prims() -> Vec<X500MeshPrim> {
    let p = GIMBAL_PITCH_PIVOT_M;
    let eo_c = Vec3::new(-0.007, p.y + 0.020, p.z);
    let ir_c = Vec3::new(0.015_5, p.y + 0.020, p.z - 0.001);
    let joints = vec![yaw_joint(), roll_joint(), pitch_joint()];
    let (body, rings, baffle, eo_glass, ir_win, led) = pitch_meshes(p, eo_c, ir_c);
    let mk = |path: &str, role, mat, mesh, dbl| {
        let mut prim = with_joints(fixed(path, role, mat, mesh), joints.clone());
        prim.double_sided = dbl;
        prim
    };
    let ext = X500PartRole::CabinExterior;
    vec![
        mk(
            "/X500/Gimbal/Pitch/CameraBody",
            ext,
            ANODIZED_BLACK,
            body,
            false,
        ),
        mk(
            "/X500/Gimbal/Pitch/LensTrimRings",
            ext,
            SILVER_AL,
            rings,
            false,
        ),
        mk(
            "/X500/Gimbal/Pitch/EoBaffle",
            ext,
            BAFFLE_BLACK,
            baffle,
            false,
        ),
        mk(
            "/X500/Gimbal/Pitch/EoGlassLens",
            X500PartRole::CabinGlass,
            EO_GLASS,
            eo_glass,
            true,
        ),
        mk(
            "/X500/Gimbal/Pitch/IrGermaniumWindow",
            ext,
            IR_GERMANIUM,
            ir_win,
            false,
        ),
        mk("/X500/Gimbal/Pitch/StatusLed", ext, LED_STATUS, led, false),
    ]
}

fn pitch_meshes(
    p: Vec3,
    eo_c: Vec3,
    ir_c: Vec3,
) -> (
    MeshBuilder,
    MeshBuilder,
    MeshBuilder,
    MeshBuilder,
    MeshBuilder,
    MeshBuilder,
) {
    let body = camera_body_mesh(p, eo_c, ir_c);
    let mut rings = MeshBuilder::new();
    rings.collar(
        eo_c + Vec3::Y * 0.009_6,
        eo_c + Vec3::Y * 0.011_3,
        0.012_2,
        0.014_5,
        28,
    );
    rings.collar(
        ir_c + Vec3::Y * 0.006_8,
        ir_c + Vec3::Y * 0.008_2,
        0.007_0,
        0.008_7,
        22,
    );
    let mut baffle = MeshBuilder::new();
    baffle.tube(
        eo_c + Vec3::Y * 0.001,
        eo_c + Vec3::Y * 0.006,
        0.011_0,
        0.011_0,
        24,
    );
    let mut eo_glass = MeshBuilder::new();
    eo_glass.ellipsoid(
        eo_c + Vec3::Y * 0.005_5,
        Vec3::new(0.011_2, 0.004_2, 0.011_2),
        24,
        10,
    );
    let mut ir_win = MeshBuilder::new();
    ir_win.tube(
        ir_c + Vec3::Y * 0.004,
        ir_c + Vec3::Y * 0.007_0,
        0.006_1,
        0.006_1,
        22,
    );
    let mut led = MeshBuilder::new();
    led.cuboid(
        Vec3::new(0.013, p.y + 0.020_5, p.z + 0.012),
        Vec3::new(0.018, p.y + 0.022_5, p.z + 0.014_5),
    );
    (body, rings, baffle, eo_glass, ir_win, led)
}
