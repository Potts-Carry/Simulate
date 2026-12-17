//! Z-4972 resolves the dark cap under the left spoke. The lower edge
//! in Z-4986 puts a second constraint on its depth as the column tilts.
//! The filter and socket back follow the position of the fluorescent
//! lights described in the H/J manual, section I, by analogy.

use glam::Vec3;
use std::f32::consts::TAU;

use super::{GRIP_BLACK, MeshBuilder, P38ControlJoint, P38MeshPrim, control};
use crate::mesh::mat;

const C: Vec3 = Vec3::new(-0.091, 0.550, 0.381);
const R: f32 = 0.0216;
const CAP: f32 = 0.024;

fn axis() -> Vec3 {
    Vec3::new(1., 0., -0.207).normalize()
}

fn normal() -> Vec3 {
    Vec3::new(0.207, 1., 1.).normalize()
}

pub(super) fn lens() -> Vec3 {
    C + normal() * R
}

pub(super) fn prims(pitch: P38ControlJoint) -> Vec<P38MeshPrim> {
    let mut metal = MeshBuilder::new();
    let mut body = MeshBuilder::new();
    let mut cap = MeshBuilder::new();
    let mut filter = MeshBuilder::new();
    barrel(&mut metal, &mut filter);
    socket(&mut cap, &mut metal);
    mount(&mut body, &mut metal);
    let steel = mat([0.24, 0.22, 0.191], 0.75, 0.27);
    let gloss = mat([0.010, 0.009, 0.009], 0.11, 0.185);
    let glass = mat([0.016, 0.013, 0.027], 0.1, 0.11);
    [
        ("Barrel", steel, metal),
        ("Foot", GRIP_BLACK, body),
        ("Cap", gloss, cap),
        ("Filter", glass, filter),
    ]
    .into_iter()
    .map(|(name, finish, mesh)| {
        let path = format!("/P38g/CockpitInterior/ControlColumn/LeftLamp/{name}");
        control(&path, finish, mesh, &[pitch])
    })
    .collect()
}

fn barrel(metal: &mut MeshBuilder, filter: &mut MeshBuilder) {
    let u = axis();
    let n = normal();
    let v = u.cross(n);
    metal.revolve(
        C,
        u,
        &[
            [-CAP, 0.],
            [-CAP, R - 0.003],
            [-CAP + 0.002, R],
            [-0.016, R],
            [-0.015, R - 0.0011],
            [0.017, R - 0.0011],
            [0.018, R],
            [0.022, R],
            [0.023, R - 0.0015],
            [0.023, 0.],
        ],
        48,
    );
    let curved = (0..=16)
        .map(|i| {
            let (s, c) = ((i as f32 - 8.) * 0.067).sin_cos();
            let radial = n * c + v * s;
            let at = |x, r| C + radial * r + u * x;
            vec![
                at(-0.0156, R - 0.00122),
                at(-0.0156, R),
                at(0.0176, R),
                at(0.0176, R - 0.00122),
            ]
        })
        .collect::<Vec<_>>();
    filter.folded_channel(&curved);
    for k in -3..=3 {
        let a = C + u * (k as f32 * 0.0047 + 0.001);
        let centres = (0..=12)
            .map(|i| {
                let (s, c) = ((i as f32 - 6.) * 0.098).sin_cos();
                a + (n * c + v * s) * 0.0222
            })
            .collect::<Vec<_>>();
        metal.conduit(&centres, 0.00062, 8);
    }
    for k in [-1., 1.] {
        let radial = n * 0.853 + v * (k * 0.522);
        let c = C + radial * 0.0211;
        metal.tube(c - u * 0.016, c + u * 0.018, 0.0016, 0.0016, 10);
    }
}

fn socket(body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let u = axis();
    let v = normal();
    let side = u.cross(v);
    let socket = C - u * CAP;
    body.revolve(
        socket,
        u,
        &[
            [-0.016, 0.],
            [-0.016, 0.013],
            [-0.015, 0.016],
            [-0.013, 0.0195],
            [-0.010, 0.0215],
            [0., 0.0215],
            [0.001, 0.023],
            [0.006, 0.023],
            [0.007, 0.022],
            [0.007, 0.020],
            [0.00625, 0.01942],
            [0.0015, 0.01942],
            [0.0015, 0.],
        ],
        48,
    );
    for i in 0..30 {
        let (a, b) = (i as f32 * TAU / 30.).sin_cos();
        let p = socket + (v * a + side * b) * 0.0215;
        body.tube(p - u * 0.010, p, 0.00059, 0.00059, 8);
    }
    metal.revolve(
        socket,
        u,
        &[
            [-0.017, 0.004],
            [-0.017, 0.008],
            [-0.0165, 0.010],
            [-0.0155, 0.010],
            [-0.0155, 0.004],
            [-0.017, 0.004],
        ],
        32,
    );
    body.screw(socket - u * 0.0165, -u, 0.004, 1.78);
}

fn mount(body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let u = axis();
    let socket = C + u * 0.017;
    body.revolve(
        socket,
        u,
        &[
            [-0.003, 0.019],
            [-0.002, 0.022],
            [0.001, 0.023],
            [0.006, 0.023],
            [0.009, 0.021],
            [0.010, 0.017],
            [0.010, 0.011],
            [0.006, 0.0109],
            [0.0059, 0.01885],
            [-0.003, 0.01885],
            [-0.003, 0.019],
        ],
        48,
    );
    let attach = socket + u * 0.026;
    metal.tube(socket + u * 0.008, attach, 0.011, 0.011, 24);
    metal.casting(attach, u * 0.007, Vec3::Y * 0.017, Vec3::Z * 0.015, 0.005);
    let n = (normal() - Vec3::Y * 1.8).normalize();
    let at = C + n * 0.020;
    metal.tube(at, at + n * 0.003, 0.0058, 0.0048, 18);
    metal.screw(at + n * 0.003, n, 0.0039, 2.51);
}
