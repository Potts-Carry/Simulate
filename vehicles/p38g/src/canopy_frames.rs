//! Canopy framing seen from the seat: the windscreen quarter posts, the top hatch's
//! bows and side rails, the side-window sills, the spine of the fixed rear glazing,
//! and the frame around the internal armoured glass.
//!
//! The bow webs and lips follow the glazing normal. The proportions of the
//! extrusions and fittings are estimates from Z-4986 and the two wing views.

use std::f32::consts::FRAC_PI_2;

use glam::{DMat4, DVec3, Vec3};

use crate::canopy::{HATCH_RAIL_A, armor_glass_corners};
use crate::drawing::{
    CANOPY_TAIL_FS_IN, HATCH_AFT_FRAME_FS_IN, WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN,
    fs_to_y,
};
use crate::gondola::{canopy_point, canopy_sill_z};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, part};
use crate::stations::{CANOPY_FRAME_INTERIOR, GUNMETAL};

/// Arc angle of the windscreen quarter posts either side of the centre panel.
const QUARTER_POST_A: f32 = 0.46;
/// Frame member radius: a 20 mm wide aluminium extrusion.
const MEMBER_R: f32 = 0.010;
/// How far inside the glass the member centreline sits.
const INSET_M: f32 = 0.016;
/// Stations short of the canopy's pointed ends where the lengthwise members stop.
const END_MARGIN_IN: f32 = 4.0;

/// A point on the glazing loft at station `y`, arc angle `a` (`-π/2` left sill,
/// `0` crown, `+π/2` right sill), pulled `INSET_M` towards the cockpit.
fn glazing_point(y: f32, a: f32) -> Vec3 {
    let p = canopy_point(y, a);
    let inward = (Vec3::new(0.0, y, canopy_sill_z(y)) - p).normalize_or(Vec3::NEG_Z);
    p + inward * INSET_M
}

fn bow_section(y: f32, a: f32) -> (Vec3, Vec3, Vec3) {
    let tangent = (canopy_point(y, a + 0.001) - canopy_point(y, a - 0.001)).normalize_or(Vec3::X);
    (canopy_point(y, a), tangent, Vec3::Y.cross(tangent))
}

// Sweeping each flange separately leaves a recessed channel between
// the returns, even on renderers which smooth normals over a loft.
fn channel(mesh: &mut MeshBuilder, spine: &[(Vec3, Vec3)], width: f32, depth: f32) {
    for (inset, w, h) in [(0.28, 1.0, 0.26), (0.68, 0.59, 0.25), (0.96, 0.96, 0.08)] {
        let rings: Vec<_> = spine
            .iter()
            .map(|&(p, inward)| {
                let centre = p + inward * (inset * depth);
                let u = Vec3::Y * (width * w);
                let v = inward * (depth * h);
                [
                    (-1., -0.75),
                    (-0.9, -1.),
                    (0.9, -1.),
                    (1., -0.75),
                    (1., 0.75),
                    (0.9, 1.),
                    (-0.9, 1.),
                    (-1., 0.75),
                ]
                .map(|(x, z)| centre + u * x + v * z)
                .to_vec()
            })
            .collect();
        mesh.loft(&rings, true, Inside::Axis);
    }
}

fn bow(mesh: &mut MeshBuilder, y: f32, origin: Vec3, moving: bool) {
    let (span, steps, width, depth) = if moving {
        (HATCH_RAIL_A, crate::canopy::HATCH_STEPS, 0.009, 0.020)
    } else {
        (FRAC_PI_2, crate::canopy::FULL_BOW_STEPS, 0.015, 0.033)
    };
    let spine: Vec<_> = (0..=steps)
        .map(|i| {
            let (p, _, n) = bow_section(y, span * (2. * i as f32 / steps as f32 - 1.));
            (p - origin, n)
        })
        .collect();
    channel(mesh, &spine, width, depth);
}

/// A frame member along the canopy at arc angle `a`, authored about `origin`.
fn rail(mesh: &mut MeshBuilder, a: f32, (y_from, y_to): (f32, f32), origin: Vec3) {
    // The sash has a narrow web between two retaining flanges. Follow
    // the pane stations so the profile stays against the tapering glass.
    let mut stations = vec![y_from];
    stations.extend(
        crate::gondola::GONDOLA_SECTIONS
            .iter()
            .map(crate::gondola::section_y)
            .filter(|y| *y < y_from - 0.0001 && *y > y_to + 0.0001),
    );
    stations.push(y_to);
    for (width, offset, depth) in [
        (0.012, -0.007, 0.003),
        (0.006, 0.0, 0.005),
        (0.011, 0.007, 0.003),
    ] {
        let rings: Vec<_> = stations
            .iter()
            .map(|&y| {
                let (_, along, inward) = bow_section(y, a);
                let p = glazing_point(y, a) - origin + inward * offset;
                let u = along * width;
                let v = inward * depth;
                vec![p - u - v, p + u - v, p + u + v, p - u + v]
            })
            .collect();
        mesh.loft(&rings, true, Inside::Axis);
    }
}

