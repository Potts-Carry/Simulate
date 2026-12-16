//! Side light channels and their upper edge bands. On 42-67079 and
//! 42-12596 the light lettering sits above the fixed sill with daylight
//! between the band and the upper rail. Its width and the slot section
//! are inferred. The full band travels with its pane.

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use super::bow_section;
use crate::canopy::{POST_REBATE, SASH_EDGE, pane_joint, span};
use crate::drawing::{HATCH_AFT_FRAME_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::canopy_point;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{CANOPY_FRAME_INTERIOR, PANEL_BLACK};

fn stations() -> impl Iterator<Item = f32> {
    span(
        fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN) - POST_REBATE,
        fs_to_y(HATCH_AFT_FRAME_FS_IN) + POST_REBATE,
    )
}

fn edge(y: f32, side: f32, t: f32, outward: f32) -> Vec3 {
    let (p, _, inward) = bow_section(y, side * (SASH_EDGE + t * 0.058));
    p - inward * outward
}

fn cap(metal: &mut MeshBuilder, paint: &mut MeshBuilder, side: f32) {
    // The inner return and the rolled outer flange are thinner than
    // the running clearance where the strip enters the pocket.
    let rings: Vec<_> = stations()
        .map(|y| {
            [
                (0., -0.002),
                (0., 0.001),
                (0.02, 0.0015),
                (0.50, 0.0015),
                (0.98, 0.0015),
                (1., 0.001),
                (1., -0.002),
                (0.97, -0.0024),
                (0.50, -0.0024),
                (0.02, -0.0024),
            ]
            .map(|(t, r)| edge(y, side, t, r))
            .to_vec()
        })
        .collect();
    paint.loft(&rings, true, Inside::Axis);
    for t in [0.028, 0.97] {
        let strip: Vec<_> = stations().map(|y| edge(y, side, t, 0.001)).collect();
        metal.conduit(&strip, 0.0015, 10);
    }
    for i in 0..=10 {
        let y = fs_to_y(127.4 + 2.57 * i as f32);
        let p = edge(y, side, 0.14, -0.0023);
        let n = (edge(y, side, 0.14, -0.0033) - p).normalize_or(Vec3::X);
        metal.screw(p, n, 0.0026, 30. * y);
    }
}

// Squared corners and widely separated words in Z-4972. Short individual
// strokes follow the compound taper and face outward on either window.
fn stencil(lettering: &mut MeshBuilder, side: f32) {
    let stroke = |mesh: &mut MeshBuilder, centre: f32, pair: &[[f32; 2]]| {
        let &[a, b] = pair else { return };
        let pos =
            |[x, z]: [f32; 2]| edge(centre + side * x * 0.011, side, 0.48 - 0.286 * z, 0.0028);
        let start = pos(a);
        let end = pos(b);
        let line = (end - start).normalize_or(Vec3::Z);
        let normal = (pos([1., 0.]) - pos([-1., 0.]))
            .cross(pos([0., 1.]) - pos([0., -1.]))
            .normalize_or(Vec3::X);
        let extent = (end - start) * 0.5 + line * 0.0021;
        mesh.label_quad((start + end) * 0.5, extent, normal.cross(line) * 0.0022);
    };
    let lines: [(f32, &[[f32; 2]]); 6] = [
        (-0.132, &[[-1., -1.], [-1., 1.], [1., -1.], [1., 1.]]),
        (
            -0.093,
            &[[-1., -1.], [-1., 1.], [1., 1.], [1., -1.], [-1., -1.]],
        ),
        (
            0.033,
            &[
                [1., 1.],
                [-1., 1.],
                [-1., 0.],
                [1., 0.],
                [1., -1.],
                [-1., -1.],
            ],
        ),
        (0.072, &[[-1., 1.], [1., 1.]]),
        (0.111, &[[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]]),
        (
            0.150,
            &[[-1., -1.], [-1., 1.], [1., 1.], [1., 0.], [-1., 0.]],
        ),
    ];
    // The front end of STEP is closer to the post in the port
    // photograph. Work in station coordinates for each word.
    let station = |y: f32| {
        if y < 0. {
            y * side - 0.004
        } else {
            (y - 0.033) * side * 1.12 - 0.022 + 0.028 * side
        }
    };
    for (y, path) in lines {
        for pair in path.windows(2) {
            stroke(lettering, station(y), pair);
        }
    }
    stroke(lettering, station(0.072), &[[0., 1.], [0., -1.]]);
    stroke(lettering, station(0.111), &[[-1., 0.], [0.77, 0.]]);
}

