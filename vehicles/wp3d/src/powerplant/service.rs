//! Allison `T56-A-14` nacelle powerplant detail hardware:
//! - Radial compressor inlet guide vanes & spinner bullet nose inside the upper intakes,
//! - Recessed chin oil-cooler radiator matrix grids, splitter vanes, and articulated exit louvers,
//! - Overwing beveled Inconel jet exhaust tailpipes, heat shrouds, and hollow blackened bores,
//! - Under-nacelle fuel/oil drain masts. Cowl seams and fastener rows are painted by the skin.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::drawing::{bl_to_x, fs_to_y, wl_to_z};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{BARE_ALUMINUM, INCONEL_EXHAUST, NACELLE_SPECS, NOAA_GULL_GREY, NacelleSpec};

use super::nacelles::intakes::{
    CHIN_CENTRE_M, CHIN_MOUTH_AFT_IN, INTAKE_CENTRE_M, INTAKE_MOUTH_AFT_IN,
};
use super::nacelles::nacelle_frame;
use super::{DARK_BORE, GUNMETAL, TITANIUM_SHROUD};

/// Builds all powerplant intake internals, exhaust tailpipes, service hatches, and drains.
pub(super) fn build_nacelle_service(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut exhaust_pipes = MeshBuilder::new();
    let mut exhaust_shrouds = MeshBuilder::new();
    let mut exhaust_bores = MeshBuilder::new();
    let mut intake_vanes = MeshBuilder::new();
    let mut cooler_louvers = MeshBuilder::new();
    let mut exit_doors = MeshBuilder::new();
    let mut drain_masts = MeshBuilder::new();

    for spec in &NACELLE_SPECS {
        add_overwing_exhaust(
            spec,
            &mut exhaust_pipes,
            &mut exhaust_shrouds,
            &mut exhaust_bores,
        );
        add_intake_guide_vanes(spec, &mut intake_vanes);
        add_oil_cooler_core_and_exit(spec, &mut cooler_louvers, &mut exit_doors);
        add_drain_masts(spec, &mut drain_masts, &mut exhaust_bores);
    }

    prims.push(fixed(
        "/Wp3d/Powerplant/ExhaustTailpipes",
        Wp3dPartRole::CabinExterior,
        INCONEL_EXHAUST,
        exhaust_pipes,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/ExhaustHeatShrouds",
        Wp3dPartRole::CabinExterior,
        TITANIUM_SHROUD,
        exhaust_shrouds,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/ExhaustBores",
        Wp3dPartRole::CabinExterior,
        DARK_BORE,
        exhaust_bores,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/CompressorGuideVanes",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        intake_vanes,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/OilCoolerLouvers",
        Wp3dPartRole::CabinExterior,
        GUNMETAL,
        cooler_louvers,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/ServiceAccessHatches",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        exit_doors,
    ));
    prims.push(fixed(
        "/Wp3d/Powerplant/DrainMasts",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        drain_masts,
    ));
}

