//! Fold lying across the port belt in the starboard view. The
//! attachment behind the fold and its return length are estimates.

use super::{Inside, Lay, MeshBuilder, PI, Vec3};
use crate::mesh::fair_curve;
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Section {
    p: Vec3,
    axis: Vec3,
    tangent: Vec3,
    up: Vec3,
}

impl Section {
    fn at(p: Vec3, along: Vec3, across: Vec3) -> Self {
        let tangent = along.normalize();
        let up = tangent.cross(across).normalize();
        let axis = up.cross(tangent) * across.length();
        Self {
            p,
            axis,
            tangent,
            up,
        }
    }

    fn radial(self, angle: f32) -> Vec3 {
        let (s, c) = angle.sin_cos();
        self.up * c - self.tangent * s
    }
}

pub(super) fn folded(
    lay: &Lay,
    metal: &mut MeshBuilder,
    belt: &mut MeshBuilder,
    seams: &mut MeshBuilder,
) {
    let pin = lay.ring + lay.across * 0.022 - lay.forward * 0.0135 + lay.face * 0.014;
    fasten(lay, pin, metal);
    let points = fair_curve(
        &[
            pin,
            pin - lay.forward * 0.008,
            Vec3::new(-0.155, 0.037, 0.065),
            Vec3::new(-0.167, 0.014, 0.075),
            Vec3::new(-0.188, -0.017, 0.0935),
            Vec3::new(-0.205, -0.047, 0.112),
            Vec3::new(-0.210, -0.071, 0.118),
        ],
        6,
    );
    loop_end(&points, lay.across * 0.0064, belt, seams);
    let eye = Vec3::new(-0.138, -0.004, 0.058);
    let bar = Vec3::new(0.770, -0.286, -0.572).normalize();
    let corner = lay.heel() + lay.across * 0.031;
    metal.tube(eye - bar * 0.015, eye + bar * 0.015, 0.0026, 0.0026, 16);
    let tangent = Vec3::new(0., -1., 0.5).normalize();
    for side in [-1., 1.] {
        let hinge = eye + bar * side * 0.0145;
        let cheek = hinge - tangent * 0.0085;
        let support = corner + lay.face * (0.0085 - side * 0.0085);
        metal.tube(hinge, cheek, 0.0025, 0.0026, 14);
        metal.tube(cheek, support, 0.0026, 0.003, 14);
    }
    let tail = fair_curve(
        &[
            eye,
            eye + tangent * 0.012,
            Vec3::new(-0.141, -0.026, 0.073),
            Vec3::new(-0.148, -0.038, 0.086),
            Vec3::new(-0.160, -0.049, 0.099),
            Vec3::new(-0.174, -0.069, 0.115),
        ],
        6,
    );
    loop_end(&tail, bar * 0.0091, belt, seams);
}

fn loop_end(points: &[Vec3], across: Vec3, belt: &mut MeshBuilder, seams: &mut MeshBuilder) {
    let Some(&pin) = points.first() else {
        return;
    };
    let frames: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let a = points.get(i.saturating_sub(1)).copied().unwrap_or(p);
            let b = points.get(i.wrapping_add(1)).copied().unwrap_or(p);
            Section::at(p, b - a, across)
        })
        .collect();
    let mut rim = Vec::new();
    let mut thread = [Vec::new(), Vec::new()];
    if let [start, .., end] = frames.as_slice() {
        // Wind out along the back, over the free end and back along
        // the face. Share the first row to close the root bend.
        for j in 0..16 {
            row(*start, PI * j as f32 / 16., 0.0047, &mut rim, &mut thread);
        }
        for &frame in &frames {
            row(frame, PI, depth(frame.p, pin), &mut rim, &mut thread);
        }
        for j in 1..12 {
            row(
                *end,
                PI + PI * j as f32 / 12.,
                depth(end.p, pin),
                &mut rim,
                &mut thread,
            );
        }
        for &frame in frames.iter().rev() {
            row(frame, 0., depth(frame.p, pin), &mut rim, &mut thread);
        }
    }
    belt.loft(&rim, false, Inside::Winding);
    for wire in thread {
        seams.loft(&wire, false, Inside::Axis);
    }
}

fn depth(p: Vec3, pin: Vec3) -> f32 {
    0.00235 + 0.00235 * (1. - ((p.distance(pin) - 0.003) / 0.014).clamp(0., 1.)).powi(2)
}

fn row(
    frame: Section,
    angle: f32,
    d: f32,
    rim: &mut Vec<Vec<Vec3>>,
    thread: &mut [Vec<Vec<Vec3>>; 2],
) {
    let normal = frame.radial(angle);
    let centre = frame.p + normal * d;
    let flat = frame.axis;
    rim.push(
        [
            (1., 0.),
            (0.97, 0.68),
            (0.89, 1.),
            (0., 1.10),
            (-0.89, 1.),
            (-0.97, 0.68),
            (-1., 0.),
            (-0.97, -0.68),
            (-0.89, -1.),
            (0., -1.10),
            (0.89, -1.),
            (0.97, -0.68),
        ]
        .map(|(x, y)| centre + flat * x + normal * y * 0.00115)
        .into_iter()
        .rev()
        .collect(),
    );
    for (w, side) in thread.iter_mut().zip([-1., 1.]) {
        let point = centre + flat * side * 0.84 + normal * 0.0011;
        w.push(
            (0..6)
                .map(|k| {
                    let (s, c) = (TAU * k as f32 / 6.).sin_cos();
                    point + (frame.axis.normalize() * s + normal * c) * 0.00039
                })
                .collect(),
        );
    }
}

fn fasten(lay: &Lay, pin: Vec3, m: &mut MeshBuilder) {
    let a = lay.across;
    let joint = pin + a * 0.012;
    m.tube(pin - a * 0.013, joint, 0.0027, 0.0027, 16);
    m.tube(joint, lay.ring + a * 0.040, 0.0034, 0.0038, 16);
    m.revolve(
        pin - a * 0.012,
        -a,
        &[
            [-0.001, 0.],
            [-0.001, 0.004],
            [0.001, 0.004],
            [0.002, 0.002],
            [0.002, 0.],
        ],
        18,
    );
    let keeper = lay.heel() + lay.face * 0.017 + a * 0.024;
    // The small eye rises clear of the bar then turns out of the
    // plane of the web; its offset hides one heel from the port view.
    let right = Vec3::new(0.599, 0.801, 0.);
    let up = Vec3::new(-0.57, 0.427, 0.702);
    let hub = keeper + lay.forward * 0.006 + a * 0.004 + up * 0.0056;
    let mut rim = Vec::new();
    for i in 0..=20 {
        let (s, c) = (PI * i as f32 / 20.).sin_cos();
        rim.push(hub - right * c * 0.007 + up * s * 0.0067);
    }
    m.conduit(&rim, 0.0018, 12);
    for side in [-1., 1.] {
        m.tube(
            keeper + a * side * 0.0067,
            hub + right * side * 0.007 + up * 0.001,
            0.0018,
            0.0018,
            12,
        );
    }
}
