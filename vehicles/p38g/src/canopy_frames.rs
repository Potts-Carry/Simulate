//! Canopy framing seen from the seat: the windscreen quarter posts, the top hatch's
//! bows and side rails, the side-window sills, the spine of the fixed rear glazing,
//! and the frame around the internal armoured glass.
//!
//! The bow webs and lips follow the glazing normal. The proportions of the
//! extrusions and fittings are estimates from Z-4986 and the two wing views.

pub(crate) mod aft;
mod arches;
mod brow;
mod forward;
mod hatch;
mod latches;
mod perimeter;
mod quarters;
mod rebates;
pub(crate) mod retainers;
mod sashes;
mod stay;
mod windscreen;

pub(crate) use forward::strap;
pub(crate) use latches::HEAT;
pub(crate) use perimeter::{quarter_rail_width, under_bead};
pub(crate) use sashes::inner_sill_face;

use std::f32::consts::FRAC_PI_2;

use glam::{DMat4, DVec3, Vec3};

use crate::canopy::HATCH_RAIL_A;
use crate::canopy::{HATCH_REBATES, hatch_hinge, span};
use crate::drawing::{HATCH_AFT_FRAME_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::{REAR_RIM_END_FS_IN, canopy_point, canopy_sill_z};
use crate::mesh::{Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, part};
use crate::stations::CANOPY_FRAME_INTERIOR;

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

fn bow(mesh: &mut MeshBuilder, y: f32, hatch: Option<(Vec3, f32)>) {
    let (span, steps, width, origin, depth) = match hatch {
        Some((pivot, depth)) => (
            HATCH_RAIL_A,
            crate::canopy::HATCH_STEPS,
            0.009,
            pivot,
            depth,
        ),
        None => (
            FRAC_PI_2,
            crate::canopy::FULL_BOW_STEPS,
            0.015,
            Vec3::ZERO,
            0.033,
        ),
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
    let stations: Vec<_> = span(y_from, y_to).collect();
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

fn carried(path: &str, hinge: Vec3, finish: P38Material, body: MeshBuilder) -> P38MeshPrim {
    let mut frame = part(
        path,
        P38PartRole::CabinExterior,
        finish,
        DMat4::from_translation(hinge.as_dvec3()),
        body,
    );
    frame.custom_hinge_axis = Some(DVec3::X);
    frame.control_joints = crate::canopy::pane_joint("Hatch").into_iter().collect();
    frame
}

pub(crate) fn canopy_frame_prims() -> Vec<P38MeshPrim> {
    let windscreen_top = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let hatch_aft = fs_to_y(HATCH_AFT_FRAME_FS_IN);
    let tail = fs_to_y(REAR_RIM_END_FS_IN - END_MARGIN_IN);
    // The spine stiffens the fixed glazing between the rear arcs.
    let mut frames = MeshBuilder::new();
    let rim = forward::fit(&mut frames, windscreen_top);
    bow(&mut frames, hatch_aft, None);
    rail(&mut frames, 0.0, (hatch_aft, tail), Vec3::ZERO);
    // The hatch's own frame, which rises with it: its side rails and an end member
    // inside each fixed bow, authored about the hatch pane's hinge.
    let hinge = hatch_hinge();
    let ends = (
        windscreen_top - HATCH_REBATES.0,
        hatch_aft + HATCH_REBATES.1,
    );
    let mut hatch = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        rail(&mut hatch, side * HATCH_RAIL_A, ends, hinge);
    }
    // The front bow clears the handles as the lower corners move
    // forward. The aft bow carries the inner flange of the hinges.
    bow(&mut hatch, ends.0, Some((hinge, 0.011)));
    bow(&mut hatch, ends.1, Some((hinge, 0.016)));
    arches::bridge(&mut hatch, hinge);
    let receivers = rebates::mount(windscreen_top, hatch_aft);
    let hatch = carried(
        "/P38g/Canopy/HatchFrames",
        hinge,
        CANOPY_FRAME_INTERIOR,
        hatch,
    );
    let mut prims = vec![
        fixed(
            "/P38g/Canopy/InteriorFrames",
            P38PartRole::CabinExterior,
            CANOPY_FRAME_INTERIOR,
            frames,
        ),
        hatch,
        receivers,
        arches::rear(),
        seals(windscreen_top, hatch_aft),
    ];

    prims.extend(hatch::retainers(hinge, windscreen_top, hatch_aft));
    prims.extend(rim);
    prims.extend(aft::fittings());
    prims.extend(sashes::prims());
    prims.extend(stay::prims());
    prims.extend(latches::prims(windscreen_top));
    prims.extend(brow::prims(windscreen_top));

    prims.extend(windscreen::prims());
    prims.extend(quarters::prims());
    prims.extend(perimeter::prims());
    prims
}

fn seals(front: f32, aft: f32) -> P38MeshPrim {
    let mut rubber = MeshBuilder::new();
    for (y, sign) in [(front, -1.), (aft, 1.)] {
        for (inset, r) in [(0.004, 0.003), (0.024, 0.0035)] {
            let points: Vec<_> = (0..=48)
                .map(|i| {
                    let (p, _, n) = bow_section(y, FRAC_PI_2 * (i as f32 / 24. - 1.));
                    let bedding = if sign < 0. && inset < 0.01 {
                        ((0.304 - p.x.abs()) / 0.05).clamp(0., 1.) * 0.0042
                    } else {
                        0.
                    };
                    p + n * (inset + bedding) + Vec3::Y * (sign * 0.015)
                })
                .collect();
            rubber.conduit(&points, r, 10);
        }
    }
    fixed(
        "/P38g/Canopy/BowSeals",
        P38PartRole::CabinInterior,
        crate::mesh::mat([0.039, 0.038, 0.034], 0.0, 0.72),
        rubber,
    )
}
