//! Sidewall details visible in the wing views of the Lockheed cockpit.
//! Coordinates on the curved tub follow its inner face. Depths, colours and
//! hidden cable runs are estimates. No unconfirmed switch legends are printed.

use glam::Vec3;

use super::inner_half_width;
use crate::cockpit_controls::polyline;
use crate::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{COCKPIT_GREEN, PANEL_BLACK};

mod consoles;

/// Local origin of the starboard switch bank in the left-wing view. The
/// lower rear corner and toggle row share a plane inboard of the wall.
pub(crate) const BANK_OFFSET: Vec3 = Vec3::new(-0.025, 0.244, -0.057);

fn bank(x: f32, y: f32, z: f32) -> Vec3 {
    BANK_OFFSET + Vec3::new(x, y, z)
}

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
    coaming(&mut parts);
    starboard_box(&mut parts);
    port_console(&mut parts);
    footwell(&mut parts);
    consoles::populate(&mut parts);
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
    .collect()
}

fn frames(parts: &mut Liners, side: f32) {
    let bow = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    for y in [bow + 0.335, bow, bow - 0.34, bow - 0.61] {
        for i in 0..14 {
            let z = -0.17 + i as f32 * 0.05;
            let a = wall(side, y, z, 0.006);
            let b = wall(side, y, z + 0.05, 0.006);
            let h = (b - a) * 0.5;
            let mid = (a + b) * 0.5;
            parts.skin.slab(mid, Vec3::X * 0.008, Vec3::Y * 0.015, h);
            parts.metal.ellipsoid(
                mid - side * Vec3::X * 0.008,
                Vec3::new(0.002, 0.0038, 0.0038),
                8,
                4,
            );
        }
    }
    for z in [0.012, 0.518] {
        let stiffener: Vec<_> = (0..=22)
            .map(|i| wall(side, 0.79 - 0.05 * i as f32, z, 0.014))
            .collect();
        polyline(&mut parts.skin, &stiffener, 0.009, 8);
    }
}

