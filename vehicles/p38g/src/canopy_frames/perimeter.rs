//! Lower edges of the fixed lights. Two ridges run inside the skin
//! cut in Z-4986. Their spacing is a photographic estimate. The
//! folded section under the glass and the end tapers are inferred.

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::canopy::span;
use crate::drawing::{HATCH_AFT_FRAME_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::{POST_FOOT, REAR_RIM_END_FS_IN, canopy_point};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};

struct Press {
    p: Vec3,
    inward: Vec3,
    depth: f32,
}

impl Press {
    fn at(&self, x: f32, z: f32) -> Vec3 {
        self.p + self.inward * (x * 0.001 * self.depth) - Vec3::Z * (z * 0.001)
    }
}

fn forward_depth(side: f32, y: f32) -> f32 {
    // The flange narrows under the inclined post and fixed arch.
    let room = ((0.882 - y) / 0.079).min((y - 0.35) / 0.139);
    let depth = 0.48 + 0.52 * room.clamp(0., 1.);
    // Leave room for the moving flap handle on the starboard side.
    let relief = ((0.089 - (y - 0.615).abs()) / 0.062).clamp(0., 1.);
    depth - if side > 0. { 0.27 * relief } else { 0. }
}

/// Limit the pressed hood just under the innermost roll. Below
/// this fold it flares out again to clear the quadrant handles.
pub(crate) fn under_bead(mut p: Vec3) -> Vec3 {
    if (fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN)..=fs_to_y(POST_FOOT)).contains(&p.y) {
        let side = p.x.signum();
        let edge = canopy_point(p.y, FRAC_PI_2);
        let offset = 0.038 * forward_depth(side, p.y) + 0.008;
        let away = (edge.z - p.z - 0.023).max(0.) * 1.46 + (p.z - edge.z).max(0.) * 0.43;
        let gap = edge.x - offset + away - p.x.abs();
        // Fillet the transition into the developed section.
        let eased = (0.012 - gap.abs()).max(0.).powi(2) / 0.048;
        p.x += side * (gap.min(0.) - eased);
    }
    p
}

fn path(side: f32, front: bool) -> Vec<Press> {
    let (start, end) = if front {
        (POST_FOOT, WINDSCREEN_TOP_FRAME_FS_IN)
    } else {
        (HATCH_AFT_FRAME_FS_IN, REAR_RIM_END_FS_IN - 0.4)
    };
    let mut line = Vec::new();
    let mut from = fs_to_y(start);
    for to in span(from, fs_to_y(end)).skip(1) {
        let count = ((from - to) / 0.011).ceil().max(1.) as usize;
        for i in 0..=count {
            if i == 0 && !line.is_empty() {
                continue;
            }
            let y = from + (to - from) * (i as f32 / count as f32);
            let depth = if front { forward_depth(side, y) } else { 0.55 };
            line.push(Press {
                p: canopy_point(y, side * FRAC_PI_2),
                inward: -side * Vec3::X,
                depth,
            });
        }
        from = to;
    }
    line
}

fn channel(mesh: &mut MeshBuilder, edge: &[Press], profile: &[[f32; 2]]) {
    let rows: Vec<_> = edge
        .iter()
        .map(|section| profile.iter().map(|&[x, z]| section.at(x, z)).collect())
        .collect();
    mesh.loft(&rows, true, Inside::Axis);
}

fn retain(mesh: &mut MeshBuilder, edge: &[Press]) {
    channel(
        mesh,
        edge,
        &[
            [2., 0.7],
            [24., 0.7],
            [27., 4.5],
            [27., 6.],
            [25., 7.],
            [3., 7.],
        ],
    );
    channel(
        mesh,
        edge,
        &[
            [23., 5.],
            [26., 4.],
            [39., 13.],
            [40., 17.],
            [37., 19.],
            [22., 8.],
        ],
    );
    channel(
        mesh,
        edge,
        &[[18., 6.], [23., 6.], [27., 21.], [24., 21.], [21., 20.]],
    );
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut inner = MeshBuilder::new();
    let mut seal = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
    for side in [-1., 1.] {
        for front in [true, false] {
            let edge = path(side, front);
            retain(&mut inner, &edge);
            channel(
                &mut seal,
                &edge,
                &[
                    [0., 0.15],
                    [5., -0.35],
                    [15., -0.2],
                    [22., 0.15],
                    [22., 1.3],
                    [0., 1.3],
                ],
            );
            for (x, z, r) in [(25., 5., 0.0021), (38., 17., 0.0039)] {
                let ridge: Vec<_> = edge.iter().map(|s| s.at(x, z)).collect();
                trim.conduit(&ridge, r, 14);
            }
        }
    }
    let role = P38PartRole::CabinInterior;
    vec![
        fixed(
            "/P38g/Canopy/LowerChannels",
            role,
            mat([0.032, 0.041, 0.030], 0.19, 0.46),
            inner,
        ),
        fixed(
            "/P38g/Canopy/LowerChannels/Seal",
            role,
            mat([0.009, 0.009, 0.008], 0., 0.63),
            seal,
        ),
        fixed(
            "/P38g/Canopy/LowerChannels/Beads",
            role,
            mat([0.218, 0.222, 0.18], 0.71, 0.34),
            trim,
        ),
    ]
}
