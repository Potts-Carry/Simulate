//! Structural ribs, bulkheads, hydraulic lines, trunnion mounts, and gear-door
//! hinge/actuator hardware inside the P-38G nose and main wheel wells.
//!
//! All coordinates are derived directly from the opening grid and clamped inside
//! the host mould line so no bay member protrudes through the exterior skin or
//! intrudes into the stowed wheel envelope.

use glam::{DMat4, Vec3};

use crate::bays::Bay;
use crate::drawing::fs_to_y;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, part};
use crate::stations::{BOOM_X, CHROME_OLEO, GUNMETAL, WHEEL_WELL_ZINC, interpolate_boom};

/// Upper boom skin height at `(x, y)` on boom `side` (`-1` port, `+1` starboard).
pub(crate) fn boom_upper_skin_z(side: f32, x: f32, y: f32) -> f32 {
    let (z_mid, half_w, z_top, _, _, _) = interpolate_boom(y);
    let u = ((x - side * BOOM_X).abs() / half_w.max(1e-4)).min(0.995);
    let sin_t = u.powf(1.0 / 0.86);
    let cos_t = (1.0 - sin_t * sin_t).max(0.0).sqrt();
    z_mid + cos_t.powf(0.86) * (z_top - z_mid)
}

/// Evaluates the bay roof height at `(x, y)`, staying strictly inside the host skin.
pub(crate) fn bay_roof_z(bay: Bay, x: f32, y: f32) -> f32 {
    if bay.centre_x == 0.0 {
        crate::bays::nose_well_roof(x, y)
    } else {
        let side = bay.centre_x.signum();
        let dx = (x - bay.centre_x).abs();
        let arch = (0.519 - 1.05 * (y + 2.30).powi(2)).max(0.10);
        let raw = (arch - 1.4 * dx.powi(2)).max(0.063);
        let skin_limit = boom_upper_skin_z(side, x, y) - 0.014;
        raw.min(skin_limit)
    }
}

/// Builds structural ribs, stringers, bulkhead stiffeners, trunnion gussets,
/// bay-side door hinge brackets, and hydraulic tubing for one wheel well.
pub(crate) fn build_bay_details(path: &str, opening: &[Vec<Vec3>], bay: Bay) -> Vec<P38MeshPrim> {
    let mut structure = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut lines = MeshBuilder::new();

    let (Some(front), Some(aft)) = (opening.first(), opening.last()) else {
        return Vec::new();
    };
    let left_rail = rail_edge(opening, true);
    let right_rail = rail_edge(opening, false);
    add_sidewall_stringers(&mut structure, &left_rail, &right_rail, bay);
    add_transverse_ribs(&mut structure, opening, bay);
    add_bulkhead_stiffeners(&mut structure, front, Vec3::NEG_Y, bay);
    add_bulkhead_stiffeners(&mut structure, aft, Vec3::Y, bay);
    add_trunnion_brackets(&mut structure, &mut hardware, bay);
    add_bay_hinge_and_actuator_mounts(&mut hardware, &left_rail, &right_rail, bay);
    add_hydraulic_lines(&mut lines, &mut hardware, &left_rail, &right_rail, bay);

    vec![
        part(
            &format!("{path}/BayStructure"),
            P38PartRole::CabinExterior,
            WHEEL_WELL_ZINC,
            DMat4::IDENTITY,
            structure,
        ),
        part(
            &format!("{path}/BayHardware"),
            P38PartRole::CabinExterior,
            GUNMETAL,
            DMat4::IDENTITY,
            hardware,
        ),
        part(
            &format!("{path}/BayHydraulicLines"),
            P38PartRole::CabinExterior,
            CHROME_OLEO,
            DMat4::IDENTITY,
            lines,
        ),
    ]
}

