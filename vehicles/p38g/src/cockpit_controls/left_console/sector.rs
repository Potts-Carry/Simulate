//! Open lever slots in the two rolled caps. A blade stays parallel to
//! its slot until clear of the lip. The axial offsets of the ball grips
//! are independent of the spacing of the blades.

use super::{
    AFT, CADMIUM, FORE, GRIP_BLACK, Housing, KNOB_IVORY, MeshBuilder, P38MeshPrim, Vec3,
    WORN_STEEL, X, Y, Z, control, turn,
};
use crate::mesh::Inside;

const WIDTH: f32 = 0.021;
const SLOT: f32 = 0.008;
const AFT_R: f32 = 0.081;
const FORE_R: f32 = 0.057;

struct Lever {
    channel: &'static str,
    pivot: Vec3,
    end: Vec3,
    travel: f32,
    radius: f32,
}

fn slot(origin: Vec3, index: usize) -> Vec3 {
    origin - X * (index as f32 + 0.5) * WIDTH
}

pub(super) fn levers() -> Vec<P38MeshPrim> {
    let mut parts = Vec::new();
    for (channel, origin, index, centre, travel, radius) in [
        (
            "throttle_left",
            AFT,
            1,
            [-0.298, 0.276, 0.308],
            -1.50,
            0.0188,
        ),
        (
            "throttle_right",
            AFT,
            0,
            [-0.245, 0.283, 0.309],
            -1.50,
            0.0188,
        ),
        (
            "propeller_left",
            AFT,
            3,
            [-0.369, 0.302, 0.289],
            -1.59,
            0.0128,
        ),
        (
            "propeller_right",
            AFT,
            2,
            [-0.341, 0.295, 0.296],
            -1.59,
            0.0128,
        ),
        (
            "mixture_left",
            FORE,
            3,
            [-0.363, 0.580, 0.273],
            -1.21,
            0.0123,
        ),
        (
            "mixture_right",
            FORE,
            2,
            [-0.329, 0.585, 0.269],
            -1.04,
            0.0123,
        ),
    ] {
        let lever = Lever {
            channel,
            pivot: slot(origin, index),
            end: Vec3::from(centre),
            travel,
            radius,
        };
        parts.extend(lever.build());
    }
    parts
}

impl Lever {
    fn build(&self) -> [P38MeshPrim; 3] {
        let Self {
            channel,
            pivot,
            end,
            travel,
            radius,
        } = *self;
        let joint = [turn(channel, pivot, X, travel, 0.)];
        let mut blade = MeshBuilder::new();
        let mut collar = MeshBuilder::new();
        let mut knob = MeshBuilder::new();
        let throttle = channel.starts_with("throttle");
        let straight = Vec3::new(pivot.x, end.y, end.z);
        let d = straight - pivot;
        let axis = d.normalize();
        let tangent = X.cross(axis);
        // Stagger the transversal bends. The inner blade must already
        // be inboard when it passes beneath the other throttle ball.
        let bend = match channel {
            "throttle_right" => 0.097,
            "throttle_left" => 0.140,
            "mixture_left" | "mixture_right" => 0.077,
            _ => 0.105,
        };
        let lower = pivot + axis * 0.014;
        let elbow = pivot + axis * bend;
        let offset = X * (end.x - pivot.x);
        let raised = elbow + offset + axis * 0.008;
        blade.casting(
            lower.lerp(elbow, 0.5),
            axis * (0.5 * (bend - 0.014) + 0.0015),
            tangent * 0.0058,
            X * 0.0022,
            0.002,
        );
        let transverse = raised - elbow;
        let edge = transverse.cross(tangent).normalize();
        collar.casting(
            elbow.lerp(raised, 0.5),
            transverse * 0.5,
            tangent * 0.0055,
            edge * 0.0026,
            0.002,
        );
        let length = (end - raised).length();
        if throttle {
            blade.casting(
                raised.lerp(end, 0.5),
                axis * (length * 0.5 + 0.001),
                tangent * 0.0055,
                X * 0.003,
                0.002,
            );
            blade.screw(elbow - X * 0.002, -X, 0.0033, 0.89);
            collar.tube(end - axis * (radius + 0.003), end, 0.007, 0.007, 20);
        } else {
            collar.tube(raised - axis * 0.002, end, 0.004, 0.0048, 20);
            blade.revolve(
                end,
                -axis,
                &[[0.007, 0.008], [0.012, 0.008], [0.016, 0.0063]],
                20,
            );
        }
        knob.ellipsoid(end, Vec3::splat(radius), 28, 16);
        let path = format!("/P38g/CockpitInterior/EngineQuadrant/{channel}");
        let material = if throttle { KNOB_IVORY } else { GRIP_BLACK };
        [
            control(&path, CADMIUM, blade, &joint),
            control(&format!("{path}/Knob"), material, knob, &joint),
            control(&format!("{path}/Wear"), WORN_STEEL, collar, &joint),
        ]
    }
}

