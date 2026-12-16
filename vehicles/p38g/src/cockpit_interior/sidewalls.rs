//! Sidewall details visible in the wing views of the Lockheed cockpit.
//! Coordinates on the curved tub follow its inner face. Depths, colours and
//! hidden cable runs are estimates. No unconfirmed switch legends are printed.

use glam::Vec3;

use super::inner_half_width;
use crate::cockpit_controls::polyline;
use crate::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{COCKPIT_GREEN, PANEL_BLACK};

pub(crate) mod banks;
pub(crate) mod radio;

struct Liners {
    skin: MeshBuilder,
    enamel: MeshBuilder,
    metal: MeshBuilder,
    loom: MeshBuilder,
    fittings: MeshBuilder,
}

fn wall(side: f32, y: f32, z: f32, depth: f32) -> Vec3 {
    Vec3::new(side * (inner_half_width(y, z) - depth), y, z)
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut parts = Liners {
        skin: MeshBuilder::new(),
        enamel: MeshBuilder::new(),
        metal: MeshBuilder::new(),
        loom: MeshBuilder::new(),
        fittings: MeshBuilder::new(),
    };
    for side in [-1.0, 1.0] {
        frames(&mut parts, side);
        bow_foot(&mut parts, side);
        cables(&mut parts, side);
    }

    let equipment = banks::populate(&mut parts);
    footwell(&mut parts);
    [
        ("WallFrames", COCKPIT_GREEN, parts.skin),
        ("ElectricalEnclosures", PANEL_BLACK, parts.enamel),
        (
            "WallFasteners",
            mat([0.42, 0.4, 0.34], 0.78, 0.39),
            parts.metal,
        ),
        (
            "WallHarness",
            mat([0.027, 0.024, 0.02], 0.0, 0.64),
            parts.loom,
        ),
        (
            "SwitchCaps",
            mat([0.055, 0.049, 0.038], 0.06, 0.27),
            parts.fittings,
        ),
    ]
    .into_iter()
    .map(|(name, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .chain(equipment)
    .collect()
}

// Flanges on the station frames stay below the local window cut. The
// translucent area above this line is part of the sliding light.
fn frames(parts: &mut Liners, side: f32) {
    let inward = -side * Vec3::X;
    let contract = crate::cockpit_reservation::p38g_cockpit_contract();
    for fs in [
        105.,
        115.,
        WINDSCREEN_TOP_FRAME_FS_IN,
        135.,
        145.5625,
        154.3,
    ] {
        let y = fs_to_y(fs);
        let top = crate::gondola::canopy_sill_z(y) - if fs < 110. { 0.08 } else { 0.023 };
        let bottom = super::floor_z_at(&contract, y) + 0.006;
        let centre = |i| {
            let z = bottom + (top - bottom) * i as f32 / 24.;
            wall(side, y, z, 0.004)
        };
        for (width, depth, offset) in [(0.018, 0.003, 0.), (0.009, 0.004, 0.006)] {
            let u = Vec3::Y * width;
            let v = inward * depth;
            let rings: Vec<_> = (0..=24)
                .map(|i| {
                    let p = centre(i) + inward * offset;
                    vec![p - u - v, p + u - v, p + u + v, p - u + v]
                })
                .collect();
            parts.skin.loft(&rings, true, crate::mesh::Inside::Axis);
        }
        for i in (1..24).step_by(2) {
            let base = centre(i) + inward * 0.009;
            parts
                .metal
                .tube(base, base + inward * 0.002, 0.0037, 0.0024, 10);
        }
    }
    for z in [0.012, 0.254] {
        let stiffener: Vec<_> = (0..=32)
            .map(|i| wall(side, 0.795 - 0.036 * i as f32, z, 0.015))
            .collect();
        parts.skin.conduit(&stiffener, 0.006, 10);
    }
}

fn bow_foot(parts: &mut Liners, side: f32) {
    let y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let foot = crate::gondola::canopy_point(y, side * std::f32::consts::FRAC_PI_2);
    let path = [
        foot - side * Vec3::X * 0.023,
        wall(side, y, 0.32, 0.015),
        wall(side, y, 0.271, 0.015),
        wall(side, y, 0.234, 0.016),
    ];
    let edge = Vec3::X * side;
    for (w, dy, depth) in [(0.014, 0., 0.013), (0.021, -0.016, 0.003)] {
        let rings: Vec<_> = path
            .iter()
            .map(|&p| {
                let centre = p + dy * Vec3::Y;
                let u = w * edge;
                let v = depth * Vec3::Y;
                vec![
                    centre - u - v,
                    centre + u - v,
                    centre + u + v,
                    centre - u + v,
                ]
            })
            .collect();
        parts.skin.loft(&rings, true, crate::mesh::Inside::Axis);
    }
    for p in path.iter().skip(1) {
        parts
            .metal
            .screw(*p - Vec3::Y * 0.019, Vec3::NEG_Y, 0.0043, p.z * 61.);
    }
    let top = foot - edge * 0.032;
    parts.skin.casting(
        top + Vec3::new(0., -0.012, -0.038),
        edge * 0.006,
        Vec3::Z * 0.042,
        Vec3::Y * 0.032,
        0.006,
    );
    for z in [0.012, 0.038, 0.064] {
        parts.metal.screw(
            top - Vec3::new(0., 0.027, z) - edge * 0.006,
            -edge,
            0.004,
            z * 69.,
        );
    }
}

fn cables(parts: &mut Liners, side: f32) {
    // Keep both lines on the lining beneath the glass and its channel.
    for dz in [0.0, 0.013] {
        let path = [
            (0.794, 0.304),
            (0.746, 0.331),
            (0.69, 0.345),
            (0.60, 0.342),
            (0.521, 0.314),
            (0.454, 0.285),
            (0.392, 0.279),
            (0.326, 0.281),
            (0.238, 0.245),
        ];
        let anchors = path.map(|(y, z): (f32, f32)| {
            let height = z.min(crate::gondola::canopy_sill_z(y) - 0.056);
            let relief = if side > 0. {
                ((0.102 - (y - 0.61).abs()) / 0.085).clamp(0., 1.)
            } else {
                0.
            };
            wall(
                side,
                y,
                height + dz - 0.043 * relief,
                0.021 - 0.013 * relief,
            )
        });
        parts
            .loom
            .conduit(&crate::mesh::fair_curve(&anchors, 4), 0.005, 10);
        for at in anchors.iter().step_by(3) {
            parts.metal.tube(
                *at - Vec3::Y * 0.005,
                *at + Vec3::Y * 0.005,
                0.0065,
                0.0065,
                12,
            );
        }
    }
    let low = [
        (0.74, -0.07),
        (0.55, -0.078),
        (0.38, -0.078),
        (0.21, -0.072),
        (0.10, -0.052),
        (0.055, 0.0),
        (0.04, 0.083),
        (0.04, 0.255),
    ];
    polyline(
        &mut parts.loom,
        &low.map(|(y, z)| wall(side, y, z, 0.026)),
        0.009,
        12,
    );
}

/// Low covers, tread strips and screw heads on the narrow footways either
/// side of the selector box. They sit directly on the forward floor.
fn footwell(parts: &mut Liners) {
    let contract = crate::cockpit_reservation::p38g_cockpit_contract();
    let floor = contract.floor_z_m[0];
    for (x, half) in [(-0.256, 0.022), (0.107, 0.071)] {
        let centre = Vec3::new(x, 0.596, floor + 0.002);
        parts
            .enamel
            .slab(centre, Vec3::X * half, Vec3::Y * 0.272, Vec3::Z * 0.002);
        for side in [-1.0, 1.0] {
            let edge = centre + Vec3::X * (half - 0.008) * side + Vec3::Z * 0.002;
            for dy in [-0.26, -0.12, 0.12, 0.26] {
                parts
                    .metal
                    .ellipsoid(edge + Vec3::Y * dy, Vec3::new(0.004, 0.004, 0.002), 8, 4);
            }
        }
        for i in 0..11 {
            let at = centre + Vec3::new(0.0, 0.054 + i as f32 * 0.018, 0.003);
            parts.fittings.slab(
                at,
                Vec3::X * (half - 0.014),
                Vec3::Y * 0.004,
                Vec3::Z * 0.0015,
            );
        }
    }
}
