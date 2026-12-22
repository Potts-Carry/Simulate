//! Four 16 mm woven carbon-fiber diagonal arms, dual CNC clamps, BLHeli-S 20A
//! ESC modules, braided motor phase leads, CNC motor mounts, and orientation LEDs.

use glam::Vec3;

use crate::dimensions::{
    ARM_CENTER_Z_M, ARM_RADIUS_M, ARM_TUBE_OD_M, BOTTOM_PLATE_THICKNESS_M, ROTOR_SPECS,
    TOP_PLATE_BOTTOM_Z_M,
};
use crate::mesh::shapes::chamfered_rect;
use crate::mesh::{
    ANODIZED_BLACK, CARBON_TUBE, LED_FRONT, LED_REAR, MeshBuilder, POLYMER, SILVER_AL, WIRE_BLUE,
    WIRE_RED, X500MeshPrim, X500PartRole, fixed,
};

/// Generates arm tube, clamp, ESC, wiring, motor mount, and LED prims.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let mut tubes = MeshBuilder::new();
    let mut clamps = MeshBuilder::new();
    let mut bolts = MeshBuilder::new();
    let mut escs = MeshBuilder::new();
    let mut heatsinks = MeshBuilder::new();
    let mut wires_blk = MeshBuilder::new();
    let mut wires_red = MeshBuilder::new();
    let mut wires_blu = MeshBuilder::new();
    let mut leds_front = MeshBuilder::new();
    let mut leds_rear = MeshBuilder::new();

    for spec in ROTOR_SPECS {
        let dir = spec.arm_dir();
        let side = Vec3::new(-dir.y, dir.x, 0.0);
        let p_in = dir * 0.056 + Vec3::Z * ARM_CENTER_Z_M;
        let p_out = dir * ARM_RADIUS_M + Vec3::Z * ARM_CENTER_Z_M;
        tubes.tube(p_in, p_out, ARM_TUBE_OD_M * 0.5, ARM_TUBE_OD_M * 0.5, 22);
        add_arm_clamps(&mut clamps, &mut bolts, dir, side);
        add_motor_mount(&mut clamps, &mut bolts, dir, side);
        add_esc_and_wires(
            &mut escs,
            &mut heatsinks,
            (&mut wires_blk, &mut wires_red, &mut wires_blu),
            dir,
            side,
        );
        let led_pos = dir * (ARM_RADIUS_M - 0.008) + Vec3::Z * (ARM_CENTER_Z_M - 0.014_5);
        let target = if spec.sy > 0.0 {
            &mut leds_front
        } else {
            &mut leds_rear
        };
        target.slab(led_pos, side * 0.013, dir * 0.005_5, Vec3::Z * 0.002_8);
    }
    let f = |p, m, mesh| fixed(p, X500PartRole::CabinExterior, m, mesh);
    vec![
        f("/X500/Arms/CarbonTubes", CARBON_TUBE, tubes),
        f("/X500/Arms/CncClamps", ANODIZED_BLACK, clamps),
        f("/X500/Arms/Hardware", SILVER_AL, bolts),
        f("/X500/Arms/EscModules", POLYMER, escs),
        f("/X500/Arms/EscHeatsinks", SILVER_AL, heatsinks),
        f("/X500/Arms/PhaseWiresBlack", POLYMER, wires_blk),
        f("/X500/Arms/PhaseWiresRed", WIRE_RED, wires_red),
        f("/X500/Arms/PhaseWiresBlue", WIRE_BLUE, wires_blu),
        f("/X500/Lights/FrontLeds", LED_FRONT, leds_front),
        fixed(
            "/X500/Lights/RearStrobe",
            X500PartRole::BeaconLight,
            LED_REAR,
            leds_rear,
        ),
    ]
}

fn add_arm_clamps(clamps: &mut MeshBuilder, bolts: &mut MeshBuilder, dir: Vec3, side: Vec3) {
    for r in [0.064_f32, 0.088] {
        let c = dir * r + Vec3::Z * ARM_CENTER_Z_M;
        // Saddle block spanning from bottom plate up to top plate.
        clamps.slab(
            c,
            side * 0.012_5,
            dir * 0.006_5,
            Vec3::Z * ((TOP_PLATE_BOTTOM_Z_M - BOTTOM_PLATE_THICKNESS_M) * 0.5),
        );
        // Cylindrical collar around tube.
        clamps.tube(c - dir * 0.007, c + dir * 0.007, 0.010_8, 0.010_8, 18);
        // Vertical M3 clamp screws on both sides of the arm.
        for s in [-1.0_f32, 1.0] {
            let b0 = c + side * s * 0.010_5 + Vec3::Z * (TOP_PLATE_BOTTOM_Z_M - ARM_CENTER_Z_M);
            bolts.tube(b0, b0 + Vec3::Z * 0.003_6, 0.002_1, 0.002_1, 8);
        }
    }
}

