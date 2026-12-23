//! Structural flight-deck windshield mullions, eyebrow window frames, rain gutters,
//! inner depth reveals, rubber seals, cabin window bezels, and NOAA observer bubble
//! dome retaining collars.

use glam::Vec3;

use super::windshield_spec::{
    EYEBROW_SPECS, WINDSHIELD_PILLARS, cabin_window_loop, eyebrow_window_loop, pillar_endpoints,
    sculpted_fuselage_normal, sculpted_fuselage_point, side_windows,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{
    ANTIGLARE_MATTE_BLACK, BARE_ALUMINUM, COCKPIT_PANEL_CHARCOAL, NOAA_WHITE, WindowAperture,
};

/// Fuselage wall depth from outer skin (`R68"`) to cabin lining (`R65"`), metres.
const WALL_DEPTH_M: f32 = 0.076;
/// Cockpit windshield structural reveal depth, metres.
const WINDSHIELD_REVEAL_M: f32 = 0.068;

/// Builds all flight-deck and cabin window structural frames, inner reveals, and seals.
pub(crate) fn window_frame_prims() -> Vec<Wp3dMeshPrim> {
    let mut ws_frames = MeshBuilder::new();
    let mut ws_reveals = MeshBuilder::new();
    let mut ws_seals = MeshBuilder::new();
    build_windshield_structure(&mut ws_frames, &mut ws_reveals, &mut ws_seals);
    build_eyebrow_frames(&mut ws_frames, &mut ws_reveals, &mut ws_seals);

    let mut cabin_bezels = MeshBuilder::new();
    let mut cabin_reveals = MeshBuilder::new();
    let mut cabin_seals = MeshBuilder::new();
    let mut bubble_collars = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for &win in side_windows(side) {
            build_cabin_window_frame(
                win,
                side,
                &mut cabin_bezels,
                &mut cabin_reveals,
                &mut cabin_seals,
                &mut bubble_collars,
            );
        }
    }

    vec![
        fixed(
            "/Wp3d/Fuselage/WindshieldFramesHardware",
            Wp3dPartRole::CabinExterior,
            NOAA_WHITE,
            ws_frames,
        ),
        fixed(
            "/Wp3d/Fuselage/WindshieldRevealsHardware",
            Wp3dPartRole::CabinExterior,
            COCKPIT_PANEL_CHARCOAL,
            ws_reveals,
        ),
        fixed(
            "/Wp3d/Fuselage/WindshieldSealsHardware",
            Wp3dPartRole::CabinExterior,
            ANTIGLARE_MATTE_BLACK,
            ws_seals,
        ),
        fixed(
            "/Wp3d/Fuselage/CabinWindowFramesHardware",
            Wp3dPartRole::CabinExterior,
            NOAA_WHITE,
            cabin_bezels,
        ),
        fixed(
            "/Wp3d/Fuselage/CabinWindowRevealsHardware",
            Wp3dPartRole::CabinExterior,
            COCKPIT_PANEL_CHARCOAL,
            cabin_reveals,
        ),
        fixed(
            "/Wp3d/Fuselage/CabinWindowSealsHardware",
            Wp3dPartRole::CabinExterior,
            ANTIGLARE_MATTE_BLACK,
            cabin_seals,
        ),
        fixed(
            "/Wp3d/Fuselage/ObserverBubbleCollarsHardware",
            Wp3dPartRole::CabinExterior,
            BARE_ALUMINUM,
            bubble_collars,
        ),
    ]
}

