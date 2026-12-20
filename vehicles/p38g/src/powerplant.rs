//! Allison V-1710-51/-55 `60°` V-12 powerplant, flanged exhaust collectors to the dorsal
//! GE Type B-13 turbosuperchargers, contoured wing leading-edge intercooler louvers,
//! chin oil-cooler scoops/louvers, articulated oil shutters, and aft-boom glycol radiator
//! fairings (`T.O. 01-75F-1`).

use std::f32::consts::PI;

use glam::{DMat4, DVec3, Vec3};

mod service;
mod turbo;

use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, part};
use crate::radiators::radiator_prims;
use crate::stations::{
    BOOM_X, CHROME_OLEO, EXHAUST_RUST, GUNMETAL, NEUTRAL_GRAY, OLIVE_DRAB, PANEL_BLACK,
    TURBO_STEEL, WHEEL_WELL_ZINC, boom_point, wing_surface_point,
};
use turbo::TURBO_BOX_FRONT_Y;

pub(crate) fn powerplant_prims() -> Vec<P38MeshPrim> {
    let mut prims = Vec::new();
    build_allison_exhaust_and_gearboxes(&mut prims);
    turbo::build_ge_b13_turbosuperchargers(&mut prims);
    build_intercooler_louvers(&mut prims);
    build_chin_oil_coolers(&mut prims);
    build_oil_shutters(&mut prims);
    service::build_powerplant_service(&mut prims);
    prims.extend(radiator_prims());
    prims
}

fn build_allison_exhaust_and_gearboxes(prims: &mut Vec<P38MeshPrim>) {
    let mut shrouds = MeshBuilder::new();
    let mut collectors = MeshBuilder::new();
    let mut gearboxes = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        add_reduction_gearbox(&mut gearboxes, side * BOOM_X);
        add_exhaust_banks(&mut shrouds, &mut collectors, side);
    }
    prims.push(fixed(
        "/P38g/Powerplant/ReductionGearCastings",
        P38PartRole::CabinExterior,
        GUNMETAL,
        gearboxes,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/ExhaustManifoldShrouds",
        P38PartRole::CabinExterior,
        TURBO_STEEL,
        shrouds,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/ExhaustCollectors",
        P38PartRole::CabinExterior,
        EXHAUST_RUST,
        collectors,
    ));
}

fn add_reduction_gearbox(gearboxes: &mut MeshBuilder, bx: f32) {
    gearboxes.tube(
        Vec3::new(bx, 1.747, 0.04),
        Vec3::new(bx, 1.559, 0.03),
        0.29,
        0.34,
        24,
    );
    gearboxes.tube(
        Vec3::new(bx, 1.742, 0.04),
        Vec3::new(bx, 1.724, 0.04),
        0.308,
        0.308,
        24,
    );
    gearboxes.ellipsoid(
        Vec3::new(bx, 1.508, 0.36),
        Vec3::new(0.11, 0.18, 0.07),
        14,
        8,
    );
}

fn add_exhaust_banks(shrouds: &mut MeshBuilder, collectors: &mut MeshBuilder, side: f32) {
    for bank_sign in [-1.0_f32, 1.0] {
        let theta = bank_sign * 0.66;
        let out = Vec3::new(bank_sign * 0.74, 0.0, 0.67).normalize_or(Vec3::Z);
        let shroud_ys = [1.264_f32, 0.756, 0.248, -0.260];
        for pair in shroud_ys.windows(2) {
            if let &[y0, y1] = pair {
                let p0 = boom_point(side, y0, theta) - out * 0.008;
                let p1 = boom_point(side, y1, theta) - out * 0.008;
                shrouds.tube(p0, p1, 0.036, 0.038, 14);
                let pm = p0.lerp(p1, 0.5);
                let dir = (p1 - p0).normalize_or(Vec3::NEG_Y);
                shrouds.tube(pm - dir * 0.010, pm + dir * 0.010, 0.042, 0.042, 14);
            }
        }
        for &y_ring in &shroud_ys {
            let p = boom_point(side, y_ring, theta) - out * 0.008;
            shrouds.tube(p - Vec3::Y * 0.012, p + Vec3::Y * 0.012, 0.043, 0.043, 14);
        }
        let p_aft = boom_point(side, -0.26, theta) - out * 0.012;
        let p_mid = boom_point(side, -0.56, bank_sign * 0.36) - Vec3::new(0.0, 0.0, 0.010);
        let p_trb =
            boom_point(side, TURBO_BOX_FRONT_Y, bank_sign * 0.18) - Vec3::new(0.0, 0.0, 0.008);
        collectors.tube(p_aft, p_mid, 0.032, 0.030, 14);
        collectors.tube(p_mid, p_trb, 0.030, 0.027, 14);
        let bend_dir = (p_trb - p_aft).normalize_or(Vec3::NEG_Y);
        collectors.tube(
            p_mid - bend_dir * 0.016,
            p_mid + bend_dir * 0.016,
            0.036,
            0.036,
            14,
        );
    }
}

