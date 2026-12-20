//! External powerplant service hardware and under-wing intercooler discharge vents for the
//! P-38G-13-LO:
//! - Right-hand nose-cowl Prestone coolant expansion-tank filler access collars & knurled
//!   pressure caps on BOTH booms behind the spinners (`AN 01-75F-2` Item 13: RH cheek of
//!   both left and right engine nacelles),
//! - Hinged upper-outboard aft-cowl Allison V-1710 oil tank filler access doors ahead of the
//!   `FS 155` firewall with piano hinges and Dzus fasteners,
//! - Under-boom oil tank sump drain + crankcase breather stubs (`FS 148`, ahead of main gear
//!   bays) and aft coolant radiator sump drain cocks (`FS 278`),
//! - Flush under-wing intercooler discharge louver vents aft of the 4 leading-edge intakes.
//!
//! Provenance note: RH-side coolant filler placement on both nacelles and aft-cowl oil tank
//! location follow `AN 01-75F-2`; exact louver slat geometry and under-wing intercooler exit
//! dimensions on the P-38G-13-LO (distinct from P-38J/L under-nacelle pilot-operated shutters)
//! are visual estimates pending a dimensioned lower-wing structural station sheet.

use std::f32::consts::PI;

use glam::Vec3;

use crate::airframe::wing_frame;
use crate::drawing::{frl_to_z, fs_to_y};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{
    BOOM_X, BRASS_SHELL, CADMIUM_PLATE, GUNMETAL, NEUTRAL_GRAY, OLIVE_DRAB, PANEL_BLACK,
    boom_point, wing_surface_point,
};

pub(super) fn build_powerplant_service(prims: &mut Vec<P38MeshPrim>) {
    build_boom_oil_and_coolant_hatches(prims);
    build_boom_service_drains(prims);
    build_intercooler_exit_vents(prims);
}

fn boom_frame(side: f32, y: f32, theta: f32) -> (Vec3, Vec3, Vec3, Vec3) {
    let p = boom_point(side, y, theta);
    let pt = boom_point(side, y, theta + 0.03);
    let py = boom_point(side, y - 0.03, theta);
    let t_theta = (pt - p).normalize_or(Vec3::X);
    let t_aft = (py - p).normalize_or(Vec3::NEG_Y);
    let mut n = t_theta.cross(t_aft).normalize_or(Vec3::Z);
    let centre = Vec3::new(side * BOOM_X, y, 0.04);
    if n.dot(p - centre) < 0.0 {
        n = -n;
    }
    let t_aft_o = (t_aft - n * t_aft.dot(n)).normalize_or(Vec3::NEG_Y);
    let t_theta_o = n.cross(t_aft_o).normalize_or(Vec3::X);
    (p, n, t_theta_o, t_aft_o)
}

fn build_boom_oil_and_coolant_hatches(prims: &mut Vec<P38MeshPrim>) {
    let mut doors = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut coolant_caps = MeshBuilder::new();
    let mut wells = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        // 1. Prestone coolant filler cap on the RH (+x) upper cowl shoulder of BOTH booms (`FS 82`).
        let (pc, nc, tc, yc) = boom_frame(side, fs_to_y(82.0), 0.44);
        hardware.revolve(
            pc,
            nc,
            &[
                [-0.003, 0.044],
                [0.0035, 0.043],
                [0.0050, 0.036],
                [0.0050, 0.028],
                [-0.003, 0.027],
            ],
            20,
        );
        wells.revolve(pc, nc, &[[-0.001, 0.027], [-0.001, 0.0]], 16);
        coolant_caps.fluted(pc + nc * 0.001, nc, 0.024, 0.0075, 16);
        coolant_caps.slab(pc + nc * 0.009, tc * 0.004, yc * 0.017, nc * 0.0022);
        // Quick-access thumb latch stud beside the coolant collar.
        let stud = pc + yc * 0.052;
        hardware.tube(stud - nc * 0.002, stud + nc * 0.0032, 0.0055, 0.0048, 8);

        // 2. Allison V-1710 oil tank filler access door on the upper-outboard aft cowl (`FS 146..152`).
        add_oil_access_door(side, &mut doors, &mut hardware, &mut wells);
    }

    prims.push(fixed(
        "/P38g/Booms/OilAccessDoors",
        P38PartRole::CabinExterior,
        OLIVE_DRAB,
        doors,
    ));
    prims.push(fixed(
        "/P38g/Booms/ServiceHardware",
        P38PartRole::CabinExterior,
        GUNMETAL,
        hardware,
    ));
    prims.push(fixed(
        "/P38g/Booms/CoolantFillerCaps",
        P38PartRole::CabinExterior,
        BRASS_SHELL,
        coolant_caps,
    ));
    prims.push(fixed(
        "/P38g/Booms/ServiceWells",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        wells,
    ));
}