fn build_windshield_structure(
    frames: &mut MeshBuilder,
    reveals: &mut MeshBuilder,
    seals: &mut MeshBuilder,
) {
    let posts: Vec<(Vec3, Vec3, Vec3, Vec3)> = WINDSHIELD_PILLARS
        .iter()
        .map(|&p| {
            let (sill, header) = pillar_endpoints(p);
            let n_sill = sculpted_fuselage_normal(p.sill.0, p.sill.1);
            let n_hdr = sculpted_fuselage_normal(p.header.0, p.header.1);
            (sill, header, n_sill, n_hdr)
        })
        .collect();

    // Vertical structural mullions; the four between panes are about 5.5 in wide (`ext_09`).
    for (idx, &(sill, header, n_sill, n_hdr)) in posts.iter().enumerate() {
        let is_end = idx == 0 || idx.wrapping_add(1) == posts.len();
        let half_w = if is_end { 0.030 } else { 0.068 };
        let up = (header - sill).normalize_or(Vec3::Z);
        let n_avg = (n_sill + n_hdr).normalize_or(Vec3::Y);
        let lat = up.cross(n_avg).normalize_or(Vec3::X);

        // Exterior beveled white frame cap + deep interior charcoal structural mullion.
        sweep_beveled_bar(frames, (sill, header), lat, n_avg, half_w, (0.011, 0.008));
        sweep_beveled_bar(
            reveals,
            (sill - n_sill * 0.004, header - n_hdr * 0.004),
            lat,
            -n_avg,
            half_w * 0.88,
            (WINDSHIELD_REVEAL_M, 0.0),
        );
    }

    // Continuous sill beam, header beam, rain gutter lip, inner pane reveals & rubber seals.
    for (idx, pair) in posts.windows(2).enumerate() {
        let &[(s0, h0, ns0, nh0), (s1, h1, ns1, nh1)] = pair else {
            continue;
        };
        let is_side = idx == 0 || idx.wrapping_add(2) == posts.len();
        let pane_n = ((s1 - s0).cross(h0 - s0)).normalize_or(Vec3::Y);
        let pane_n = if pane_n.dot(ns0 + ns1) < 0.0 {
            -pane_n
        } else {
            pane_n
        };
        let up_s = ((h0 - s0) + (h1 - s1)).normalize_or(Vec3::Z);

        // Outer beveled sill & header rails.
        // The black anti-glare paint runs up to the glass under the three forward panes.
        let sill_rail = if is_side { &mut *frames } else { &mut *seals };
        sweep_beveled_bar(sill_rail, (s0, s1), up_s, pane_n, 0.024, (0.010, 0.007));
        sweep_beveled_bar(frames, (h0, h1), up_s, pane_n, 0.026, (0.012, 0.008));

        // External cockpit header rain gutter overhanging above the windshield top edge.
        let g0 = h0 + up_s * 0.028 + nh0 * 0.014;
        let g1 = h1 + up_s * 0.028 + nh1 * 0.014;
        frames.tube(g0, g1, 0.009, 0.009, 10);

        // Deep inner sill & header reveal walls framing the flat glass recess.
        let s0_in = s0 - pane_n * WINDSHIELD_REVEAL_M;
        let s1_in = s1 - pane_n * WINDSHIELD_REVEAL_M;
        let h0_in = h0 - pane_n * WINDSHIELD_REVEAL_M;
        let h1_in = h1 - pane_n * WINDSHIELD_REVEAL_M;
        reveals.polygon(&[s0, s1, s1_in, s0_in], up_s);
        reveals.polygon(&[h1, h0, h0_in, h1_in], -up_s);

        // Perimeter black rubber weather seal inset slightly inside the glass rebate.
        let center = (s0 + s1 + h0 + h1) * 0.25;
        let shrink = |pt: Vec3| pt.lerp(center, 0.035) - pane_n * 0.012;
        let ring = [shrink(s0), shrink(s1), shrink(h1), shrink(h0), shrink(s0)];
        seals.conduit(&ring, 0.011, 8);
    }
}

fn build_eyebrow_frames(
    frames: &mut MeshBuilder,
    reveals: &mut MeshBuilder,
    seals: &mut MeshBuilder,
) {
    for &spec in &EYEBROW_SPECS {
        let loop_2d = eyebrow_window_loop(spec, 0.0, 0.0);
        let pts_out: Vec<Vec3> = loop_2d
            .iter()
            .map(|p| sculpted_fuselage_point(p.x, p.y))
            .collect();
        let nrms: Vec<Vec3> = loop_2d
            .iter()
            .map(|p| sculpted_fuselage_normal(p.x, p.y))
            .collect();
        add_aperture_reveal_and_bezel(&pts_out, &nrms, 0.056, 0.014, 0.008, frames, reveals, seals);
    }
}

