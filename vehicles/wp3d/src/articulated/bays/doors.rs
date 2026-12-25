//! Flush-closing articulated nose and main landing-gear clamshell doors with stiffened
//! zinc-chromate inner liners, hinge knuckles, and hydraulic actuating horns.

use std::f32::consts::PI;

use glam::{DMat4, DVec3, Vec3};

use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, part};
use crate::powerplant::WHEEL_WELL_ZINC;
use crate::stations::NOAA_GULL_GREY;

const DOOR_LINER_THICKNESS_M: f32 = 0.008;
/// How far past vertical the open nose doors stand, radians (`+-0.13`).
const NOSE_DOOR_SPLAY_RAD: f32 = 0.33;
/// The same for the main doors. Estimated: enough for the swinging tyres to pass between them;
/// no photograph shows the angle well enough to measure it.
const MAIN_DOOR_SPLAY_RAD: f32 = 0.09;

/// Builds one flush-closing gear door outer skin and its stiffened interior liner.
pub(super) fn build_door_pair(
    door_name: &str,
    opening: &[Vec<Vec3>],
    from: usize,
    to: usize,
    hinge_first: bool,
    is_nose: bool,
) -> [Wp3dMeshPrim; 2] {
    let hinge_col = if hinge_first { from } else { to };
    let free_col = if hinge_first { to } else { from };
    let mid_row = opening.get(opening.len() / 2);
    let pivot = mid_row
        .and_then(|r| r.get(hinge_col))
        .copied()
        .unwrap_or(Vec3::ZERO);
    let free = mid_row
        .and_then(|r| r.get(free_col))
        .copied()
        .unwrap_or(pivot);
    let local: Vec<Vec<Vec3>> = opening
        .iter()
        .map(|r| {
            r.iter()
                .skip(from)
                .take(to + 1 - from)
                .map(|&p| p - pivot)
                .collect()
        })
        .collect();
    let mut outer = MeshBuilder::new();
    outer.loft_open(&local, Inside::Point(Vec3::new(0.0, 0.0, 1.0)));

    // The free edge swings down until the door hangs vertically (`ext_03`), then on until it
    // splays outboard: the nose doors clearly (fitted in `ext_04`, `ext_05` and `ext_06`), the
    // main doors slightly.
    let reach = free - pivot;
    let splay = if is_nose {
        NOSE_DOOR_SPLAY_RAD
    } else {
        MAIN_DOOR_SPLAY_RAD
    };
    let hang = 0.5 * PI + reach.z.atan2(reach.x.abs()) + splay;
    let sign = if reach.x > 0.0 { 1.0_f64 } else { -1.0_f64 };
    let rail = opening
        .first()
        .and_then(|r| r.get(hinge_col))
        .map_or(DVec3::Y, |p| (*p - pivot).as_dvec3().normalize_or(DVec3::Y));
    let axis = rail * (sign * f64::from(hang));
    let rest = DMat4::from_translation(pivot.as_dvec3());

    let mut skin_prim = part(
        &format!("/Wp3d/Gear/Doors/{door_name}"),
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        rest,
        outer,
    );
    skin_prim.custom_hinge_axis = Some(axis);

    let mut liner = build_door_liner(&local, hinge_first, is_nose);
    let mut liner_prim = part(
        &format!("/Wp3d/Gear/{door_name}Liner"),
        Wp3dPartRole::CabinExterior,
        WHEEL_WELL_ZINC,
        rest,
        std::mem::take(&mut liner),
    );
    liner_prim.custom_hinge_axis = Some(axis);
    [skin_prim, liner_prim]
}

fn build_door_liner(local: &[Vec<Vec3>], hinge_first: bool, is_nose: bool) -> MeshBuilder {
    let inward = Vec3::Z * DOOR_LINER_THICKNESS_M;
    let inner: Vec<Vec<Vec3>> = local
        .iter()
        .map(|row| row.iter().map(|&p| p + inward).collect())
        .collect();
    let mut mesh = MeshBuilder::new();
    mesh.loft_open(&inner, Inside::Point(Vec3::NEG_Z));
    // Edge return flanges sealing the door perimeter.
    if let (Some(front), Some(aft)) = (local.first(), local.last()) {
        for (row, out) in [(front, Vec3::Y), (aft, Vec3::NEG_Y)] {
            for edge in row.windows(2) {
                if let [a, b] = edge {
                    mesh.polygon(&[*a, *b, *b + inward, *a + inward], out);
                }
            }
        }
    }
    // Pressed interior stiffener cross-ribs & coaxial hinge knuckles (`ext_05`).
    let n = local.len().saturating_sub(1);
    let cols = local.first().map_or(0, Vec::len);
    let hinge_col = if hinge_first {
        0
    } else {
        cols.saturating_sub(1)
    };
    let free_col = if hinge_first {
        cols.saturating_sub(1)
    } else {
        0
    };
    for frac in [0.12_f32, 0.34, 0.58, 0.84] {
        let idx = ((frac * n as f32).round() as usize).min(n);
        let Some(row) = local.get(idx) else { continue };
        for pair in row.windows(2) {
            if let [a, b] = pair {
                let mid = 0.5 * (*a + *b) + Vec3::Z * (DOOR_LINER_THICKNESS_M + 0.009);
                mesh.slab(mid, 0.5 * (*b - *a), Vec3::Y * 0.010, Vec3::Z * 0.008);
            }
        }
        if let (Some(&h), Some(&f)) = (row.get(hinge_col), row.get(free_col)) {
            let dir = (f - h).normalize_or(Vec3::X);
            let knuckle = h + Vec3::Z * 0.016 + dir * 0.014;
            mesh.tube(
                knuckle - Vec3::Y * 0.030,
                knuckle + Vec3::Y * 0.030,
                0.009,
                0.009,
                10,
            );
        }
    }
    // Forward actuating horn on the inner door face.
    let horn_idx = ((if is_nose { 0.14 } else { 0.12 } * n as f32).round() as usize).min(n);
    if let Some(row) = local.get(horn_idx)
        && let (Some(&h), Some(&f)) = (row.get(hinge_col), row.get(free_col))
    {
        let dir = (f - h).normalize_or(Vec3::X);
        let base = h + dir * 0.065 + Vec3::Z * 0.010;
        let tip = base + Vec3::Z * 0.072 - dir * 0.022;
        mesh.tube(base, tip, 0.010, 0.008, 10);
        mesh.tube(
            tip - Vec3::Y * 0.016,
            tip + Vec3::Y * 0.016,
            0.011,
            0.011,
            10,
        );
    }
    mesh
}