fn add_oil_access_door(
    side: f32,
    doors: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
    wells: &mut MeshBuilder,
) {
    // Upper-crown Allison V-1710 oil tank filler access door ahead of the `FS 155` firewall,
    // centred cleanly on the boom crown (`|theta| <= 0.24`) well clear of both exhaust banks
    // (`|theta| = 0.66`).
    let fs0 = 142.0_f32;
    let fs1 = 150.0_f32;
    let th_min = -0.24_f32;
    let th_max = 0.24_f32;
    let mut rows: Vec<Vec<Vec3>> = Vec::with_capacity(5);
    let mut seam_rows: Vec<Vec<Vec3>> = Vec::with_capacity(5);
    for iy in 0..=4_usize {
        let y = fs_to_y(fs0 + (fs1 - fs0) * (iy as f32 / 4.0));
        let mut row = Vec::with_capacity(5);
        let mut srow = Vec::with_capacity(5);
        for it in 0..=4_usize {
            let th = th_min + (th_max - th_min) * (it as f32 / 4.0);
            let (p, n, _, _) = boom_frame(side, y, th);
            row.push(p + n * 0.0028);
            srow.push(p + n * 0.0010);
        }
        rows.push(row);
        seam_rows.push(srow);
    }
    let centre = Vec3::new(side * BOOM_X, fs_to_y(146.0), 0.04);
    doors.loft_open(&rows, Inside::Point(centre));
    wells.loft_open(&seam_rows, Inside::Point(centre));

    // Piano hinge barrel along the forward edge (`FS 142.0`) and twin Dzus latches aft (`FS 149.2`).
    let y_hinge = fs_to_y(fs0);
    let hinge_pts: Vec<Vec3> = (0..=4)
        .map(|i| {
            let th = th_min + (th_max - th_min) * (i as f32 / 4.0);
            let (p, n, _, _) = boom_frame(side, y_hinge, th);
            p + n * 0.0042
        })
        .collect();
    hardware.conduit(&hinge_pts, 0.0034, 8);
    let y_latch = fs_to_y(fs1 - 0.8);
    for frac in [0.25_f32, 0.75] {
        let th = th_min + (th_max - th_min) * frac;
        let (p, n, _, _) = boom_frame(side, y_latch, th);
        hardware.tube(p + n * 0.001, p + n * 0.0052, 0.0072, 0.0064, 10);
    }
}

fn build_boom_service_drains(prims: &mut Vec<P38MeshPrim>) {
    let mut drains = MeshBuilder::new();
    let mut bores = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        // Oil tank sump drain & crankcase breather stub ahead of main gear bay (`FS 148`).
        let p_oil = boom_point(side, fs_to_y(148.0), PI);
        drains.revolve(
            p_oil,
            Vec3::NEG_Z,
            &[
                [-0.004, 0.026],
                [0.004, 0.025],
                [0.006, 0.015],
                [0.018, 0.0085],
                [0.020, 0.006],
            ],
            14,
        );
        let breather = p_oil + Vec3::new(side * 0.068, -0.025, 0.0);
        let dir = Vec3::new(0.0, -0.58, -0.81).normalize();
        drains.tube(
            breather - dir * 0.008,
            breather + dir * 0.044,
            0.0085,
            0.0072,
            12,
        );
        bores.tube(
            breather + dir * 0.036,
            breather + dir * 0.045,
            0.0052,
            0.0052,
            10,
        );

        // Coolant radiator sump drain cock beneath each aft radiator scoop (`FS 278`).
        for face in [-1.0_f32, 1.0] {
            let pr = Vec3::new(
                side * BOOM_X + face * 0.34,
                fs_to_y(278.0),
                frl_to_z(0.5) + 0.002,
            );
            drains.tube(
                pr + Vec3::Z * 0.006,
                pr - Vec3::Z * 0.018,
                0.008,
                0.0055,
                10,
            );
            bores.tube(
                pr - Vec3::Z * 0.012,
                pr - Vec3::Z * 0.019,
                0.0032,
                0.0032,
                8,
            );
        }
    }

    prims.push(fixed(
        "/P38g/Booms/ServiceDrains",
        P38PartRole::CabinExterior,
        CADMIUM_PLATE,
        drains,
    ));
    prims.push(fixed(
        "/P38g/Booms/ServiceDrainBores",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        bores,
    ));
}