/// Beveled stainless/Inconel overwing jet exhaust tailpipe + titanium cooling collar + dark bore.
fn add_overwing_exhaust(
    spec: &NacelleSpec,
    pipes: &mut MeshBuilder,
    shrouds: &mut MeshBuilder,
    bores: &mut MeshBuilder,
) {
    let x_c = bl_to_x(spec.bl_in);
    let y_exit = fs_to_y(spec.exhaust_exit_fs_in);
    let z_exit = wl_to_z(spec.exhaust_wl_in);
    let r_out = if spec.houses_main_gear {
        0.238_f32
    } else {
        0.218_f32
    };
    let r_in = r_out - 0.018;
    // Outer stainless cooling shroud collar transitioning from nacelle aft ring (`cabin_09`).
    let collar_rings: Vec<Vec<Vec3>> = [
        (0.36_f32, r_out * 1.18, 0.0_f32),
        (0.24, r_out * 1.14, 0.0),
        (0.14, r_out * 1.07, 0.02),
    ]
    .into_iter()
    .map(|(dy, r, scarf)| scarfed_ring(x_c, y_exit + dy, z_exit, r, scarf, 28))
    .collect();
    shrouds.loft(&collar_rings, false, Inside::Axis);

    // Angled scarf-cut Inconel jet tailpipe extending cleanly aft over the wing trailing edge.
    let pipe_rings: Vec<Vec<Vec3>> = [
        (0.22_f32, r_out * 1.02, 0.00_f32),
        (0.08, r_out, 0.04),
        // Doubled rings keep the cut end of the pipe crisp.
        (0.00, r_out * 0.98, 0.075),
        (0.00, r_out * 0.98, 0.075),
        (-0.01, r_in, 0.075),
        (-0.01, r_in, 0.075),
        (0.18, r_in * 0.96, 0.02),
    ]
    .into_iter()
    .map(|(dy, r, scarf)| scarfed_ring(x_c, y_exit + dy, z_exit, r, scarf, 32))
    .collect();
    pipes.loft(&pipe_rings, false, Inside::Winding);

    // Lower curved stainless exhaust heat-deflector lip projecting below the tailpipe (`cabin_09`).
    let lip_rows: Vec<Vec<Vec3>> = [0.16_f32, 0.04, -0.09, -0.18]
        .into_iter()
        .map(|dy| {
            let taper = 1.0 - ((-dy).max(0.0) / 0.22) * 0.28;
            (0..=10_usize)
                .map(|i| {
                    let a = PI * (0.20 + 0.60 * (i as f32 / 10.0));
                    Vec3::new(
                        x_c + r_out * 1.08 * taper * a.cos(),
                        y_exit + dy,
                        z_exit - r_out * 1.06 * a.sin() - 0.012,
                    )
                })
                .collect()
        })
        .collect();
    shrouds.loft_open(
        &lip_rows,
        Inside::Point(Vec3::new(x_c, y_exit, z_exit + 1.0)),
    );

    // Deep recessed carbon-blackened turbine exhaust bore + central turbine exhaust cone bullet.
    let bore_back = scarfed_ring(x_c, y_exit + 0.36, z_exit, r_in * 0.92, 0.0, 24);
    let bore_front = scarfed_ring(x_c, y_exit + 0.14, z_exit, r_in * 0.95, 0.02, 24);
    bores.loft(&[bore_front, bore_back.clone()], false, Inside::Winding);
    bores.polygon(&bore_back, Vec3::NEG_Y);
    pipes.revolve(
        Vec3::new(x_c, y_exit + 0.34, z_exit),
        Vec3::NEG_Y,
        &[[0.0, 0.085], [0.10, 0.068], [0.22, 0.032], [0.28, 0.0]],
        16,
    );
}

fn scarfed_ring(cx: f32, y: f32, cz: f32, r: f32, scarf: f32, segs: u32) -> Vec<Vec3> {
    (0..segs)
        .map(|i| {
            let a = TAU * i as f32 / segs as f32;
            let (s, c) = a.sin_cos();
            // Lower edge protrudes slightly farther aft than upper edge (authentic P-3 scarf cut).
            let y_off = scarf * s;
            Vec3::new(cx + r * c, y + y_off, cz + r * s)
        })
        .collect()
}

/// Radial Allison T56 compressor inlet guide vanes & nose bullet inside the upper intake duct.
fn add_intake_guide_vanes(spec: &NacelleSpec, vanes: &mut MeshBuilder) {
    let x_c = bl_to_x(spec.bl_in);
    let y_face = fs_to_y(spec.prop_disk_fs_in + INTAKE_MOUTH_AFT_IN) - 0.50;
    let z_c = wl_to_z(spec.thrust_wl_in) + INTAKE_CENTRE_M;
    let centre = Vec3::new(x_c, y_face, z_c);
    // Central inlet bullet hub.
    vanes.revolve(
        centre - Vec3::Y * 0.08,
        Vec3::Y,
        &[[0.0, 0.052], [0.06, 0.048], [0.12, 0.028], [0.15, 0.0]],
        16,
    );
    // 10 radial compressor inlet guide vanes bridging hub to duct wall.
    for i in 0..10_u32 {
        let a = TAU * i as f32 / 10.0;
        let dir = Vec3::new(a.cos() * 0.31, 0.0, a.sin() * 0.155);
        let p0 = centre + dir * 0.24;
        let p1 = centre + dir * 0.98;
        let mid = 0.5 * (p0 + p1);
        let along = (p1 - p0) * 0.5;
        let perp = Vec3::Y.cross(along.normalize_or(Vec3::X)) * 0.004;
        vanes.slab(mid, along, Vec3::Y * 0.032, perp);
    }
}