fn build_cabin_window_frame(
    win: WindowAperture,
    side: f32,
    bezels: &mut MeshBuilder,
    reveals: &mut MeshBuilder,
    seals: &mut MeshBuilder,
    collars: &mut MeshBuilder,
) {
    let loop_2d = cabin_window_loop(win, side, 0.0);
    let pts_out: Vec<Vec3> = loop_2d
        .iter()
        .map(|p| sculpted_fuselage_point(p.x, p.y))
        .collect();
    let nrms: Vec<Vec3> = loop_2d
        .iter()
        .map(|p| sculpted_fuselage_normal(p.x, p.y))
        .collect();

    if win.bubble_protrusion_in > 0.0 {
        add_aperture_reveal_and_bezel(
            &pts_out,
            &nrms,
            WALL_DEPTH_M,
            0.018,
            0.012,
            collars,
            reveals,
            seals,
        );
        add_bubble_bolt_ring(&pts_out, &nrms, collars);
    } else {
        add_aperture_reveal_and_bezel(
            &pts_out,
            &nrms,
            WALL_DEPTH_M,
            0.013,
            0.007,
            bezels,
            reveals,
            seals,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn add_aperture_reveal_and_bezel(
    rim: &[Vec3],
    normals: &[Vec3],
    depth_m: f32,
    bezel_w: f32,
    bezel_h: f32,
    bezel_mesh: &mut MeshBuilder,
    reveal_mesh: &mut MeshBuilder,
    seal_mesh: &mut MeshBuilder,
) {
    if rim.len() < 3 || rim.len() != normals.len() {
        return;
    }
    let centre: Vec3 = rim.iter().copied().sum::<Vec3>() / rim.len() as f32;
    let avg_n: Vec3 = normals.iter().copied().sum::<Vec3>().normalize_or(Vec3::X);

    // 1. Deep inward reveal tunnel (3" fuselage wall thickness from outer skin to inner lining).
    let inner_rim: Vec<Vec3> = rim
        .iter()
        .zip(normals)
        .map(|(&p, &n)| p - n * depth_m)
        .collect();
    let reveal_rows = [rim.to_vec(), inner_rim.clone()];
    reveal_mesh.loft(&reveal_rows, false, Inside::Point(centre + avg_n * 2.0));

    // 2. Sculpted outer raised beveled mounting bezel hugging the fuselage curve.
    let mut bezel_outer = Vec::with_capacity(rim.len());
    let mut bezel_crest = Vec::with_capacity(rim.len());
    let mut bezel_inner = Vec::with_capacity(rim.len());
    let mut seal_ring = Vec::with_capacity(rim.len().wrapping_add(1));

    for (&p, &n) in rim.iter().zip(normals) {
        let radial = (p - centre) - n * (p - centre).dot(n);
        let dir = radial.normalize_or(Vec3::Z);
        bezel_outer.push(p + dir * bezel_w - n * 0.002);
        bezel_crest.push(p + dir * (bezel_w * 0.45) + n * bezel_h);
        bezel_inner.push(p - dir * (bezel_w * 0.25) + n * (bezel_h * 0.65));
        seal_ring.push(p - dir * (bezel_w * 0.20) - n * 0.008);
    }
    let bezel_rings = [bezel_outer, bezel_crest, bezel_inner];
    bezel_mesh.loft(&bezel_rings, false, Inside::Point(centre - avg_n * 0.25));

    // 3. Recessed black rubber weather-strip gasket.
    if let Some(&first) = seal_ring.first() {
        seal_ring.push(first);
    }
    seal_mesh.conduit(&seal_ring, 0.0085, 8);
}

fn add_bubble_bolt_ring(rim: &[Vec3], normals: &[Vec3], mesh: &mut MeshBuilder) {
    if rim.len() < 4 {
        return;
    }
    let centre: Vec3 = rim.iter().copied().sum::<Vec3>() / rim.len() as f32;
    let avg_n: Vec3 = normals.iter().copied().sum::<Vec3>().normalize_or(Vec3::X);

    // Secondary raised clamping flange ring around the observer bubble base.
    let mut flange_ring = Vec::with_capacity(rim.len().wrapping_add(1));
    for (idx, (&p, &n)) in rim.iter().zip(normals).enumerate() {
        let radial = ((p - centre) - n * (p - centre).dot(n)).normalize_or(Vec3::Z);
        let base = p + radial * 0.022 + n * 0.006;
        flange_ring.push(base);
        if idx.is_multiple_of(2) {
            mesh.screw(base + n * 0.006, n, 0.0055, idx as f32 * 0.4);
        }
    }
    if let Some(&first) = flange_ring.first() {
        flange_ring.push(first);
    }
    mesh.conduit(&flange_ring, 0.011, 10);

    // Subtle interior frame lip facing into the cabin.
    let inner_lip: Vec<Vec3> = rim
        .iter()
        .zip(normals)
        .map(|(&p, &n)| {
            let radial = ((p - centre) - n * (p - centre).dot(n)).normalize_or(Vec3::Z);
            p - n * WALL_DEPTH_M - radial * 0.012
        })
        .collect();
    let inner_base: Vec<Vec3> = rim
        .iter()
        .zip(normals)
        .map(|(&p, &n)| p - n * WALL_DEPTH_M)
        .collect();
    mesh.loft(
        &[inner_base, inner_lip],
        false,
        Inside::Point(centre + avg_n * 2.0),
    );
}

fn sweep_beveled_bar(
    mesh: &mut MeshBuilder,
    span: (Vec3, Vec3),
    across: Vec3,
    outward: Vec3,
    half_w: f32,
    heights: (f32, f32),
) {
    let (a, b) = span;
    let (out_h, in_h) = heights;
    let u = across.normalize_or(Vec3::X);
    let n = outward.normalize_or(Vec3::Y);
    let profile = |pt: Vec3| -> Vec<Vec3> {
        vec![
            pt - u * half_w - n * in_h,
            pt + u * half_w - n * in_h,
            pt + u * half_w + n * (out_h * 0.55),
            pt + u * (half_w * 0.72) + n * out_h,
            pt - u * (half_w * 0.72) + n * out_h,
            pt - u * half_w + n * (out_h * 0.55),
        ]
    };
    let mid = a.lerp(b, 0.5);
    let rings = [profile(a), profile(mid), profile(b)];
    mesh.loft(&rings, true, Inside::Axis);
}