fn add_motor_mount(clamps: &mut MeshBuilder, bolts: &mut MeshBuilder, dir: Vec3, side: Vec3) {
    let hub_arm = dir * ARM_RADIUS_M + Vec3::Z * ARM_CENTER_Z_M;
    // Clamp collar securing mount plate around the end of the 16 mm carbon arm.
    clamps.tube(
        hub_arm - dir * 0.022,
        hub_arm + dir * 0.006,
        0.011_2,
        0.011_2,
        20,
    );
    // Upper octagonal CNC motor mount plate (sits cleanly under 2216 motor base).
    let mut plate = MeshBuilder::new();
    let profile = chamfered_rect(0.022, 0.022, 0.007);
    plate.beveled_plate(&profile, 0.025_2, 0.028_8, 0.000_5);
    let rot_z = dir.y.atan2(dir.x);
    let xf =
        glam::Mat4::from_translation(Vec3::new(dir.x * ARM_RADIUS_M, dir.y * ARM_RADIUS_M, 0.0))
            * glam::Mat4::from_rotation_z(rot_z);
    clamps.append(plate, xf);

    // Lower LED housing bracket.
    clamps.slab(
        hub_arm - dir * 0.008 - Vec3::Z * 0.011_5,
        side * 0.015,
        dir * 0.009,
        Vec3::Z * 0.003,
    );

    // 4x M3 motor mounting socket screws peeking cleanly on the motor base rim.
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            let p = dir * ARM_RADIUS_M + dir * sy * 0.009 + side * sx * 0.009;
            bolts.tube(
                p + Vec3::Z * 0.023_0,
                p + Vec3::Z * 0.025_5,
                0.001_9,
                0.001_9,
                8,
            );
        }
    }
    // Side pinch screw on motor mount collar.
    for r in [-0.017_f32, -0.008] {
        let p = hub_arm + dir * r + side * 0.011;
        bolts.tube(p, p + side * 0.002_6, 0.001_8, 0.001_8, 8);
    }
}

fn add_esc_and_wires(
    escs: &mut MeshBuilder,
    heatsinks: &mut MeshBuilder,
    wires: (&mut MeshBuilder, &mut MeshBuilder, &mut MeshBuilder),
    dir: Vec3,
    side: Vec3,
) {
    let esc_center = dir * 0.142 + Vec3::Z * (ARM_CENTER_Z_M - 0.010_5);
    // Shrink-wrapped BLHeli-S 20A ESC body under arm.
    escs.slab(esc_center, side * 0.010_5, dir * 0.020, Vec3::Z * 0.004_5);
    // Zip-tie collars binding ESC snugly to arm tube.
    for off in [-0.012_f32, 0.012] {
        let zc = dir * (0.142 + off) + Vec3::Z * (ARM_CENTER_Z_M - 0.002);
        escs.tube(zc - dir * 0.002, zc + dir * 0.002, 0.010_2, 0.010_2, 14);
    }
    // Aluminum heat-spreader fin plate visible on bottom of ESC.
    heatsinks.slab(
        esc_center - Vec3::Z * 0.004_8,
        side * 0.008_5,
        dir * 0.015,
        Vec3::Z * 0.000_9,
    );
    // 3x braided motor phase wires (black / red / blue) running along arm into motor base.
    let (w_blk, w_red, w_blu) = wires;
    for (target, lat) in [(w_blk, -0.004_5_f32), (w_red, 0.0), (w_blu, 0.004_5)] {
        let p0 = dir * 0.162 + side * lat + Vec3::Z * (ARM_CENTER_Z_M - 0.009_5);
        let p1 = dir * 0.222 + side * lat * 0.8 + Vec3::Z * (ARM_CENTER_Z_M - 0.008_5);
        let p2 = dir * (ARM_RADIUS_M - 0.010) + side * lat * 0.5 + Vec3::Z * 0.024;
        target.tube(p0, p1, 0.001_5, 0.001_5, 8);
        target.tube(p1, p2, 0.001_5, 0.001_5, 8);
    }
}
