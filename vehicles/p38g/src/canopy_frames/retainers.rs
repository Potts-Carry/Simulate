//! The fixed lights turn onto the gondola at both ends. In the
//! overhead photo of 42-67079 (H proxy), eleven consecutive heads
//! span 48 px near the starboard rear rim. The registered scale along
//! the rim gives about 1¼ inches between centres. The forward spacing,
//! head form and section through the bedding are estimates.

mod seating;

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::canopy::span;
use crate::drawing::{
    HATCH_AFT_FRAME_FS_IN, INCH_M, WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y,
};
use crate::gondola::{
    POST_FOOT, REAR_RIM_END_FS_IN, canopy_point, gondola_point, opening_edge_theta,
};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::CANOPY_FRAME;

#[derive(Clone, Copy)]
struct Section {
    lip: Vec3,
    glass: Vec3,
    skin: Vec3,
    out: Vec3,
}

impl Section {
    fn port(self) -> Self {
        let flip = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        Self {
            lip: flip(self.lip),
            glass: flip(self.glass),
            skin: flip(self.skin),
            out: flip(self.out),
        }
    }

    fn offset(self, across: f32, height: f32) -> Vec3 {
        let side = if across < 0. { self.skin } else { self.glass };
        self.lip + side * (across.abs() * 0.001) + self.out * (height * 0.001)
    }
}

// Project each leg onto the normal plane of the seam. The same
// vertical extrusion that fits the sides would disappear into the
// skin where the seam turns across the crown.
fn section(p: Vec3, tangent: Vec3, direction: f32) -> Section {
    let across = |v: Vec3| (v - tangent * tangent.dot(v)).normalize_or_zero();
    let (glass, skin) = if p.x < 0.0001 {
        let into = -direction * Vec3::Y;
        let slopes = if direction > 0. {
            (0.55, 0.13)
        } else {
            (0.48, 0.52)
        };
        (
            (into + Vec3::Z * slopes.0).normalize(),
            (-into - Vec3::Z * slopes.1).normalize(),
        )
    } else {
        let g = canopy_point(p.y, FRAC_PI_2 - 0.05236);
        let s = gondola_point(p.y, opening_edge_theta(p.y) + 0.074);
        (across(g - p), across(s - p))
    };
    let out = (glass - skin).cross(tangent).normalize_or(Vec3::Z) * direction;
    Section {
        lip: p,
        glass,
        skin,
        out,
    }
}

fn starboard(front: bool) -> Vec<Section> {
    let (begin, end) = if front {
        (WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN)
    } else {
        (HATCH_AFT_FRAME_FS_IN, REAR_RIM_END_FS_IN)
    };
    let mut ys: Vec<_> = span(fs_to_y(begin), fs_to_y(end)).collect();
    if !front {
        ys.reverse();
    }
    let path: Vec<_> = ys.iter().map(|&y| canopy_point(y, FRAC_PI_2)).collect();
    let direction = if front { 1. } else { -1. };
    path.iter()
        .enumerate()
        .map(|(i, &p)| {
            let before = i.checked_sub(1).and_then(|j| path.get(j));
            let after = i.checked_add(1).and_then(|j| path.get(j));
            let tangent = match (before, after) {
                (Some(a), Some(b)) => ((p - *a).normalize() + (*b - p).normalize()).normalize(),
                (Some(a), _) => (p - *a).normalize(),
                _ => Vec3::X,
            };
            section(p, tangent, direction)
        })
        .collect()
}

fn sweep(mesh: &mut MeshBuilder, path: &[Section], profile: &[[f32; 2]]) {
    // Keep the bend at the seam in both faces. There is only one
    // strip here, so an internal wall would leave four faces on each
    // fold edge and smooth the highlight across the bedding.
    let rows = path
        .iter()
        .map(|s| {
            let skin = profile.iter().map(|&[x, z]| s.offset(-x, z));
            let glass = profile
                .iter()
                .rev()
                .filter(|&&[x, _]| x > 0.)
                .map(|&[x, z]| s.offset(x, z));
            skin.chain(glass).collect()
        })
        .collect::<Vec<_>>();
    mesh.folded_channel(&rows);
}

fn heads(mesh: &mut MeshBuilder, path: &[Section]) {
    let pitch = 1.25 * INCH_M;
    let mut along = pitch * 0.5;
    for pair in path.windows(2) {
        let &[a, b] = pair else {
            continue;
        };
        let len = a.lip.distance(b.lip);
        while along < len {
            let f = along / len;
            let p = a.offset(-3., 4.7).lerp(b.offset(-3., 4.7), f);
            let n = a.out.lerp(b.out, f).normalize();
            // The post foot has its own mounting bolts.
            let post = (p.y - fs_to_y(POST_FOOT)).abs() < 0.015;
            let bow = [WINDSCREEN_TOP_FRAME_FS_IN, HATCH_AFT_FRAME_FS_IN]
                .iter()
                .any(|&fs| (p.y - fs_to_y(fs)).abs() < 0.018);
            if !post && !bow {
                mesh.revolve(
                    p,
                    n,
                    &[
                        [-0.0007, 0.],
                        [-0.0007, 0.0046],
                        [0.0003, 0.0046],
                        [0.0005, 0.0038],
                        [0.0013, 0.0031],
                        [0.0017, 0.0019],
                        [0.0018, 0.],
                    ],
                    12,
                );
            }
            along += pitch;
        }
        along -= len;
    }
}

pub(crate) fn prims(assembly: &[P38MeshPrim]) -> [P38MeshPrim; 3] {
    let shell = seating::Shell::new(assembly);
    let mut flat = MeshBuilder::new();
    let mut rubber = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    for front in [true, false] {
        let starboard = starboard(front);
        let port = starboard
            .iter()
            .copied()
            .map(Section::port)
            .collect::<Vec<_>>();
        let port = shell.fit(&port);
        let starboard = shell.fit(&starboard);
        heads(&mut hardware, &port);
        heads(&mut hardware, &starboard);
        let path = port
            .into_iter()
            .skip(1)
            .rev()
            .chain(starboard)
            .collect::<Vec<_>>();
        sweep(
            &mut rubber,
            &path,
            &[[0., -2.5], [15.5, -2.5], [15.5, 1.8], [13., 3.1], [0., 3.1]],
        );
        sweep(
            &mut flat,
            &path,
            &[
                [0., 2.45],
                [13., 2.45],
                [13., 3.6],
                [12.1, 4.4],
                [9., 4.8],
                [0., 4.95],
            ],
        );
    }
    let outer = P38PartRole::CabinExterior;
    [
        fixed("/P38g/Canopy/Retainers", outer, CANOPY_FRAME, flat),
        fixed(
            "/P38g/Canopy/Retainers/Bedding",
            outer,
            mat([0.013, 0.014, 0.012], 0., 0.62),
            rubber,
        ),
        fixed(
            "/P38g/Canopy/Retainers/Heads",
            outer,
            mat([0.29, 0.286, 0.226], 0.73, 0.32),
            hardware,
        ),
    ]
}
