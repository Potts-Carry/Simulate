//! Dorsal GE Type B-13 turbosupercharger shroud, exhaust nozzle-box volute,
//! side-mounted wastegate valve & actuator, and 36-bucket turbine wheel
//! (`AN 01-75F-2` plan view: oval housing `FS 182..231`, `9 in` bucket wheel
//! at `FS 205.6`).

use std::f32::consts::TAU;

use glam::Vec3;

use crate::drawing::{INCH_M, fs_to_y};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{
    BOOM_X, GUNMETAL, OLIVE_DRAB, PANEL_BLACK, TURBO_NOZZLE_INCONEL, TURBO_STEEL, boom_point,
};

const TURBO_HOUSING_FS: (f32, f32) = (182.0, 231.0);
const TURBO_WHEEL_FS: f32 = 205.6;

/// Forward edge of the turbo nozzle box, metres (`FS 182.5`).
pub(super) const TURBO_BOX_FRONT_Y: f32 = 3.55 - 182.5 * 0.0254;

pub(super) fn build_ge_b13_turbosuperchargers(prims: &mut Vec<P38MeshPrim>) {
    let mut housings = MeshBuilder::new();
    let mut collars = MeshBuilder::new();
    let mut wells = MeshBuilder::new();
    let mut boxes = MeshBuilder::new();
    let mut wheels = MeshBuilder::new();
    let mut wastegates = MeshBuilder::new();
    let wy = fs_to_y(TURBO_WHEEL_FS);
    for side in [-1.0_f32, 1.0] {
        let bx = side * BOOM_X;
        let top = |y: f32| boom_point(side, y, 0.0).z;
        let tz = top(wy) + 0.044;
        add_shroud_and_well(bx, wy, tz, top(wy), &mut housings, &mut collars, &mut wells);
        build_nozzle_box_and_wastegate(side, bx, wy, tz, top, &mut boxes, &mut wastegates);
        build_turbine_bucket_wheel(bx, wy, tz, &mut wheels);
    }
    for (path, mat, mesh) in [
        ("/P38g/Powerplant/TurboHousings", OLIVE_DRAB, housings),
        ("/P38g/Powerplant/TurboShroudCollars", TURBO_STEEL, collars),
        ("/P38g/Powerplant/TurboWells", PANEL_BLACK, wells),
        (
            "/P38g/Powerplant/TurboNozzleBoxes",
            TURBO_NOZZLE_INCONEL,
            boxes,
        ),
        ("/P38g/Powerplant/TurboWastegates", GUNMETAL, wastegates),
        ("/P38g/Powerplant/TurboBucketWheels", TURBO_STEEL, wheels),
    ] {
        prims.push(fixed(path, P38PartRole::CabinExterior, mat, mesh));
    }
}

fn add_shroud_and_well(
    bx: f32,
    wy: f32,
    tz: f32,
    top_wy: f32,
    housings: &mut MeshBuilder,
    collars: &mut MeshBuilder,
    wells: &mut MeshBuilder,
) {
    let (h0, h1) = TURBO_HOUSING_FS;
    housings.ellipsoid(
        Vec3::new(bx, fs_to_y(0.5 * (h0 + h1)), top_wy - 0.024),
        Vec3::new(12.2 * INCH_M, 0.5 * (h1 - h0) * INCH_M, 0.072),
        32,
        10,
    );
    collars.revolve(
        Vec3::new(bx, wy, tz),
        Vec3::Z,
        &[
            [-0.026, 0.258],
            [0.008, 0.254],
            [0.016, 0.244],
            [0.016, 0.234],
            [-0.018, 0.232],
        ],
        36,
    );
    wells.revolve(
        Vec3::new(bx, wy, tz),
        Vec3::Z,
        &[[-0.014, 0.230], [-0.014, 0.0]],
        28,
    );
}