fn build_intercooler_louvers(prims: &mut Vec<P38MeshPrim>) {
    let mut olive_ducts = MeshBuilder::new();
    let mut vanes = MeshBuilder::new();
    let mut cores = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for (x_in, x_out) in [(1.14_f32, 1.88_f32), (2.84_f32, 3.56_f32)] {
            let x0 = (side * x_in).min(side * x_out);
            let x1 = (side * x_in).max(side * x_out);
            add_intercooler_duct(x0, x1, &mut olive_ducts, &mut vanes, &mut cores);
        }
    }
    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerLouvers",
        P38PartRole::WingStrut,
        OLIVE_DRAB,
        olive_ducts,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerVanes",
        P38PartRole::WingStrut,
        NEUTRAL_GRAY,
        vanes,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerCores",
        P38PartRole::WingStrut,
        PANEL_BLACK,
        cores,
    ));
}

fn add_intercooler_duct(
    x0: f32,
    x1: f32,
    olive_ducts: &mut MeshBuilder,
    vanes: &mut MeshBuilder,
    cores: &mut MeshBuilder,
) {
    for step in 0..6_usize {
        let xa = x0 + (x1 - x0) * (step as f32 / 6.0);
        let xb = x0 + (x1 - x0) * ((step + 1) as f32 / 6.0);
        let xm = 0.5 * (xa + xb);
        let p_up = wing_surface_point(xm, 0.024, true);
        let p_lo = wing_surface_point(xm, 0.042, false);
        let dx = 0.5 * (xb - xa);
        let mid_z = 0.5 * (p_up.z + p_lo.z);
        let half_h = (0.5 * (p_up.z - p_lo.z) - 0.008).max(0.022);
        olive_ducts.slab(
            Vec3::new(xm, p_up.y + 0.002, p_up.z - 0.006),
            Vec3::X * dx,
            Vec3::Y * 0.036,
            Vec3::Z * 0.009,
        );
        olive_ducts.slab(
            Vec3::new(xm, p_lo.y + 0.002, p_lo.z + 0.006),
            Vec3::X * dx,
            Vec3::Y * 0.036,
            Vec3::Z * 0.009,
        );
        cores.slab(
            Vec3::new(xm, p_up.y - 0.020, mid_z),
            Vec3::X * (dx * 0.96),
            Vec3::Y * 0.018,
            Vec3::Z * (half_h * 0.88),
        );
        vanes.slab(
            Vec3::new(xm, p_up.y + 0.012, mid_z),
            Vec3::X * (dx * 0.98),
            Vec3::Y * 0.022,
            Vec3::Z * 0.004,
        );
    }
    for idx in 0..=4_u32 {
        let xv = x0 + (x1 - x0) * (idx as f32 / 4.0);
        let p_up = wing_surface_point(xv, 0.024, true);
        let p_lo = wing_surface_point(xv, 0.042, false);
        let mid_z = 0.5 * (p_up.z + p_lo.z);
        let half_h = (0.5 * (p_up.z - p_lo.z) - 0.004).max(0.022);
        let target: &mut MeshBuilder = if idx == 0 || idx == 4 {
            &mut *olive_ducts
        } else {
            &mut *vanes
        };
        target.slab(
            Vec3::new(xv, p_up.y + 0.005, mid_z),
            Vec3::X * if idx == 0 || idx == 4 { 0.012 } else { 0.005 },
            Vec3::Y * 0.032,
            Vec3::Z * half_h,
        );
    }
}

fn build_chin_oil_coolers(prims: &mut Vec<P38MeshPrim>) {
    let mut gray_scoops = MeshBuilder::new();
    let mut cores = MeshBuilder::new();
    let mut lips = MeshBuilder::new();
    let mut louvers = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        add_chin_oil_cooler(
            side * BOOM_X,
            &mut gray_scoops,
            &mut lips,
            &mut cores,
            &mut louvers,
        );
    }
    prims.push(fixed(
        "/P38g/Powerplant/ChinOilCoolerScoops",
        P38PartRole::CabinExterior,
        NEUTRAL_GRAY,
        gray_scoops,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/ChinOilCoolerInletLips",
        P38PartRole::CabinExterior,
        NEUTRAL_GRAY,
        lips,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/CoolerMatrixCores",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        cores,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/OilCoolerLouvers",
        P38PartRole::CabinExterior,
        GUNMETAL,
        louvers,
    ));
}

