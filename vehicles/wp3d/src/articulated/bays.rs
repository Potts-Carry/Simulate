//! Open nose and main landing-gear wheel wells, structural ribs/bulkheads/uplocks/hydraulic
//! plumbing, and flush-closing articulated clamshell gear doors with stiffened inner liners.
//!
//! - Nose wheel bay: `FS 187.0..272.0`, `BL ±18 in` (matching `fuselage` ventral cutout).
//! - Main wheel bays: `FS 515.0..635.0`, `BL ±187.0 ± 21.2 in` inside inboard nacelles `#2`/`#3`.

use glam::Vec3;

mod doors;

use crate::drawing::{INCH_M, fs_to_y, wl_to_z};
use crate::fuselage::windshield_spec::{NOSE_BAY_FS_IN, NOSE_BAY_HALF_BL_IN};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::powerplant::nacelles::{MAIN_BAY_ROOF_WL_IN, main_bay_opening_grid};
use crate::powerplant::{CHROME_OLEO, GUNMETAL, WHEEL_WELL_ZINC};
use crate::stations::{NACELLE_SPECS, interpolate_fuselage};

use super::motion::Leg;
use doors::build_door_pair;

const NOSE_BAY_HALF_W_M: f32 = NOSE_BAY_HALF_BL_IN * INCH_M;
const NOSE_BAY_ROOF_WL_IN: f32 = 122.0;

/// Builds nose & port/starboard main wheel-well interiors, structural hardware, and doors.
pub(super) fn build_wheel_wells_and_doors(prims: &mut Vec<Wp3dMeshPrim>) {
    let nose_opening = nose_bay_opening_grid();
    build_bay_assembly(
        prims,
        "Nose",
        &nose_opening,
        0.0,
        wl_to_z(NOSE_BAY_ROOF_WL_IN),
        Leg::nose(),
        ("NoseGearDoorLeft", "NoseGearDoorRight"),
    );

    for (spec_idx, label, door_names) in [
        (
            1_usize,
            "MainLeft",
            ("MainLeftGearDoorOutboard", "MainLeftGearDoorInboard"),
        ),
        (
            2_usize,
            "MainRight",
            ("MainRightGearDoorInboard", "MainRightGearDoorOutboard"),
        ),
    ] {
        if let Some(spec) = NACELLE_SPECS.get(spec_idx) {
            let opening = main_bay_opening_grid(spec);
            let leg = Leg::main(spec.bl_in.signum());
            build_bay_assembly(
                prims,
                label,
                &opening,
                leg.pivot.x,
                wl_to_z(MAIN_BAY_ROOF_WL_IN),
                leg,
                door_names,
            );
        }
    }
}

/// Samples the nose fuselage belly grid across `FS 187..272`, `BL ±18 in` (port to starboard).
fn nose_bay_opening_grid() -> Vec<Vec<Vec3>> {
    const ROWS: usize = 16;
    const COLS: usize = 12;
    let (fs0, fs1) = NOSE_BAY_FS_IN;
    (0..=ROWS)
        .map(|ir| {
            let fs = fs0 + (fs1 - fs0) * (ir as f32 / ROWS as f32);
            let st = interpolate_fuselage(fs);
            let half_w = (st.half_width_in * INCH_M).max(NOSE_BAY_HALF_W_M + 0.05);
            let rz = (st.center_wl_in - st.lower_wl_in) * INCH_M;
            let y = fs_to_y(fs);
            (0..=COLS)
                .map(|ic| {
                    let frac = (ic as f32 / COLS as f32) * 2.0 - 1.0;
                    let x = frac * NOSE_BAY_HALF_W_M;
                    let sin_t = (x / half_w).clamp(-0.98, 0.98);
                    let cos_t = (1.0 - sin_t * sin_t).max(0.0).sqrt();
                    let z = wl_to_z(st.center_wl_in) - rz * cos_t;
                    Vec3::new(x, y, z)
                })
                .collect()
        })
        .collect()
}

