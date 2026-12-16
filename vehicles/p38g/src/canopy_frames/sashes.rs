//! Side light channels and their upper edge bands. On 42-67079 and
//! 42-12596 the light lettering sits above the fixed sill with daylight
//! between the band and the upper rail. Its width and the slot section
//! are inferred. The full band travels with its pane.

mod band;
mod bracing;

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use super::bow_section;
use crate::canopy::{POST_REBATE, SASH_EDGE, pane_joint, span};
use crate::drawing::{HATCH_AFT_FRAME_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::canopy_point;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{CANOPY_FRAME, CANOPY_FRAME_INTERIOR, PANEL_BLACK};

fn stations() -> impl Iterator<Item = f32> {
    span(
        fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN) - POST_REBATE,
        fs_to_y(HATCH_AFT_FRAME_FS_IN) + POST_REBATE,
    )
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
        let mut inside = MeshBuilder::new();
        let mut screws = MeshBuilder::new();
        band::form(side, &mut paint, &mut metal, &mut inside, &mut screws);
        band::stencil(&mut letters, side);
        let cross = bracing::form(side);
        for (suffix, material, mesh) in [
            ("Cap", CANOPY_FRAME, paint),
            ("CrossStraps", CANOPY_FRAME, cross.straps),
            (
                "CrossLiners",
                mat([0.197, 0.179, 0.139], 0.64, 0.468),
                cross.liners,
            ),
            (
                "CrossHeads",
                mat([0.111, 0.094, 0.069], 0.66, 0.375),
                cross.heads,
            ),
            (
                "Bedding",
                mat([0.034, 0.029, 0.023], 0.04, 0.58),
                band::bedding(side),
            ),
            // White on a dark background in both G exposures. The oxide red
            // is an estimate from the restored F's exterior strip:
            // <https://www.coloradophotosource.com/wp-content/uploads/2021/07/colorado-photos_8506222.jpg>.
            (
                "Field",
                mat([0.166, 0.032, 0.019], 0.07, 0.48),
                band::field(side),
            ),
            ("Liner", mat([0.444, 0.428, 0.394], 0.24, 0.52), inside),
            ("Fasteners", mat([0.171, 0.144, 0.107], 0.65, 0.38), screws),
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