/// Appends door-side hinge knuckles, end stiffening ribs, and a forward actuating
/// horn onto a gear door liner mesh (in door-local coordinates about the hinge pivot).
pub(crate) fn append_door_hardware(
    mesh: &mut MeshBuilder,
    outer: &[Vec<Vec3>],
    hinge_first: bool,
    is_nose: bool,
) {
    let cols = outer.first().map_or(0, Vec::len);
    if outer.len() < 4 || cols < 2 {
        return;
    }
    let hinge_col = if hinge_first { 0 } else { cols - 1 };
    let free_col = if hinge_first { cols - 1 } else { 0 };
    // Four coaxial hinge knuckles along the door's hinge edge.
    let n = outer.len() - 1;
    for frac in [0.10_f32, 0.36, 0.64, 0.90] {
        let idx = ((frac * n as f32).round() as usize).min(n);
        let Some(row) = outer.get(idx) else { continue };
        let (Some(&h), Some(&f)) = (row.get(hinge_col), row.get(free_col)) else {
            continue;
        };
        let inward_x = (f - h).normalize_or(Vec3::X);
        let pin_c = h + Vec3::Z * 0.008 + inward_x * 0.008;
        mesh.tube(
            pin_c - Vec3::Y * 0.024,
            pin_c + Vec3::Y * 0.024,
            0.0065,
            0.0065,
            10,
        );
        // Strap foot bonded to the door liner.
        let strap_c = h + Vec3::Z * 0.0035 + inward_x * 0.022;
        mesh.slab(strap_c, inward_x * 0.018, Vec3::Y * 0.014, Vec3::Z * 0.0025);
    }
    // End stiffening ribs & forward actuating horn clear of the stowed tire.
    let rib_fracs: &[f32] = if is_nose {
        &[0.06, 0.22, 0.42, 0.60]
    } else {
        &[0.06, 0.22, 0.38, 0.94]
    };
    for &frac in rib_fracs {
        let idx = ((frac * n as f32).round() as usize).min(n);
        let Some(row) = outer.get(idx) else { continue };
        for pair in row.windows(2) {
            let [a, b] = pair else { continue };
            let mid = (*a + *b) * 0.5 + Vec3::Z * 0.006;
            let span = (*b - *a) * 0.5;
            if span.length() > 1e-4 {
                mesh.slab(mid, span, Vec3::Y * 0.006, Vec3::Z * 0.005);
            }
        }
    }
    // Forward actuating horn & clevis near the forward bay end (clear of stowed wheel).
    let horn_idx = ((0.12 * n as f32).round() as usize).min(n);
    if let Some(row) = outer.get(horn_idx)
        && let (Some(&h), Some(&f)) = (row.get(hinge_col), row.get(free_col))
    {
        let dir = (f - h).normalize_or(Vec3::X);
        let base = h + dir * 0.055 + Vec3::Z * 0.005;
        let tip = base + Vec3::Z * 0.052 - dir * 0.018;
        mesh.slab(
            base + Vec3::Z * 0.003,
            dir * 0.022,
            Vec3::Y * 0.018,
            Vec3::Z * 0.003,
        );
        mesh.tube(base, tip, 0.007, 0.0055, 10);
        mesh.tube(
            tip - Vec3::Y * 0.010,
            tip + Vec3::Y * 0.010,
            0.008,
            0.008,
            10,
        );
    }
}

fn rail_edge(opening: &[Vec<Vec3>], first: bool) -> Vec<Vec3> {
    opening
        .iter()
        .filter_map(|row| if first { row.first() } else { row.last() }.copied())
        .collect()
}

fn add_sidewall_stringers(mesh: &mut MeshBuilder, left: &[Vec3], right: &[Vec3], bay: Bay) {
    for rail in [left, right] {
        for pair in rail.windows(2) {
            let [a, b] = pair else { continue };
            let inward_x = (bay.centre_x - a.x).signum();
            let za_top = bay_roof_z(bay, a.x, a.y);
            let zb_top = bay_roof_z(bay, b.x, b.y);
            for frac in [0.06_f32, 0.45, 0.80] {
                let pa = Vec3::new(a.x + inward_x * 0.008, a.y, a.z + (za_top - a.z) * frac);
                let pb = Vec3::new(b.x + inward_x * 0.008, b.y, b.z + (zb_top - b.z) * frac);
                let mid = (pa + pb) * 0.5;
                let along = (pb - pa) * 0.5;
                let half_h = if frac < 0.1 { 0.012 } else { 0.008 };
                mesh.slab(mid, Vec3::X * 0.007, along, Vec3::Z * half_h);
            }
        }
    }
}

