//! Starboard heater control. The wing views show the upper legend.
//! The knob covers part of the slot in Z-4986. The fold depth,
//! attachment under the bow and lower end of the cable are inferred.

use std::f32::consts::PI;

use super::{Hardware, MeshBuilder, Vec3, fair_curve};

const TOP: Vec3 = Vec3::new(0.316, 0.3425, 0.6127);
const FOOT: Vec3 = Vec3::new(0.389, 0.3415, 0.418);
const SLOT: f32 = 0.00365;
const HALF: f32 = 0.0114;
const SKIN: f32 = 0.0016;

/// Centre of the marked face in aircraft axes.
pub(crate) const HEAT: Vec3 = Vec3::new(0.32815, 0.309, 0.556);

struct Guide {
    up: Vec3,
    right: Vec3,
    normal: Vec3,
}

impl Guide {
    fn frame() -> Self {
        let up = (TOP - FOOT).normalize();
        let lateral = Vec3::Y.cross(up).normalize();
        let right = (lateral - up.cross(lateral) * 0.245).normalize();
        Self {
            right,
            up,
            normal: right.cross(up),
        }
    }

    fn rails(&self, h: &mut Hardware) {
        let mid = TOP.midpoint(FOOT);
        let depth = self.normal * (SKIN * 0.5);
        for side in [-1., 1.] {
            let across = self.right * side;
            let inside = across * SLOT;
            let edge = across * HALF;
            let a = TOP + inside;
            let b = FOOT + inside;
            let c = FOOT + edge;
            let d = TOP + edge;
            for k in [0., 1.] {
                let corners = [a, b, c, d].map(|p| p - self.normal * (k * SKIN));
                h.cast.polygon(&corners, self.normal * (1. - 2. * k));
            }
            h.cast
                .polygon(&[a, b, b - 2. * depth, a - 2. * depth], -across);
            h.cast
                .polygon(&[c, d, d - 2. * depth, c - 2. * depth], across);
            h.cast.casting(
                mid + edge - self.normal * 0.0047,
                (TOP - FOOT) * 0.5,
                self.normal * 0.0047,
                across * 0.001,
                0.003,
            );
            h.cast.tube(a, b, 0.00057, 0.00057, 8);
        }
        // Leave a recessed, dark cavity behind the cutout.
        h.rubber.casting(
            mid - self.normal * 0.00865,
            self.right * 0.0058,
            (TOP - FOOT) * 0.5 + self.up * 0.006,
            self.normal * 0.0012,
            0.004,
        );
    }

    fn cap(&self, mesh: &mut MeshBuilder, start: Vec3, sign: f32, height: f32) {
        let up = self.up * sign;
        let off = self.normal * SKIN;
        // A semicircular punch terminates the slot. Join the inner
        // arc to the three straight sides without filling the hole.
        let section = |i: u32| {
            let (s, c) = (PI * i as f32 / 24.).sin_cos();
            let v = self.right * c + up * s;
            let length = (HALF / c.abs().max(0.001)).min(height / s.max(0.001));
            (start + v * SLOT, start + v * length)
        };
        for i in 0..24 {
            let (a, b) = section(i);
            let (d, c) = section(i + 1);
            mesh.polygon(&[a, b, c, d], self.normal);
            mesh.polygon(&[a - off, b - off, c - off, d - off], -self.normal);
            mesh.polygon(&[a, d, d - off, a - off], start - a);
            mesh.polygon(&[b, c, c - off, b - off], b - start);
        }
    }

    fn mounts(&self, h: &mut Hardware) {
        let axle = self.right;
        for (origin, dz, length, angle) in [
            (TOP, 0.020, 0.024, 0.14),
            (TOP, -0.034, 0.026, 0.77),
            (FOOT, 0.053, 0.030, 0.49),
            (FOOT, -0.010, 0.019, -0.75),
        ] {
            let heel = origin + self.up * dz - self.normal * 0.005;
            let tab = heel + axle * length;
            let root = if dz > 0.017 && origin == TOP {
                heel - self.up * 0.009
            } else {
                heel + axle * 0.010
            };
            h.cast.casting(
                root.midpoint(tab),
                (tab - root) * 0.52,
                self.normal * 0.003,
                self.up * 0.006,
                0.003,
            );
            h.alloy.screw(
                tab - axle * 0.004 + self.normal * 0.0029,
                self.normal,
                0.00315,
                angle,
            );
        }
    }
}