/// Chin oil-cooler heat-exchanger core slats + under-nacelle exit louver door & actuator rod.
fn add_oil_cooler_core_and_exit(
    spec: &NacelleSpec,
    louvers: &mut MeshBuilder,
    panels: &mut MeshBuilder,
) {
    let x_c = bl_to_x(spec.bl_in);
    let y_mouth = fs_to_y(spec.prop_disk_fs_in + CHIN_MOUTH_AFT_IN);
    let z_mouth = wl_to_z(spec.thrust_wl_in) - CHIN_CENTRE_M;
    let (rx, rz) = (0.27_f32, 0.055_f32);
    // Horizontal heat-exchanger matrix slats & vertical splitter vane inside the chin scoop.
    for k in -2_i32..=2 {
        let dz = (k as f32 / 2.6) * rz;
        let w = rx * (1.0 - (dz / (rz * 1.05)).powi(2)).max(0.05).sqrt();
        louvers.slab(
            Vec3::new(x_c, y_mouth - 0.16, z_mouth + dz),
            Vec3::X * w,
            Vec3::Y * 0.012,
            Vec3::Z * 0.0035,
        );
    }
    louvers.slab(
        Vec3::new(x_c, y_mouth - 0.14, z_mouth),
        Vec3::X * 0.0045,
        Vec3::Y * 0.025,
        Vec3::Z * (rz * 0.94),
    );
    // Oil-cooler exit flap door aft of the chin scoop (`FS 500..512` inboard / `506..518` outboard).
    let exit_fs = spec.prop_disk_fs_in + 76.0;
    let y_exit = fs_to_y(exit_fs);
    let z_exit = nacelle_frame(spec, exit_fs, PI).0.z;
    let half_w = rx * 0.62;
    panels.slab(
        Vec3::new(x_c, y_exit - 0.11, z_exit - 0.016),
        Vec3::X * half_w,
        Vec3::new(0.0, 0.12, -0.022),
        Vec3::new(0.0, 0.004, 0.010),
    );
    louvers.tube(
        Vec3::new(x_c - half_w * 0.85, y_exit + 0.01, z_exit + 0.002),
        Vec3::new(x_c + half_w * 0.85, y_exit + 0.01, z_exit + 0.002),
        0.007,
        0.007,
        10,
    );
}

/// Ventral turbine fuel/oil drain mast & crankcase breather vent beneath each T56 nacelle.
fn add_drain_masts(spec: &NacelleSpec, drains: &mut MeshBuilder, bores: &mut MeshBuilder) {
    let x_c = bl_to_x(spec.bl_in);
    let fs_mast = if spec.houses_main_gear {
        502.0_f32
    } else {
        526.0_f32
    };
    let (base, n, _, t_aft) = nacelle_frame(spec, fs_mast, PI);
    let mast_dir = (n * 0.84 + t_aft * 0.54).normalize_or(Vec3::NEG_Z);
    let tip = base + mast_dir * 0.115;
    drains.tube(base - mast_dir * 0.015, tip, 0.014, 0.009, 12);
    bores.tube(
        tip - mast_dir * 0.012,
        tip + mast_dir * 0.002,
        0.0055,
        0.0055,
        10,
    );
    // Secondary small nacelle sump breather stub slightly outboard.
    let side = spec.bl_in.signum();
    let stub_base = Vec3::new(x_c + side * 0.12, base.y + 0.14, base.z + 0.012);
    let stub_tip = stub_base + Vec3::new(0.0, -0.025, -0.055);
    drains.tube(stub_base, stub_tip, 0.009, 0.007, 10);
    bores.tube(
        stub_tip + Vec3::Z * 0.006,
        stub_tip - Vec3::Z * 0.002,
        0.0045,
        0.0045,
        8,
    );
}