/// How far inside the fixed bows the hatch's own end members sit, metres.
const HATCH_END_INSET_M: f32 = 0.025;

pub(crate) fn canopy_frame_prims() -> Vec<P38MeshPrim> {
    let windscreen_top = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let hatch_aft = fs_to_y(HATCH_AFT_FRAME_FS_IN);
    let front = fs_to_y(WINDSCREEN_BASE_FS_IN + END_MARGIN_IN);
    let tail = fs_to_y(CANOPY_TAIL_FS_IN - END_MARGIN_IN);
    // Fixed structure: the two bows, the windscreen's quarter posts, the sills and the
    // rear glazing's spine.
    let mut frames = MeshBuilder::new();
    for y in [windscreen_top, hatch_aft] {
        bow(&mut frames, y, Vec3::ZERO, false);
    }
    for side in [-1.0_f32, 1.0] {
        rail(
            &mut frames,
            side * QUARTER_POST_A,
            (front, windscreen_top),
            Vec3::ZERO,
        );
        rail(&mut frames, side * FRAC_PI_2, (front, tail), Vec3::ZERO);
    }
    rail(&mut frames, 0.0, (hatch_aft, tail), Vec3::ZERO);
    // The hatch's own frame, which rises with it: its side rails and an end member
    // inside each fixed bow, authored about the hatch pane's hinge.
    let hinge = canopy_point(hatch_aft, 0.0);
    let ends = (
        windscreen_top - HATCH_END_INSET_M,
        hatch_aft + HATCH_END_INSET_M,
    );
    let mut hatch = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        rail(&mut hatch, side * HATCH_RAIL_A, ends, hinge);
    }
    for y in [ends.0, ends.1] {
        bow(&mut hatch, y, hinge, true);
    }
    let mut hatch = part(
        "/P38g/Canopy/HatchFrames",
        P38PartRole::CabinExterior,
        CANOPY_FRAME_INTERIOR,
        DMat4::from_translation(hinge.as_dvec3()),
        hatch,
    );
    hatch.custom_hinge_axis = Some(DVec3::X);
    // The hatch's own frame swings up with its pane.
    hatch.control_joints = crate::canopy::pane_joint("Hatch").into_iter().collect();
    let mut prims = vec![
        fixed(
            "/P38g/Canopy/InteriorFrames",
            P38PartRole::CabinExterior,
            CANOPY_FRAME_INTERIOR,
            frames,
        ),
        hatch,
        bow_hardware(windscreen_top, hatch_aft),
        seals(windscreen_top, hatch_aft),
        brow_pad(windscreen_top),
    ];

    // Steel retainer around the internal armoured glass, matching its quad corners.
    let mut armor = MeshBuilder::new();
    let corners = armor_glass_corners();
    for (i, a) in corners.iter().enumerate() {
        if let Some(b) = corners.get((i + 1) % corners.len()) {
            armor.tube(*a, *b, 0.012, 0.012, 6);
        }
    }
    prims.push(fixed(
        "/P38g/Canopy/ArmorGlassFrame",
        P38PartRole::CabinInterior,
        GUNMETAL,
        armor,
    ));
    prims
}