fn build_intercooler_exit_vents(prims: &mut Vec<P38MeshPrim>) {
    let mut frames = MeshBuilder::new();
    let mut louvers = MeshBuilder::new();
    let mut cores = MeshBuilder::new();

    // Flush under-wing intercooler discharge louvers aft of the 4 leading-edge intakes,
    // placed at `u = 0.14..0.19` cleanly ahead of the drop-tank pylons (`u >= 0.23`) and
    // fuel sump drains (`u >= 0.26`).
    for side in [-1.0_f32, 1.0] {
        for (x_in, x_out) in [(1.22_f32, 1.78_f32), (2.94_f32, 3.48_f32)] {
            let x0 = (side * x_in).min(side * x_out);
            let x1 = (side * x_in).max(side * x_out);
            add_intercooler_exit_grille(x0, x1, &mut frames, &mut louvers, &mut cores);
        }
    }

    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerExitFlaps",
        P38PartRole::WingStrut,
        NEUTRAL_GRAY,
        frames,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerExitLouvers",
        P38PartRole::WingStrut,
        GUNMETAL,
        louvers,
    ));
    prims.push(fixed(
        "/P38g/Powerplant/IntercoolerExitCores",
        P38PartRole::WingStrut,
        PANEL_BLACK,
        cores,
    ));
}

fn add_intercooler_exit_grille(
    x0: f32,
    x1: f32,
    frames: &mut MeshBuilder,
    louvers: &mut MeshBuilder,
    cores: &mut MeshBuilder,
) {
    let xm = 0.5 * (x0 + x1);
    let half_x = 0.5 * (x1 - x0);
    let (p_mid, n, tx, ty) = wing_frame(xm, 0.165, false);
    let p_fwd = wing_surface_point(xm, 0.140, false);
    let p_aft = wing_surface_point(xm, 0.190, false);
    let half_y = 0.5 * p_fwd.distance(p_aft);

    // Dark recessed plenum backing hugging the lower wing skin.
    cores.slab(
        p_mid + n * 0.0012,
        tx * (half_x - 0.010),
        ty * (half_y - 0.008),
        n * 0.0018,
    );
    // Flush bevelled perimeter surround frame rails (forward, aft, and end walls).
    for sy in [-1.0_f32, 1.0] {
        frames.slab(
            p_mid + ty * (sy * half_y) + n * 0.0032,
            tx * half_x,
            ty * 0.010,
            n * 0.0036,
        );
    }
    for sx in [-1.0_f32, 1.0] {
        frames.slab(
            p_mid + tx * (sx * half_x) + n * 0.0032,
            tx * 0.010,
            ty * half_y,
            n * 0.0036,
        );
    }
    // Four angled exhaust louver slats discharging warm intercooler air aft.
    for k in 0..4_u32 {
        let f = -0.66 + 0.44 * k as f32;
        let slat_p = p_mid + ty * (f * half_y) + n * 0.0055;
        let slant_y = (ty * 0.88 + n * 0.48).normalize();
        let slant_n = (n * 0.88 - ty * 0.48).normalize();
        louvers.slab(
            slat_p,
            tx * (half_x - 0.012),
            slant_y * 0.013,
            slant_n * 0.0022,
        );
    }
}