fn add_transverse_ribs(mesh: &mut MeshBuilder, opening: &[Vec<Vec3>], bay: Bay) {
    let rib_ys: &[f32] = if bay.centre_x == 0.0 {
        &[2.26, 1.94, 1.56, 1.18, 0.82]
    } else {
        &[-0.72, -1.02, -1.34, -1.62, -2.98]
    };
    for &target_y in rib_ys {
        let Some(row) = opening.iter().min_by(|a, b| {
            let ay = a.first().map_or(0.0, |p| p.y);
            let by = b.first().map_or(0.0, |p| p.y);
            (ay - target_y).abs().total_cmp(&(by - target_y).abs())
        }) else {
            continue;
        };
        let (Some(&l_bot), Some(&r_bot)) = (row.first(), row.last()) else {
            continue;
        };
        // Sidewall vertical posts of the rib frame.
        for bot in [l_bot, r_bot] {
            let inward_x = (bay.centre_x - bot.x).signum();
            let z_top = bay_roof_z(bay, bot.x, bot.y) - 0.006;
            let mid_z = 0.5 * (bot.z + 0.018 + z_top);
            let half_z = 0.5 * (z_top - (bot.z + 0.018)).max(0.02);
            mesh.slab(
                Vec3::new(bot.x + inward_x * 0.012, bot.y, mid_z),
                Vec3::X * 0.010,
                Vec3::Y * 0.009,
                Vec3::Z * half_z,
            );
        }
        // Overhead arch beam following the roof contour.
        let pts: Vec<Vec3> = row
            .iter()
            .map(|&p| Vec3::new(p.x, p.y, bay_roof_z(bay, p.x, p.y) - 0.014))
            .collect();
        for pair in pts.windows(2) {
            let [a, b] = pair else { continue };
            let mid = (*a + *b) * 0.5;
            let span = (*b - *a) * 0.5;
            if span.length() > 1e-4 {
                mesh.slab(mid, span, Vec3::Y * 0.009, Vec3::Z * 0.011);
            }
        }
    }
    // Sidewall-only stiffener posts flanking the stowed tire (full roof stays clear).
    let side_ys: &[f32] = if bay.centre_x == 0.0 {
        &[0.36, 0.04]
    } else {
        &[-2.02, -2.54]
    };
    for &target_y in side_ys {
        let Some(row) = opening.iter().min_by(|a, b| {
            let ay = a.first().map_or(0.0, |p| p.y);
            let by = b.first().map_or(0.0, |p| p.y);
            (ay - target_y).abs().total_cmp(&(by - target_y).abs())
        }) else {
            continue;
        };
        let (Some(&l_bot), Some(&r_bot)) = (row.first(), row.last()) else {
            continue;
        };
        for bot in [l_bot, r_bot] {
            let inward_x = (bay.centre_x - bot.x).signum();
            let z_top = bay_roof_z(bay, bot.x, bot.y) - 0.010;
            let mid_z = 0.5 * (bot.z + 0.02 + z_top);
            let half_z = 0.5 * (z_top - (bot.z + 0.02)).max(0.02);
            mesh.slab(
                Vec3::new(bot.x + inward_x * 0.009, bot.y, mid_z),
                Vec3::X * 0.007,
                Vec3::Y * 0.008,
                Vec3::Z * half_z,
            );
        }
    }
}

fn add_bulkhead_stiffeners(mesh: &mut MeshBuilder, row: &[Vec3], inward_y: Vec3, bay: Bay) {
    let (Some(&left), Some(&right)) = (row.first(), row.last()) else {
        return;
    };
    let y = left.y;
    for frac in [0.25_f32, 0.50, 0.75] {
        let x = left.x + (right.x - left.x) * frac;
        let z_bot = left.z.min(right.z) + 0.02;
        let z_top = bay_roof_z(bay, x, y) - 0.012;
        if z_top > z_bot + 0.04 {
            mesh.slab(
                Vec3::new(x, y, 0.5 * (z_bot + z_top)) + inward_y * 0.009,
                Vec3::X * 0.008,
                inward_y * 0.008,
                Vec3::Z * (0.5 * (z_top - z_bot)),
            );
        }
    }
    // Stamped circular lightening-hole bezel ring near the bulkhead centre.
    let cx = 0.5 * (left.x + right.x);
    let cz = 0.5 * (left.z.min(right.z) + bay_roof_z(bay, cx, y));
    let r = (0.28 * (right.x - left.x).abs()).min(0.085);
    let c = Vec3::new(cx, y, cz);
    mesh.tube(c, c + inward_y * 0.012, r, r * 0.88, 20);
}

fn add_trunnion_brackets(structure: &mut MeshBuilder, hardware: &mut MeshBuilder, bay: Bay) {
    let (pivot, drag_y, drag_z) = if bay.centre_x == 0.0 {
        (Vec3::new(0.0, 1.742, -0.35), 1.742 - 1.24, -0.35 + 0.014)
    } else {
        let side = bay.centre_x.signum();
        let x_axle = side * 0.5 * crate::drawing::MAIN_TREAD_IN * crate::drawing::INCH_M;
        let px = x_axle - side * (0.5 * 13.0 * crate::drawing::INCH_M + 0.077);
        (
            Vec3::new(px, fs_to_y(179.875), -0.18),
            fs_to_y(179.875) - 1.24,
            -0.18 + 0.132,
        )
    };
    // Dual forged trunnion cheek plates bridging from the bay ceiling down to the leg pivot.
    for s in [-1.0_f32, 1.0] {
        let x = pivot.x + s * 0.094;
        let z_top = bay_roof_z(bay, x, pivot.y) - 0.008;
        if z_top > pivot.z + 0.02 {
            structure.slab(
                Vec3::new(x, pivot.y, 0.5 * (pivot.z + z_top)),
                Vec3::X * 0.011,
                Vec3::Y * 0.048,
                Vec3::Z * (0.5 * (z_top - pivot.z) + 0.02),
            );
        }
        hardware.tube(
            Vec3::new(pivot.x + s * 0.082, pivot.y, pivot.z),
            Vec3::new(pivot.x + s * 0.108, pivot.y, pivot.z),
            0.036,
            0.036,
            16,
        );
    }
    // Drag-strut aft anchor clevis ears.
    for s in [-1.0_f32, 1.0] {
        let x = pivot.x + s * 0.082;
        hardware.slab(
            Vec3::new(x, drag_y, drag_z + 0.022),
            Vec3::X * 0.009,
            Vec3::Y * 0.028,
            Vec3::Z * 0.036,
        );
    }
}