/// The fixed windscreen bow has a row of bright screw heads and a grab handle
/// either side of the crown in the wing photographs. The spacing is estimated.
fn bow_hardware(front: f32, aft: f32) -> P38MeshPrim {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0, 1.0] {
        for i in 0..=16 {
            let angle = side * (0.065 + 1.47 * i as f32 / 16.0);
            let (p, _, n) = bow_section(front, angle);
            let head = p + n * 0.009 - Vec3::Y * 0.015;
            mesh.tube(head, head - Vec3::Y * 0.0013, 0.004, 0.0033, 12);
            mesh.ellipsoid(
                head - Vec3::Y * 0.0013,
                Vec3::new(0.003, 0.001, 0.003),
                12,
                6,
            );
        }
        grab_handle(&mut mesh, front, side);
        brow_brackets(&mut mesh, front, side);
        for angle in [0.58, 1.10, 1.41] {
            let (p, t, n) = bow_section(front, side * angle);
            let lug = p + n * 0.019 - Vec3::Y * 0.015;
            mesh.slab(lug, t * 0.013, n * 0.022, Vec3::Y * 0.006);
            mesh.tube(lug, lug - Vec3::Y * 0.009, 0.007, 0.006, 6);
        }
        for i in 0..=14 {
            let y = front + (aft - front) * i as f32 / 14.0;
            let head = glazing_point(y, side * FRAC_PI_2) + Vec3::Z * MEMBER_R;
            mesh.ellipsoid(head, Vec3::new(0.0035, 0.0035, 0.0018), 10, 6);
        }
    }
    fixed(
        "/P38g/Canopy/BowHardware",
        P38PartRole::CabinInterior,
        crate::mesh::mat([0.37, 0.36, 0.31], 0.73, 0.39),
        mesh,
    )
}

// The handle bridges two saddles on each side of the bow.
fn grab_handle(mesh: &mut MeshBuilder, y: f32, side: f32) {
    let points: Vec<_> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.;
            let (p, _, n) = bow_section(y, side * (0.54 + 0.49 * t));
            let bend = (t.min(1. - t) * 5.).min(1.);
            let lift = (1. - (1. - bend).powi(2)).sqrt();
            p + n * (0.026 + lift * 0.049) - Vec3::Y * (0.009 + 0.015 * lift)
        })
        .collect();
    crate::cockpit_controls::polyline(mesh, &points, 0.0078, 16);
}

fn seals(front: f32, aft: f32) -> P38MeshPrim {
    let mut rubber = MeshBuilder::new();
    for (y, sign) in [(front, -1.), (aft, 1.)] {
        for (inset, r) in [(0.004, 0.003), (0.024, 0.0035)] {
            let points: Vec<_> = (0..=48)
                .map(|i| {
                    let (p, _, n) = bow_section(y, FRAC_PI_2 * (i as f32 / 24. - 1.));
                    p + n * inset + Vec3::Y * (sign * 0.015)
                })
                .collect();
            crate::cockpit_controls::polyline(&mut rubber, &points, r, 8);
        }
    }
    fixed(
        "/P38g/Canopy/BowSeals",
        P38PartRole::CabinInterior,
        crate::mesh::mat([0.039, 0.038, 0.034], 0.0, 0.72),
        rubber,
    )
}

// The right-wing scan shows a soft roll on the upper cross member, with
// pale end caps. Its finish and cross section are inferred.
fn brow_pad(y: f32) -> P38MeshPrim {
    let p = canopy_point(y, 0.) + Vec3::new(0., 0.018, -0.072);
    let mut mesh = MeshBuilder::new();
    let rings: Vec<_> = [
        (-0.125, 0.014),
        (-0.122, 0.023),
        (-0.118, 0.026),
        (-0.112, 0.025),
        (0., 0.027),
        (0.112, 0.025),
        (0.118, 0.026),
        (0.122, 0.023),
        (0.125, 0.014),
    ]
    .into_iter()
    .map(|(x, r)| {
        (0..24)
            .map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
                p + Vec3::new(x, r * c, r * s)
            })
            .collect()
    })
    .collect();
    mesh.loft(&rings, true, Inside::Axis);
    mesh.tube(
        p + Vec3::new(-0.117, -0.021, -0.014),
        p + Vec3::new(0.117, -0.021, -0.014),
        0.002,
        0.002,
        10,
    );
    fixed(
        "/P38g/Canopy/BrowPad",
        P38PartRole::CabinInterior,
        crate::mesh::mat([0.22, 0.184, 0.13], 0.0, 0.58),
        mesh,
    )
}

fn brow_brackets(mesh: &mut MeshBuilder, y: f32, side: f32) {
    let crown = canopy_point(y, 0.);
    let end = crown + Vec3::new(side * 0.122, 0.018, -0.072);
    let axis = Vec3::X * side;
    mesh.tube(end - axis * 0.002, end + axis * 0.005, 0.027, 0.026, 24);
    mesh.tube(end + axis * 0.005, end + axis * 0.009, 0.008, 0.007, 6);
    let shoulder = canopy_point(y, side * 0.45) - Vec3::Z * 0.022;
    let half = (shoulder - end) * 0.5;
    mesh.slab(end + half, Vec3::X * 0.006, Vec3::Y * 0.014, half);
}