fn slider(h: &mut Hardware, slot: &Guide) {
    let stem = TOP - slot.up * 0.062;
    let direction = (HEAT - stem).normalize();
    let n = Vec3::new(-0.10, -0.9949874, 0.);
    h.steel.tube(
        stem - direction * 0.006,
        HEAT - n * 0.014,
        0.0033,
        0.0033,
        20,
    );
    h.alloy.revolve(
        HEAT,
        n,
        &[
            [-0.025, 0.],
            [-0.025, 0.004],
            [-0.022, 0.0064],
            [-0.017, 0.0064],
            [-0.015, 0.010],
            [-0.015, 0.],
        ],
        24,
    );
    h.rubber.revolve(
        HEAT,
        n,
        &[
            [-0.019, 0.],
            [-0.019, 0.0045],
            [-0.018, 0.010],
            [-0.016, 0.0134],
            [-0.012, 0.0159],
            [-0.008, 0.0163],
            [-0.005, 0.0158],
            [-0.0042, 0.0164],
            [-0.0022, 0.0166],
            [-0.0007, 0.0155],
            [0., 0.014],
            [0., 0.],
        ],
        44,
    );
}

fn line(h: &mut Hardware, slot: &Guide) {
    let end = FOOT - slot.up * 0.009 - slot.normal * 0.004;
    let conduit = [
        end,
        Vec3::new(0.390, 0.335, 0.403),
        Vec3::new(0.387, 0.322, 0.380),
        Vec3::new(0.386, 0.3165, 0.354),
        Vec3::new(0.383, 0.3165, 0.324),
        Vec3::new(0.381, 0.3185, 0.303),
        Vec3::new(0.390, 0.324, 0.284),
        Vec3::new(0.413, 0.3315, 0.265),
        Vec3::new(0.422, 0.334, 0.248),
    ];
    h.cable.conduit(&fair_curve(&conduit, 5), 0.0034, 14);
    let neck = Vec3::new(0.390, 0.335, 0.403);
    h.alloy.revolve(
        end,
        (neck - end).normalize(),
        &[
            [-0.003, 0.0034],
            [-0.003, 0.0052],
            [0., 0.006],
            [0.004, 0.006],
            [0.005, 0.0046],
            [0.008, 0.0043],
            [0.008, 0.0034],
            [-0.003, 0.0034],
        ],
        18,
    );
}

pub(super) fn build(h: &mut Hardware) {
    let slot = Guide::frame();
    slot.rails(h);
    slot.cap(&mut h.cast, TOP, 1., 0.0157);
    slot.cap(&mut h.cast, FOOT, -1., 0.011);
    slot.mounts(h);
    slider(h, &slot);
    line(h, &slot);
}

// The white stencil lies on the pale stamped metal. An opaque
// rectangular placard would hide its finish around the letters.
pub(super) fn legend() -> MeshBuilder {
    let mut paint = MeshBuilder::new();
    let f = Guide::frame();
    let centre = TOP + f.up * 0.0103 + f.normal * 0.00027;
    let point = |u, v| centre + (f.right * u + f.up * v) * 0.001;
    let stroke = |mesh: &mut MeshBuilder, a: Vec3, b: Vec3| {
        let across = f.normal.cross(b - a).normalize() * 0.00063;
        mesh.polygon(&[a - across, a + across, b + across, b - across], f.normal);
    };
    for i in 0..24 {
        let o = |j: u32, width: f32| {
            let (s, c) = (PI * j as f32 / 12.).sin_cos();
            point(-3.51 + (2.38 + width) * c, (2.94 + width) * s)
        };
        let arc = [o(i, -0.62), o(i, 0.62), o(i + 1, 0.62), o(i + 1, -0.62)];
        paint.polygon(&arc, f.normal);
    }
    for x in [1.36, 5.83] {
        stroke(&mut paint, point(x, -3.5), point(x, 3.5));
    }
    stroke(&mut paint, point(1.52, 3.08), point(5.67, -3.08));
    paint
}