fn cables(parts: &mut Liners, side: f32) {
    for dz in [0.0, 0.011] {
        let path = [
            (0.794, 0.33),
            (0.753, 0.40),
            (0.703, 0.447),
            (0.649, 0.47),
            (0.53, 0.479),
            (0.41, 0.477),
            (0.34, 0.461),
            (0.299, 0.412),
            (0.26, 0.361),
        ];
        let points = path.map(|(y, z)| wall(side, y, z + dz, 0.025));
        polyline(&mut parts.loom, &points, 0.005, 10);
        for i in [2, 4, 6] {
            if let Some(&at) = points.get(i) {
                parts.metal.tube(
                    at - Vec3::Y * 0.005,
                    at + Vec3::Y * 0.005,
                    0.0065,
                    0.0065,
                    10,
                );
            }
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

/// Z-4972 shows a panel with an upper bank, an aft-facing row of toggles
/// and a cable dropping into the lower corner of the wall.
fn starboard_box(parts: &mut Liners) {
    let face = 0.332;
    plate_details(parts, face);
    parts
        .skin
        .cuboid(bank(face, -0.084, 0.252), bank(0.398, 0.244, 0.41));
    parts
        .enamel
        .cuboid(bank(face - 0.007, 0.006, 0.275), bank(face, 0.234, 0.414));
    parts
        .enamel
        .cuboid(bank(face - 0.009, -0.079, 0.259), bank(face, -0.004, 0.359));
    for i in 0..7 {
        let base = bank(face + 0.012, 0.032 + i as f32 * 0.030, 0.41);
        let tip = base + Vec3::new(-0.012, 0.0, 0.027);
        parts.metal.tube(base, tip, 0.004, 0.003, 10);
        parts
            .fittings
            .tube(tip - Vec3::Z * 0.01, tip, 0.006, 0.007, 10);
    }
    for i in 0..4 {
        let base = bank(face - 0.009, -0.046, 0.273 + i as f32 * 0.023);
        let tip = base + Vec3::new(-0.025, 0.0, 0.005);
        parts
            .metal
            .tube(base, base - Vec3::X * 0.004, 0.008, 0.008, 10);
        parts.metal.tube(base, tip, 0.0025, 0.004, 10);
    }
    for y in [0.035, 0.089] {
        let base = bank(face - 0.007, y, 0.357);
        parts
            .metal
            .tube(base, base - Vec3::X * 0.006, 0.019, 0.019, 16);
        parts.fittings.tube(
            base - Vec3::X * 0.006,
            base - Vec3::X * 0.031,
            0.016,
            0.013,
            16,
        );
    }
    parts.metal.cuboid(
        bank(face - 0.008, 0.118, 0.329),
        bank(face - 0.007, 0.212, 0.373),
    );
    for y in [0.016, 0.224] {
        for z in [0.286, 0.404] {
            parts
                .metal
                .ellipsoid(bank(face - 0.007, y, z), Vec3::splat(0.004), 8, 6);
        }
    }
    polyline(
        &mut parts.loom,
        &[
            bank(0.331, 0.046, 0.285),
            bank(0.314, 0.046, 0.26),
            bank(0.324, 0.042, 0.219),
            wall(1.0, 0.204, -0.014, 0.026),
        ],
        0.009,
        10,
    );
}

/// Port pedestal behind the quadrant with the trim wheel on its inner face.
fn port_console(parts: &mut Liners) {
    parts.skin.cuboid(
        Vec3::new(-0.409, 0.006, -0.135),
        Vec3::new(-0.292, 0.561, 0.104),
    );
    parts.enamel.cuboid(
        Vec3::new(-0.292, 0.028, -0.045),
        Vec3::new(-0.289, 0.224, 0.159),
    );
    for y in [0.041, 0.209] {
        for z in [-0.031, 0.141] {
            parts
                .metal
                .ellipsoid(Vec3::new(-0.288, y, z), Vec3::splat(0.0045), 10, 6);
        }
    }
    let hub = Vec3::new(-0.292, fs_to_y(126.0) + 0.095, 0.072);
    parts
        .metal
        .tube(hub, hub + Vec3::X * 0.04, 0.021, 0.018, 14);
    parts.enamel.cuboid(
        Vec3::new(-0.402, -0.004, 0.04),
        Vec3::new(-0.30, 0.006, 0.16),
    );
    for x in [-0.38, -0.343] {
        let base = Vec3::new(x, -0.004, 0.122);
        parts
            .metal
            .tube(base, base - Vec3::Y * 0.008, 0.011, 0.011, 12);
        parts.fittings.tube(
            base - Vec3::Y * 0.008,
            base - Vec3::Y * 0.026,
            0.009,
            0.01,
            12,
        );
    }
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

/// Raised rims around the starboard controls. Only the legible lettering in
/// the Lockheed images is carried by the display atlas.
fn plate_details(parts: &mut Liners, face: f32) {
    for y in [0.035, 0.089] {
        let boss = bank(face - 0.007, y, 0.357);
        for i in 0..24 {
            let angle = i as f32 * std::f32::consts::TAU / 24.0;
            let r = Vec3::new(0.0, angle.sin(), angle.cos());
            parts.fittings.tube(
                boss + r * 0.016 - Vec3::X * 0.007,
                boss + r * 0.013 - Vec3::X * 0.03,
                0.0014,
                0.0014,
                8,
            );
        }
        parts.metal.tube(
            boss - 0.031 * Vec3::X,
            boss - 0.032 * Vec3::X,
            0.007,
            0.0065,
            16,
        );
    }
    for y in [0.124, 0.206] {
        for z in [0.335, 0.367] {
            let pt = bank(face - 0.008, y, z);
            parts
                .fittings
                .ellipsoid(pt, Vec3::new(0.001, 0.002, 0.002), 10, 6);
        }
    }
    for y in [0.009, 0.231] {
        let pt = bank(face - 0.007, y, 0.344);
        parts.metal.tube(
            pt - Vec3::Z * 0.067,
            pt + Vec3::Z * 0.067,
            0.0016,
            0.0016,
            10,
        );
    }
}

// The rounded return is visible in both wing views, extending aft of the
// instrument face. Its rolled edge is distinct from the rim of the board.
fn coaming(parts: &mut Liners) {
    let contract = crate::cockpit_reservation::p38g_cockpit_contract();
    let [_, y, z] = contract.main_instrument_panel.center_m;
    let rim: Vec<_> = contract
        .main_instrument_panel_outline_m
        .iter()
        .copied()
        .filter(|[_, h]| *h >= 0.0)
        .map(|[x, h]| Vec3::new(x, y - 0.02, z + h + 0.004))
        .collect();
    let lip: Vec<_> = rim
        .iter()
        .map(|p| {
            let side = (p.x.abs() / 0.35).min(1.0);
            *p + Vec3::new(
                0.13 * p.x,
                -0.125 - 0.33 * side.powi(3),
                0.013 + 0.036 * side,
            )
        })
        .collect();
    // Both surfaces need to read against the bright side glass.
    let layers = [rim, lip.clone()];
    let outside = crate::mesh::Inside::Point(Vec3::new(0., y, z - 1.));
    parts.enamel.loft_open(&layers, outside);
    let lining: Vec<Vec<_>> = layers
        .iter()
        .map(|row| {
            row.iter()
                .map(|p| *p - Vec3::new(p.x, 0., p.z - z).normalize_or(Vec3::Z) * 0.002)
                .collect()
        })
        .collect();
    parts.enamel.loft_open(
        &lining,
        crate::mesh::Inside::Point(Vec3::new(0., y, z + 1.)),
    );
    polyline(&mut parts.metal, &lip, 0.004, 12);
    for point in lip.iter().step_by(3) {
        let root = *point + Vec3::Y * 0.002;
        parts.metal.ellipsoid(root, Vec3::splat(0.003), 10, 6);
    }
}

// Continue the windscreen bow onto the tub. The angle changes at the sill,
// where the curved window disappears into its channel.
fn bow_foot(parts: &mut Liners, side: f32) {
    let y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let start = crate::gondola::canopy_point(y, side * std::f32::consts::FRAC_PI_2);
    let path = [
        start - Vec3::X * side * 0.022,
        wall(side, y, 0.517, 0.014),
        wall(side, y, 0.455, 0.017),
        wall(side, y, 0.370, 0.019),
    ];
    for pair in path.windows(2) {
        if let &[a, b] = pair {
            let dz = (b - a) * 0.5;
            let mid = (b + a) * 0.5;
            let x = Vec3::X * side;
            parts.skin.slab(mid, x * 0.015, Vec3::Y * 0.015, dz);
            parts
                .skin
                .slab(mid - Vec3::Y * 0.016, x * 0.021, Vec3::Y * 0.003, dz);
            parts
                .loom
                .slab(mid - x * 0.015, x * 0.002, Vec3::Y * 0.004, dz);
            parts.metal.tube(
                mid - Vec3::Y * 0.019,
                mid - Vec3::Y * 0.022,
                0.005,
                0.004,
                12,
            );
        }
    }
}