fn add_chin_oil_cooler(
    bx: f32,
    gray_scoops: &mut MeshBuilder,
    lips: &mut MeshBuilder,
    cores: &mut MeshBuilder,
    louvers: &mut MeshBuilder,
) {
    let chin_sections: Vec<Vec<Vec3>> = [
        (1.670_f32, 0.17_f32, -0.42_f32, -0.60_f32),
        (1.416, 0.21, -0.44, -0.66),
        (1.010, 0.22, -0.46, -0.66),
        (0.629, 0.18, -0.46, -0.58),
    ]
    .into_iter()
    .map(|(y, hw, z_top, z_bot)| {
        (0..=12)
            .map(|i| {
                let (s, c) = (-0.5 * PI + (i as f32 / 12.0) * PI).sin_cos();
                Vec3::new(
                    bx + s * hw,
                    y,
                    z_top - c.max(0.0).powf(0.8) * (z_top - z_bot),
                )
            })
            .collect()
    })
    .collect();
    gray_scoops.loft_open(&chin_sections, Inside::Point(Vec3::new(bx, 1.15, -0.35)));
    for dx in [-0.075_f32, 0.075] {
        let axis = Vec3::new(bx + dx, 0.0, -0.51);
        lips.revolve(
            axis,
            Vec3::Y,
            &[
                [1.650, 0.072],
                [1.670, 0.071],
                [1.675, 0.069],
                [1.676, 0.065],
                [1.673, 0.061],
                [1.667, 0.060],
                [1.637, 0.060],
            ],
            32,
        );
        cores.revolve(axis, Vec3::Y, &[[1.637, 0.060], [1.637, 0.0]], 32);
        for dz in [-0.028_f32, 0.0, 0.028] {
            let half_w = (0.056_f32 * 0.056 - dz * dz).max(0.0).sqrt();
            louvers.slab(
                Vec3::new(bx + dx, 1.640, -0.51 + dz),
                Vec3::X * half_w,
                Vec3::Y * 0.004,
                Vec3::Z * 0.0022,
            );
        }
        louvers.slab(
            Vec3::new(bx + dx, 1.640, -0.51),
            Vec3::X * 0.0025,
            Vec3::Y * 0.004,
            Vec3::Z * 0.056,
        );
    }
    cores.cuboid(
        Vec3::new(bx - 0.16, 0.56, -0.60),
        Vec3::new(bx + 0.16, 0.64, -0.47),
    );
}

fn build_oil_shutters(prims: &mut Vec<P38MeshPrim>) {
    for (label, side) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let bx = side * BOOM_X;
        let rest = DMat4::from_translation(DVec3::new(f64::from(bx), 0.578, -0.62));
        // Contoured bevelled oil-cooler exit shutter door.
        let mut oil = MeshBuilder::new();
        let rows: Vec<Vec<Vec3>> = [(0.0_f32, 0.178_f32), (-0.11, 0.170), (-0.22, 0.152)]
            .into_iter()
            .map(|(y, hw)| {
                (0..=8)
                    .map(|i| {
                        let t = i as f32 / 8.0 * 2.0 - 1.0;
                        Vec3::new(t * hw, y, 0.016 * t * t)
                    })
                    .collect()
            })
            .collect();
        oil.loft_open(&rows, Inside::Point(Vec3::new(0.0, -0.11, 1.0)));
        let mut oil_prim = part(
            &format!("/P38g/Cooling/OilShutter{label}"),
            P38PartRole::CabinExterior,
            NEUTRAL_GRAY,
            rest,
            oil,
        );
        oil_prim.custom_hinge_axis = Some(DVec3::X);
        prims.push(oil_prim);

        // Inner zinc-chromate liner + hinge knuckles + actuating link on the oil shutter.
        let mut liner = MeshBuilder::new();
        let inner: Vec<Vec<Vec3>> = rows
            .iter()
            .map(|row| row.iter().map(|&p| p + Vec3::Z * 0.008).collect())
            .collect();
        liner.loft_open(&inner, Inside::Point(Vec3::new(0.0, -0.11, -1.0)));
        for hx in [-0.12_f32, 0.0, 0.12] {
            liner.tube(
                Vec3::new(hx - 0.016, 0.0, 0.010),
                Vec3::new(hx + 0.016, 0.0, 0.010),
                0.007,
                0.007,
                10,
            );
        }
        let mut liner_prim = part(
            &format!("/P38g/Cooling/OilShutter{label}Liner"),
            P38PartRole::CabinExterior,
            WHEEL_WELL_ZINC,
            rest,
            liner,
        );
        liner_prim.custom_hinge_axis = Some(DVec3::X);
        prims.push(liner_prim);

        let mut act = MeshBuilder::new();
        act.tube(
            Vec3::new(0.0, -0.11, 0.012),
            Vec3::new(0.0, -0.07, 0.095),
            0.006,
            0.006,
            10,
        );
        let mut act_prim = part(
            &format!("/P38g/Cooling/OilShutter{label}Actuator"),
            P38PartRole::CabinExterior,
            CHROME_OLEO,
            rest,
            act,
        );
        act_prim.custom_hinge_axis = Some(DVec3::X);
        prims.push(act_prim);
    }
}
