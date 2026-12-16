//! The forward posts run from the bow to the lower retainer of the
//! windscreen. The two end positions are photographic estimates from
//! `vehicles/tools/p38g_sections.py` and the forward glazing mesh.
//! The central pane shares this straight edge with the side light.

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::{POST_FOOT, canopy_point, post_angle};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{CANOPY_FRAME, CANOPY_FRAME_INTERIOR};

struct Frame {
    centre: Vec3,
    across: Vec3,
    out: Vec3,
}

impl Frame {
    fn at(&self, width: f32, depth: f32) -> Vec3 {
        self.centre + self.across * width + self.out * depth
    }

    fn section(&self, profile: &[[f32; 2]]) -> Vec<Vec3> {
        profile.iter().map(|&[x, y]| self.at(x, y)).collect()
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut channel = MeshBuilder::new();
    let mut cap = MeshBuilder::new();
    let mut bedding = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    for sign in [-1., 1.] {
        let path = spine(sign);
        retainers(&mut channel, &mut cap, &mut bedding, &path);
        fasteners(&mut hardware, &mut screws, &path);
    }
    let outer = P38PartRole::CabinExterior;
    let inner = P38PartRole::CabinInterior;
    let rubber = mat([0.011, 0.012, 0.010], 0., 0.56);
    let metal = mat([0.246, 0.249, 0.217], 0.79, 0.31);
    let path = "/P38g/Canopy/QuarterPosts";
    vec![
        fixed(path, outer, CANOPY_FRAME, cap),
        fixed(&format!("{path}/Bedding"), outer, rubber, bedding),
        fixed(
            &format!("{path}/Channels"),
            inner,
            CANOPY_FRAME_INTERIOR,
            channel,
        ),
        fixed(&format!("{path}/Fasteners"), inner, metal, hardware),
        fixed(&format!("{path}/CapScrews"), outer, metal, screws),
    ]
}

fn spine(sign: f32) -> Vec<Frame> {
    let y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let top = post_angle(WINDSCREEN_TOP_FRAME_FS_IN);
    let head = canopy_point(y, sign * top);
    let foot = canopy_point(fs_to_y(POST_FOOT), sign * FRAC_PI_2);
    let run = foot - head;
    // The straight retainer is tangent to the centre pane at the
    // upper bow. A resilient bedding strip takes up the local angle
    // of the quarter light.
    let tangent = (head - canopy_point(y, sign * (top - 0.001))) * sign;
    let out = tangent.cross(run).normalize_or(Vec3::Z);
    let across = run.cross(out).normalize_or(Vec3::X);
    (0..=80)
        .map(|i| Frame {
            centre: head.lerp(foot, i as f32 / 80.),
            across,
            out,
        })
        .collect()
}
fn retainers(
    inner: &mut MeshBuilder,
    outer: &mut MeshBuilder,
    seal: &mut MeshBuilder,
    path: &[Frame],
) {
    let sweep = |mesh: &mut MeshBuilder, profile: &[[f32; 2]]| {
        let rows: Vec<_> = path.iter().map(|f| f.section(profile)).collect();
        mesh.loft(&rows, true, Inside::Axis);
    };
    sweep(
        outer,
        &[
            [-0.016, 0.0032],
            [-0.016, 0.0047],
            [-0.0148, 0.0061],
            [0., 0.0065],
            [0.0148, 0.0061],
            [0.016, 0.0047],
            [0.016, 0.0032],
        ],
    );
    sweep(
        seal,
        &[
            [-0.018, -0.003],
            [-0.018, 0.0036],
            [0.018, 0.0036],
            [0.018, -0.003],
        ],
    );
    sweep(
        inner,
        &[
            [-0.014, -0.002],
            [-0.013, -0.006],
            [-0.007, -0.006],
            [-0.007, -0.012],
            [-0.005, -0.014],
            [0.005, -0.014],
            [0.007, -0.012],
            [0.007, -0.006],
            [0.013, -0.006],
            [0.014, -0.002],
        ],
    );
    for sign in [-1., 1.] {
        let line: Vec<_> = path.iter().map(|f| f.at(sign * 0.011, -0.006)).collect();
        seal.conduit(&line, 0.00086, 8);
    }
}

fn fasteners(metal: &mut MeshBuilder, heads: &mut MeshBuilder, path: &[Frame]) {
    for (i, frame) in path.iter().enumerate().skip(5).step_by(7) {
        let n = frame.out;
        let p = frame.at(0., -0.014);
        metal.tube(p, p - n * 0.001, 0.0042, 0.0042, 20);
        metal.tube(p - n * 0.001, p - n * 0.003, 0.0034, 0.0032, 6);
        heads.screw(frame.at(0., 0.0064), n, 0.0036, i as f32 * 1.44);
    }
}