fn build_nozzle_box_and_wastegate(
    side: f32,
    bx: f32,
    wy: f32,
    tz: f32,
    top: impl Fn(f32) -> f32,
    boxes: &mut MeshBuilder,
    wastegates: &mut MeshBuilder,
) {
    // Contoured multi-station exhaust nozzle box ramping into the turbine volute.
    let box_rows: Vec<Vec<Vec3>> = [
        (182.5_f32, 0.082_f32, 5.4_f32),
        (187.0, 0.084, 6.2),
        (192.0, 0.078, 7.0),
        (197.5, 0.062, 7.8),
    ]
    .into_iter()
    .map(|(fs, rise, hw_in)| {
        let y = fs_to_y(fs);
        let z0 = top(y) - 0.022;
        let hw = hw_in * INCH_M;
        [
            (-1.0_f32, 0.0_f32),
            (-1.0, rise * 0.72),
            (-0.78, rise),
            (0.0, rise * 1.06),
            (0.78, rise),
            (1.0, rise * 0.72),
            (1.0, 0.0),
        ]
        .into_iter()
        .map(|(sx, dz)| Vec3::new(bx + sx * hw, y, z0 + dz))
        .collect()
    })
    .collect();
    boxes.loft(&box_rows, true, Inside::Axis);

    // Flanged stiffening ribs across the nozzle box top.
    for fs in [185.0_f32, 190.5, 195.5] {
        let y = fs_to_y(fs);
        boxes.slab(
            Vec3::new(bx, y, top(y) + 0.056),
            Vec3::X * 0.145,
            Vec3::Y * 0.008,
            Vec3::Z * 0.012,
        );
    }
    add_wastegate_assembly(side, bx, wy, tz, top, boxes, wastegates);
}

fn add_wastegate_assembly(
    side: f32,
    bx: f32,
    wy: f32,
    tz: f32,
    top: impl Fn(f32) -> f32,
    boxes: &mut MeshBuilder,
    wastegates: &mut MeshBuilder,
) {
    let wg_x = bx + side * 0.178;
    let wg_y = fs_to_y(193.0);
    let wg_z = top(wg_y) + 0.026;
    let wg_out = Vec3::new(side * 0.85, -0.25, 0.45).normalize();
    boxes.tube(
        Vec3::new(bx + side * 0.125, wg_y, wg_z - 0.006),
        Vec3::new(wg_x, wg_y, wg_z) + wg_out * 0.048,
        0.042,
        0.036,
        16,
    );
    let act_start = Vec3::new(bx + side * 0.262, wy - 0.09, tz - 0.024);
    let act_end = Vec3::new(wg_x, wg_y, wg_z) + wg_out * 0.028;
    wastegates.tube(
        act_start - Vec3::Y * 0.045,
        act_start + Vec3::Y * 0.045,
        0.015,
        0.015,
        12,
    );
    wastegates.tube(act_start + Vec3::Y * 0.045, act_end, 0.0055, 0.0055, 8);
    for sx in [-0.072_f32, 0.072] {
        let yf = TURBO_BOX_FRONT_Y;
        wastegates.tube(
            Vec3::new(bx + sx, yf - 0.012, top(yf) + 0.010),
            Vec3::new(bx + sx, yf + 0.018, top(yf) + 0.010),
            0.036,
            0.036,
            14,
        );
    }
}

fn build_turbine_bucket_wheel(bx: f32, wy: f32, tz: f32, wheels: &mut MeshBuilder) {
    // Tapered central rotor disc web + outer bucket shroud ring.
    wheels.revolve(
        Vec3::new(bx, wy, tz),
        Vec3::Z,
        &[
            [-0.010, 0.0],
            [-0.010, 0.226],
            [0.005, 0.226],
            [0.007, 0.165],
            [0.010, 0.065],
            [0.024, 0.046],
            [0.030, 0.032],
            [0.032, 0.0],
        ],
        32,
    );
    // Central hex shaft locknut atop the turbine hub.
    wheels.tube(
        Vec3::new(bx, wy, tz + 0.028),
        Vec3::new(bx, wy, tz + 0.039),
        0.020,
        0.018,
        6,
    );
    // 36 pitched turbine buckets fanning from the disc shoulder to the outer rim.
    const BUCKETS: u32 = 36;
    for b in 0..BUCKETS {
        let a = TAU * b as f32 / BUCKETS as f32;
        let (s, c) = a.sin_cos();
        let radial = Vec3::new(c, s, 0.0);
        let tangent = Vec3::new(-s, c, 0.0);
        let centre = Vec3::new(bx, wy, tz + 0.008) + radial * 0.186;
        // Thin pitched bladelet tilted into the exhaust stream.
        let blade_w = (tangent * 0.82 + Vec3::Z * 0.57).normalize() * 0.0045;
        let blade_h = (-tangent * 0.57 + Vec3::Z * 0.82).normalize() * 0.0075;
        wheels.slab(centre, radial * 0.038, blade_w, blade_h);
    }
}