fn add_bay_hinge_and_actuator_mounts(
    hardware: &mut MeshBuilder,
    left: &[Vec3],
    right: &[Vec3],
    bay: Bay,
) {
    let n = left.len().saturating_sub(1);
    if n < 3 {
        return;
    }
    for rail in [left, right] {
        for frac in [0.10_f32, 0.36, 0.64, 0.90] {
            let idx = ((frac * n as f32).round() as usize).min(n);
            let Some(&p) = rail.get(idx) else { continue };
            let inward_x = (bay.centre_x - p.x).signum();
            // Twin bay-side clevis ears straddling the door-side hinge knuckle.
            let base = p + Vec3::new(inward_x * 0.012, 0.0, 0.014);
            for dy in [-0.030_f32, 0.030] {
                hardware.slab(
                    base + Vec3::Y * dy,
                    Vec3::X * 0.011,
                    Vec3::Y * 0.005,
                    Vec3::Z * 0.012,
                );
            }
            hardware.tube(
                base - Vec3::Y * 0.036,
                base + Vec3::Y * 0.036,
                0.004,
                0.004,
                8,
            );
        }
        // Forward bay-side door actuator bellcrank & hydraulic jack cylinder.
        let act_idx = ((0.12 * n as f32).round() as usize).min(n);
        if let Some(&p) = rail.get(act_idx) {
            let inward_x = (bay.centre_x - p.x).signum();
            let z_top = bay_roof_z(bay, p.x, p.y) - 0.030;
            let mount = Vec3::new(p.x + inward_x * 0.022, p.y, z_top.min(p.z + 0.24));
            let jack_end = mount + Vec3::new(inward_x * 0.012, -0.18, -0.02);
            hardware.slab(mount, Vec3::X * 0.012, Vec3::Y * 0.020, Vec3::Z * 0.018);
            hardware.tube(mount, jack_end, 0.016, 0.016, 12);
            hardware.tube(
                jack_end,
                jack_end + Vec3::new(0.0, -0.08, -0.01),
                0.007,
                0.007,
                10,
            );
        }
    }
}

fn add_hydraulic_lines(
    lines: &mut MeshBuilder,
    clamps: &mut MeshBuilder,
    left: &[Vec3],
    right: &[Vec3],
    bay: Bay,
) {
    // Route dual rigid hydraulic lines + conduit along the upper inboard wall of the bay.
    let left_abs = left.first().map_or(0.0_f32, |p| p.x.abs());
    let right_abs = right.first().map_or(0.0_f32, |p| p.x.abs());
    let rail = if left_abs <= right_abs { left } else { right };
    let n = rail.len();
    if n < 3 {
        return;
    }
    for (dz, rad) in [(0.042_f32, 0.0055_f32), (0.062, 0.0045)] {
        let pts: Vec<Vec3> = rail
            .iter()
            .map(|&p| {
                let inward_x = (bay.centre_x - p.x).signum();
                let z = (bay_roof_z(bay, p.x, p.y) - dz).max(p.z + 0.05);
                Vec3::new(p.x + inward_x * 0.020, p.y, z)
            })
            .collect();
        for pair in pts.windows(2) {
            let [a, b] = pair else { continue };
            lines.tube(*a, *b, rad, rad, 8);
        }
    }
    // Adel clamps every ~20% along the bay wall.
    for frac in [0.14_f32, 0.34, 0.56, 0.78] {
        let idx = ((frac * (n - 1) as f32).round() as usize).min(n - 1);
        let Some(&p) = rail.get(idx) else { continue };
        let inward_x = (bay.centre_x - p.x).signum();
        let z = (bay_roof_z(bay, p.x, p.y) - 0.052).max(p.z + 0.05);
        clamps.slab(
            Vec3::new(p.x + inward_x * 0.016, p.y, z),
            Vec3::X * 0.010,
            Vec3::Y * 0.007,
            Vec3::Z * 0.020,
        );
    }
}