fn sill_stations() -> impl Iterator<Item = f32> {
    span(
        fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN),
        fs_to_y(HATCH_AFT_FRAME_FS_IN),
    )
}

const CHANNEL_INSET: f32 = 0.031;
const CHANNEL_HALF: f32 = 0.007;

pub(crate) fn inner_sill_face(y: f32, side: f32) -> Vec3 {
    canopy_point(y, side * FRAC_PI_2) - Vec3::X * side * (CHANNEL_INSET + CHANNEL_HALF)
}

fn sill(channel: &mut MeshBuilder, seal: &mut MeshBuilder, side: f32) {
    let outward = Vec3::X * side;
    for (x, half) in [(-CHANNEL_INSET, CHANNEL_HALF), (0.003, 0.003)] {
        let rings: Vec<_> = sill_stations()
            .map(|y| {
                let p = canopy_point(y, side * FRAC_PI_2) + outward * x;
                [
                    (-1., -0.012),
                    (1., -0.012),
                    (1., 0.001),
                    (0.77, 0.003),
                    (-0.77, 0.003),
                    (-1., 0.001),
                ]
                .map(|(a, b)| p + outward * (half * a) + Vec3::Z * b)
                .to_vec()
            })
            .collect();
        channel.loft(&rings, true, Inside::Axis);
        let lip: Vec<_> = sill_stations()
            .map(|y| canopy_point(y, side * FRAC_PI_2) + outward * x + Vec3::Z * 0.003)
            .collect();
        seal.conduit(&lip, 0.0025, 10);
    }
    for i in 0..=12 {
        let y = fs_to_y(127.1 + 2.17 * i as f32);
        let anchor = inner_sill_face(y, side) - Vec3::Z * 0.005;
        channel.screw(anchor, -outward, 0.0032, 62. * y);
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut channel = MeshBuilder::new();
    let mut seal = MeshBuilder::new();
    let mut prims = Vec::new();
    let role = P38PartRole::CabinExterior;
    for (side, name, pane) in [
        (-1., "Left", "SideWindowLeft"),
        (1., "Right", "SideWindowRight"),
    ] {
        sill(&mut channel, &mut seal, side);
        let mut paint = MeshBuilder::new();
        let mut metal = MeshBuilder::new();
        let mut letters = MeshBuilder::new();
        cap(&mut metal, &mut paint, side);
        stencil(&mut letters, side);
        for (suffix, material, mesh) in [
            ("Cap", mat([0.023, 0.024, 0.020], 0.32, 0.46), paint),
            ("Bead", mat([0.30, 0.29, 0.25], 0.71, 0.31), metal),
            ("Stencil", mat([0.55, 0.51, 0.39], 0., 0.69), letters),
        ] {
            let mut band = fixed(
                &format!("/P38g/Canopy/Sash{name}/{suffix}"),
                role,
                material,
                mesh,
            );
            band.control_joints = pane_joint(pane).into_iter().collect();
            prims.push(band);
        }
    }
    prims.push(fixed(
        "/P38g/Canopy/Sills",
        role,
        CANOPY_FRAME_INTERIOR,
        channel,
    ));
    prims.push(fixed("/P38g/Canopy/SillSeals", role, PANEL_BLACK, seal));
    prims
}