fn build_bay_assembly(
    prims: &mut Vec<Wp3dMeshPrim>,
    label: &str,
    opening: &[Vec<Vec3>],
    centre_x: f32,
    roof_z: f32,
    leg: Leg,
    door_names: (&str, &str),
) {
    let bay_root = format!("/Wp3d/Gear/{label}Bay");
    prims.push(build_bay_liner(&bay_root, opening, centre_x, roof_z));
    prims.extend(build_bay_structure(
        &bay_root, opening, centre_x, roof_z, leg,
    ));
    let cols = opening.first().map_or(0, Vec::len);
    let mid = cols / 2;
    if cols >= 3 {
        prims.extend(build_door_pair(
            door_names.0,
            opening,
            0,
            mid,
            true,
            leg.side == 0.0,
        ));
        prims.extend(build_door_pair(
            door_names.1,
            opening,
            mid,
            cols.saturating_sub(1),
            false,
            leg.side == 0.0,
        ));
    }
}

fn build_bay_liner(
    bay_root: &str,
    opening: &[Vec<Vec3>],
    centre_x: f32,
    roof_z: f32,
) -> Wp3dMeshPrim {
    let mut interior = MeshBuilder::new();
    let left: Vec<Vec3> = opening.iter().filter_map(|r| r.first().copied()).collect();
    let right: Vec<Vec3> = opening.iter().filter_map(|r| r.last().copied()).collect();
    let lift =
        |pts: &[Vec3]| -> Vec<Vec3> { pts.iter().map(|&p| Vec3::new(p.x, p.y, roof_z)).collect() };
    let mid_y = left
        .first()
        .zip(left.last())
        .map_or(0.0, |(a, b)| 0.5 * (a.y + b.y));
    let centre = Vec3::new(centre_x, mid_y, roof_z - 0.5);
    // Inward-facing port & starboard bay walls + ceiling + fore/aft bulkheads.
    interior.loft_open(
        &[left.clone(), lift(&left)],
        Inside::Point(centre - Vec3::X * 10.0),
    );
    interior.loft_open(
        &[right.clone(), lift(&right)],
        Inside::Point(centre + Vec3::X * 10.0),
    );
    let roof_rows: Vec<Vec<Vec3>> = opening.iter().map(|r| lift(r)).collect();
    interior.loft_open(&roof_rows, Inside::Point(centre + Vec3::Z * 10.0));
    for (row, inward_y) in [(opening.first(), Vec3::NEG_Y), (opening.last(), Vec3::Y)] {
        if let Some(row) = row {
            let mut ring = row.clone();
            ring.extend(row.iter().rev().map(|&p| Vec3::new(p.x, p.y, roof_z)));
            interior.polygon(&ring, inward_y);
        }
    }
    fixed(
        &format!("{bay_root}/BayInterior"),
        Wp3dPartRole::CabinExterior,
        WHEEL_WELL_ZINC,
        interior,
    )
}

fn build_bay_structure(
    bay_root: &str,
    opening: &[Vec<Vec3>],
    centre_x: f32,
    roof_z: f32,
    leg: Leg,
) -> Vec<Wp3dMeshPrim> {
    let mut structure = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut lines = MeshBuilder::new();
    let left: Vec<Vec3> = opening.iter().filter_map(|r| r.first().copied()).collect();
    let right: Vec<Vec3> = opening.iter().filter_map(|r| r.last().copied()).collect();

    add_ribs_and_stringers(&mut structure, opening, &left, &right, centre_x, roof_z);
    add_bulkhead_flanges(&mut structure, opening, roof_z);
    add_trunnion_and_uplock(&mut structure, &mut hardware, leg, roof_z);
    add_door_hinges_and_lines(&mut hardware, &mut lines, &left, &right, centre_x, roof_z);

    vec![
        fixed(
            &format!("{bay_root}/BayStructure"),
            Wp3dPartRole::CabinExterior,
            WHEEL_WELL_ZINC,
            structure,
        ),
        fixed(
            &format!("{bay_root}/BayHardware"),
            Wp3dPartRole::CabinExterior,
            GUNMETAL,
            hardware,
        ),
        fixed(
            &format!("{bay_root}/BayHydraulicLines"),
            Wp3dPartRole::CabinExterior,
            CHROME_OLEO,
            lines,
        ),
    ]
}

