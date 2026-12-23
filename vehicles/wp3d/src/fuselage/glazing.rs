//! Centroid-sorted exterior glazing for the WP-3D Orion: all 5 flat wraparound cockpit
//! windshield panes, 2 curved eyebrow windows, 5 oversized outward-bulging
//! NOAA observer bubble domes, 7 rounded-rectangle cabin windows, 3 circular aft portholes,
//! and 1 round port escape-hatch window; every single pane built via `centroid_glass_prim`.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3};

use super::windshield_spec::{
    EYEBROW_SPECS, EyebrowSpec, WINDSHIELD_PANE_NAMES, WINDSHIELD_PILLARS, cabin_window_loop,
    eyebrow_window_loop, in_m, pillar_endpoints, sculpted_fuselage_normal, sculpted_fuselage_point,
    side_windows,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, centroid_glass_prim};
use crate::stations::{CABIN_GLASS_MAT, WindowAperture};

/// Builds the individually centroid-sorted `CabinGlass` prims (5 windshield, 2 eyebrow, 16 cabin).
pub(crate) fn glazing_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(24);
    build_windshield_panes(&mut prims);
    build_eyebrow_panes(&mut prims);
    for side in [-1.0_f32, 1.0] {
        for &win in side_windows(side) {
            prims.push(build_cabin_pane(win, side));
        }
    }
    prims
}

fn build_windshield_panes(prims: &mut Vec<Wp3dMeshPrim>) {
    for (idx, pair) in WINDSHIELD_PILLARS.windows(2).enumerate() {
        let (&[p0, p1], Some(&name)) = (pair, WINDSHIELD_PANE_NAMES.get(idx)) else {
            continue;
        };
        let (s0, h0) = pillar_endpoints(p0);
        let (s1, h1) = pillar_endpoints(p1);
        let ns = sculpted_fuselage_normal(p0.sill.0, p0.sill.1)
            + sculpted_fuselage_normal(p1.sill.0, p1.sill.1);
        let mut outward = (s1 - s0).cross(h0 - s0).normalize_or(Vec3::Y);
        if outward.dot(ns) < 0.0 {
            outward = -outward;
        }
        // Seat the flat laminated glass cleanly inside the structural frame rebate.
        let inset = outward * -0.015;
        let center = (s0 + s1 + h0 + h1) * 0.25;
        let seat = |pt: Vec3| pt.lerp(center, 0.012) + inset;
        let a = seat(s0);
        let b = seat(s1);
        let c = seat(h1);
        let d = seat(h0);

        let mut mesh = MeshBuilder::new();
        let rows: Vec<Vec<Vec3>> = (0..=4)
            .map(|r| {
                let v = r as f32 / 4.0;
                let left = a.lerp(d, v);
                let right = b.lerp(c, v);
                (0..=4).map(|k| left.lerp(right, k as f32 / 4.0)).collect()
            })
            .collect();
        mesh.loft_open(&rows, Inside::Point(center - outward * 2.0));
        prims.push(centroid_glass_prim(
            &format!("/Wp3d/Glass/{name}"),
            CABIN_GLASS_MAT,
            mesh,
        ));
    }
}

fn build_eyebrow_panes(prims: &mut Vec<Wp3dMeshPrim>) {
    for &spec in &EYEBROW_SPECS {
        prims.push(build_eyebrow_pane(spec));
    }
}

fn build_eyebrow_pane(spec: EyebrowSpec) -> Wp3dMeshPrim {
    let loop_2d = eyebrow_window_loop(spec, 0.15, 0.002);
    let mut mesh = MeshBuilder::new();
    build_curved_recessed_pane(&mut mesh, &loop_2d, 0.012);
    centroid_glass_prim(&format!("/Wp3d/Glass/{}", spec.name), CABIN_GLASS_MAT, mesh)
}

fn build_cabin_pane(win: WindowAperture, side: f32) -> Wp3dMeshPrim {
    let loop_2d = cabin_window_loop(win, side, 0.15);
    let mut mesh = MeshBuilder::new();
    if win.bubble_protrusion_in > 0.0 {
        build_observer_bubble_dome(&mut mesh, &loop_2d, in_m(win.bubble_protrusion_in));
    } else {
        build_curved_recessed_pane(&mut mesh, &loop_2d, 0.012);
    }
    centroid_glass_prim(&format!("/Wp3d/Glass/{}", win.id), CABIN_GLASS_MAT, mesh)
}

fn build_curved_recessed_pane(mesh: &mut MeshBuilder, rim_uv: &[Vec2], recess_m: f32) {
    if rim_uv.len() < 3 {
        return;
    }
    let centre_uv: Vec2 = rim_uv.iter().copied().sum::<Vec2>() / rim_uv.len() as f32;
    let rings_n = 4_usize;
    let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(rings_n.wrapping_add(1));
    for r in 0..=rings_n {
        let frac = 1.0 - (r as f32 / rings_n as f32) * 0.94;
        let ring: Vec<Vec3> = rim_uv
            .iter()
            .map(|&uv| {
                let pt_uv = centre_uv + (uv - centre_uv) * frac;
                let p = sculpted_fuselage_point(pt_uv.x, pt_uv.y);
                let n = sculpted_fuselage_normal(pt_uv.x, pt_uv.y);
                p - n * recess_m
            })
            .collect();
        rings.push(ring);
    }
    let apex_p = sculpted_fuselage_point(centre_uv.x, centre_uv.y);
    let apex_n = sculpted_fuselage_normal(centre_uv.x, centre_uv.y);
    let inside = Inside::Point(apex_p - apex_n * 2.5);
    mesh.loft(&rings, false, inside);
    if let Some(inner) = rings.last() {
        mesh.cast_face(inner, apex_p - apex_n * recess_m, apex_n);
    }
}

/// Sculpted outward-bulging hemispherical NOAA observer bubble dome (`4.5 in` protrusion).
fn build_observer_bubble_dome(mesh: &mut MeshBuilder, rim_uv: &[Vec2], bulge_m: f32) {
    if rim_uv.len() < 4 {
        return;
    }
    let centre_uv: Vec2 = rim_uv.iter().copied().sum::<Vec2>() / rim_uv.len() as f32;
    let apex_base = sculpted_fuselage_point(centre_uv.x, centre_uv.y);
    let apex_n = sculpted_fuselage_normal(centre_uv.x, centre_uv.y);

    let stacks = 10_usize;
    let mut rings: Vec<Vec<Vec3>> = Vec::with_capacity(stacks);
    for s in 0..stacks {
        let phi = FRAC_PI_2 * (s as f32 / stacks as f32);
        let (sin_p, cos_p) = phi.sin_cos();
        let radial_scale = cos_p.max(0.06);
        let lift = bulge_m * sin_p;
        let ring: Vec<Vec3> = rim_uv
            .iter()
            .map(|&uv| {
                let pt_uv = centre_uv + (uv - centre_uv) * radial_scale;
                let p = sculpted_fuselage_point(pt_uv.x, pt_uv.y);
                let n = sculpted_fuselage_normal(pt_uv.x, pt_uv.y);
                // Smoothly blend rim normal into central dome normal near apex.
                let dome_n = n.lerp(apex_n, sin_p * sin_p).normalize_or(apex_n);
                p + dome_n * (lift + 0.004)
            })
            .collect();
        rings.push(ring);
    }
    let inside = Inside::Point(apex_base - apex_n * 0.5);
    mesh.loft(&rings, false, inside);
    if let Some(top_ring) = rings.last() {
        mesh.cast_face(top_ring, apex_base + apex_n * (bulge_m + 0.004), apex_n);
    }
}