fn radial(t: f32) -> Vec3 {
    Y * t.sin() + Z * t.cos()
}

fn rib(mesh: &mut MeshBuilder, c: Vec3, r: f32, w: f32, range: f32) {
    let rings = (0..=36)
        .map(|i| {
            let n = radial(range * (i as f32 / 18. - 1.));
            let at = |x: f32, d: f32| c + X * x + n * d;
            vec![
                at(-w, 0.009),
                at(-w, r - 0.0018),
                at(-w + 0.0008, r),
                at(w - 0.0008, r),
                at(w, r - 0.0018),
                at(w, 0.009),
            ]
        })
        .collect::<Vec<_>>();
    mesh.loft(&rings, true, Inside::Axis);
}

fn channels(h: &mut Housing, origin: Vec3, r: f32, range: f32) {
    for i in 0..5 {
        let edge: f32 = if i == 0 {
            -1.
        } else if i == 4 {
            1.
        } else {
            0.
        };
        let w = (WIDTH - SLOT) * 0.5 * (1. - 0.5 * edge.abs());
        let centre = origin - X * (i as f32 * WIDTH - edge * w);
        rib(&mut h.enamel, centre, r, w, range);
        let stripe = centre + X * w * 0.60;
        let arc: Vec<_> = (0..=36)
            .map(|k| stripe + radial(range * (k as f32 / 18. - 1.)) * r)
            .collect();
        h.plated.conduit(&arc, 0.00078, 6);
        for k in [-14, -8, 0, 8, 14] {
            let n = radial(range * k as f32 / 16.);
            let p = centre + n * r;
            h.plated.screw(p, n, 0.0019, k as f32 * 0.162);
        }
    }
    for i in 0..4 {
        let base = slot(origin, i);
        h.rubber
            .tube(base - X * 0.0041, base + X * 0.0041, 0.014, 0.014, 24);
    }
    for end in [-range, range] {
        let n = radial(end);
        let p = origin - X * (2. * WIDTH) + n * (r - 0.005);
        h.shell
            .casting(p, X * 0.043, n * 0.005, X.cross(n) * 0.002, 0.002);
        for x in [-0.037, 0., 0.037] {
            let axis = end.signum() * n.cross(X);
            h.plated
                .screw(p + axis * 0.002 + X * x, axis, 0.003, end * 4.);
        }
    }
}

fn shutter_levers(h: &mut Housing) {
    for (i, tip, angle) in [
        (1, Vec3::new(-0.284, 0.682, 0.269), 0.31),
        (0, Vec3::new(-0.260, 0.642, 0.265), -0.07),
    ] {
        let base = slot(FORE, i);
        let n = radial(angle);
        let bend = base + n * 0.074;
        h.plated.casting(
            base.lerp(bend, 0.5),
            n * 0.037,
            X.cross(n) * 0.005,
            X * 0.0021,
            0.003,
        );
        h.plated.tube(bend, tip, 0.0046, 0.0046, 16);
        h.rubber.ellipsoid(tip, Vec3::splat(0.012), 22, 14);
        h.rubber.tube(
            tip - (tip - bend).normalize() * 0.019,
            tip,
            0.006,
            0.009,
            20,
        );
    }
}

pub(super) fn sectors(h: &mut Housing) {
    channels(h, AFT, AFT_R, 1.012);
    channels(h, FORE, FORE_R, 0.928);
    shutter_levers(h);
}