fn add_ribs_and_stringers(
    mesh: &mut MeshBuilder,
    opening: &[Vec<Vec3>],
    left: &[Vec3],
    right: &[Vec3],
    centre_x: f32,
    roof_z: f32,
) {
    // Longitudinal sidewall stringers along port & starboard bay walls.
    for rail in [left, right] {
        for pair in rail.windows(2) {
            let [a, b] = pair else { continue };
            let inward_x = (centre_x - a.x).signum();
            for frac in [0.12_f32, 0.48, 0.82] {
                let pa = Vec3::new(a.x + inward_x * 0.012, a.y, a.z + (roof_z - a.z) * frac);
                let pb = Vec3::new(b.x + inward_x * 0.012, b.y, b.z + (roof_z - b.z) * frac);
                mesh.slab(
                    0.5 * (pa + pb),
                    Vec3::X * 0.010,
                    0.5 * (pb - pa),
                    Vec3::Z * 0.012,
                );
            }
        }
    }
    // 5 transverse structural ring frames along the bay ceiling & sidewalls.
    let n = opening.len().saturating_sub(1);
    for frac in [0.10_f32, 0.30, 0.52, 0.74, 0.90] {
        let idx = ((frac * n as f32).round() as usize).min(n);
        let Some(row) = opening.get(idx) else {
            continue;
        };
        let (Some(&l_bot), Some(&r_bot)) = (row.first(), row.last()) else {
            continue;
        };
        for bot in [l_bot, r_bot] {
            let inward_x = (centre_x - bot.x).signum();
            let mid_z = 0.5 * (bot.z + 0.02 + roof_z);
            let half_z = 0.5 * (roof_z - bot.z - 0.02).max(0.04);
            mesh.slab(
                Vec3::new(bot.x + inward_x * 0.016, bot.y, mid_z),
                Vec3::X * 0.014,
                Vec3::Y * 0.012,
                Vec3::Z * half_z,
            );
        }
        // Overhead structural arch flange (trimmed thin so stowed tyre clears cleanly).
        let mid_x = 0.5 * (l_bot.x + r_bot.x);
        let half_x = 0.5 * (r_bot.x - l_bot.x).abs();
        mesh.slab(
            Vec3::new(mid_x, l_bot.y, roof_z - 0.014),
            Vec3::X * half_x,
            Vec3::Y * 0.012,
            Vec3::Z * 0.012,
        );
    }
}

fn add_bulkhead_flanges(mesh: &mut MeshBuilder, opening: &[Vec<Vec3>], roof_z: f32) {
    for (row, inward_y) in [(opening.first(), Vec3::NEG_Y), (opening.last(), Vec3::Y)] {
        let Some(row) = row else { continue };
        let (Some(&l), Some(&r)) = (row.first(), row.last()) else {
            continue;
        };
        let z_bot = l.z.min(r.z) + 0.03;
        let mid_z = 0.5 * (z_bot + roof_z);
        let half_z = 0.5 * (roof_z - z_bot).max(0.05);
        for frac in [0.25_f32, 0.50, 0.75] {
            let x = l.x + (r.x - l.x) * frac;
            mesh.slab(
                Vec3::new(x, l.y, mid_z) + inward_y * 0.012,
                Vec3::X * 0.012,
                inward_y * 0.010,
                Vec3::Z * half_z,
            );
        }
        // Stamped circular lightening-hole reinforcement flange at bulkhead centre.
        let c = Vec3::new(0.5 * (l.x + r.x), l.y, mid_z);
        let rad = (0.24 * (r.x - l.x).abs()).min(0.14);
        mesh.tube(c, c + inward_y * 0.016, rad, rad * 0.88, 20);
    }
}

fn add_trunnion_and_uplock(
    structure: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
    leg: Leg,
    roof_z: f32,
) {
    let spread = if leg.side == 0.0 { 0.25_f32 } else { 0.35_f32 };
    for sx in [-1.0_f32, 1.0] {
        let x = leg.pivot.x + sx * spread;
        let mid_z = 0.5 * (leg.pivot.z + roof_z);
        let half_z = 0.5 * (roof_z - leg.pivot.z).max(0.05) + 0.03;
        structure.slab(
            Vec3::new(x, leg.pivot.y, mid_z),
            Vec3::X * 0.018,
            Vec3::Y * 0.085,
            Vec3::Z * half_z,
        );
        hardware.tube(
            Vec3::new(x - 0.025, leg.pivot.y, leg.pivot.z),
            Vec3::new(x + 0.025, leg.pivot.y, leg.pivot.z),
            0.058,
            0.058,
            18,
        );
    }
    // Forward drag-brace anchor clevis & roof-mounted hydraulic uplock latch box.
    let [drag_anchor_rel, _] = leg.drag();
    let anchor = leg.pivot + drag_anchor_rel;
    let clevis_x = if leg.side == 0.0 { 0.095_f32 } else { 0.13_f32 };
    for sx in [-1.0_f32, 1.0] {
        hardware.slab(
            anchor + Vec3::new(sx * clevis_x, 0.0, 0.03),
            Vec3::X * 0.014,
            Vec3::Y * 0.042,
            Vec3::Z * 0.048,
        );
    }
    // Uplock hook assembly tucked near the bay ceiling ahead of the stowed wheel.
    let uplock = Vec3::new(leg.pivot.x, anchor.y - 0.15, roof_z - 0.045);
    hardware.slab(uplock, Vec3::X * 0.065, Vec3::Y * 0.055, Vec3::Z * 0.032);
    hardware.tube(
        uplock - Vec3::X * 0.08,
        uplock + Vec3::X * 0.08,
        0.018,
        0.018,
        12,
    );
}

fn add_door_hinges_and_lines(
    hardware: &mut MeshBuilder,
    lines: &mut MeshBuilder,
    left: &[Vec3],
    right: &[Vec3],
    centre_x: f32,
    roof_z: f32,
) {
    let n = left.len().saturating_sub(1);
    if n < 3 {
        return;
    }
    for rail in [left, right] {
        for frac in [0.12_f32, 0.38, 0.64, 0.88] {
            let idx = ((frac * n as f32).round() as usize).min(n);
            let Some(&p) = rail.get(idx) else { continue };
            let inward_x = (centre_x - p.x).signum();
            let base = p + Vec3::new(inward_x * 0.016, 0.0, 0.022);
            for dy in [-0.036_f32, 0.036] {
                hardware.slab(
                    base + Vec3::Y * dy,
                    Vec3::X * 0.015,
                    Vec3::Y * 0.008,
                    Vec3::Z * 0.016,
                );
            }
            hardware.tube(
                base - Vec3::Y * 0.044,
                base + Vec3::Y * 0.044,
                0.006,
                0.006,
                10,
            );
        }
        // Hydraulic door actuator jack at forward end of each door rail.
        if let Some(&p) = rail.get((0.14 * n as f32).round() as usize) {
            let inward_x = (centre_x - p.x).signum();
            let jack0 = Vec3::new(p.x + inward_x * 0.032, p.y, (p.z + 0.28).min(roof_z - 0.05));
            let jack1 = jack0 + Vec3::new(inward_x * 0.016, -0.24, -0.02);
            hardware.tube(jack0, jack1, 0.020, 0.020, 12);
            hardware.tube(
                jack1,
                jack1 + Vec3::new(0.0, -0.10, -0.01),
                0.010,
                0.010,
                10,
            );
        }
    }
    // Dual rigid chrome hydraulic lines + Adel clamps running along the starboard bay wall.
    for (dz, rad) in [(0.055_f32, 0.0075_f32), (0.085, 0.0060)] {
        let pts: Vec<Vec3> = right
            .iter()
            .map(|&p| Vec3::new(p.x - 0.028, p.y, (roof_z - dz).max(p.z + 0.06)))
            .collect();
        lines.conduit(&pts, rad, 8);
    }
    for frac in [0.16_f32, 0.42, 0.68, 0.86] {
        let idx = ((frac * n as f32).round() as usize).min(n);
        if let Some(&p) = right.get(idx) {
            hardware.slab(
                Vec3::new(p.x - 0.024, p.y, roof_z - 0.070),
                Vec3::X * 0.012,
                Vec3::Y * 0.010,
                Vec3::Z * 0.028,
            );
        }
    }
}
