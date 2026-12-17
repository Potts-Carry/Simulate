//! Open lever slots in the two rolled caps. A blade stays parallel to
//! its slot until clear of the lip. The axial offsets of the ball grips
//! are independent of the spacing of the blades.

use super::{
    AFT, AFT_R, CADMIUM, FORE, FORE_R, GRIP_BLACK, Housing, MeshBuilder, P38MeshPrim, Vec3,
    WORN_STEEL, X, Y, Z, control, turn,
};
use crate::mesh::{P38Material, mat};
mod guide;

// The USAAF flight-characteristics film shows the enamel continuing
// from the bent straps onto the balls. Its shade is an estimate.
const THROTTLE_RED: P38Material = mat([0.48, 0.039, 0.019], 0.04, 0.245);
const DARK_STEEL: P38Material = mat([0.040, 0.037, 0.032], 0.68, 0.268);

// The two wider lanes run under the red balls. The outboard pair
// share an axle slightly aft of the centre of curvature of the guides.
const GOVERNOR: Vec3 = Vec3::new(AFT.x, 0.394, AFT.z);
const OFFSETS: [f32; 4] = [0.008, 0.028, 0.0435, 0.059];
const WIDTH: f32 = 0.076;

struct Lever {
    channel: &'static str,
    pivot: Vec3,
    end: Vec3,
    travel: f32,
    radius: f32,
}

fn slot(origin: Vec3, x: f32) -> Vec3 {
    origin - X * x
}

pub(super) fn levers() -> Vec<P38MeshPrim> {
    let mut parts = Vec::new();
    let [a, b, c, d] = OFFSETS;
    for (channel, origin, lane, centre, travel, radius) in [
        (
            "throttle_left",
            AFT,
            b,
            [-0.2925, 0.2666, 0.29765],
            -1.58,
            0.0188,
        ),
        (
            "throttle_right",
            AFT,
            a,
            [-0.2439, 0.26865, 0.29375],
            -1.58,
            0.0188,
        ),
        (
            "propeller_left",
            GOVERNOR,
            d,
            [-0.36525, 0.3004, 0.2914],
            -1.303,
            0.0126,
        ),
        (
            "propeller_right",
            GOVERNOR,
            c,
            [-0.3379, 0.29765, 0.2941],
            -1.303,
            0.0126,
        ),
        (
            "mixture_left",
            FORE,
            d,
            [-0.36335, 0.57843, 0.275025],
            -1.19,
            0.0118,
        ),
        (
            "mixture_right",
            FORE,
            c,
            [-0.33723, 0.60108, 0.25752],
            -1.274,
            0.0118,
        ),
    ] {
        let lever = Lever {
            channel,
            pivot: slot(origin, lane),
            end: Vec3::from(centre),
            travel,
            radius,
        };
        parts.extend(lever.build());
    }
    parts
}

impl Lever {
    fn axis(&self) -> Vec3 {
        (Vec3::new(self.pivot.x, self.end.y, self.end.z) - self.pivot).normalize()
    }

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
        blade.revolve(
            pivot,
            X,
            &[
                [-0.00265, 0.0062],
                [-0.00265, 0.0126],
                [-0.002, 0.014],
                [0.002, 0.014],
                [0.00265, 0.0126],
                [0.00265, 0.0062],
                [-0.00265, 0.0062],
            ],
            40,
        );
        self.shank(&mut blade, &mut collar);
        let (material, strap) = if throttle {
            split_ball(&mut knob, end, radius);
            (THROTTLE_RED, THROTTLE_RED)
        } else {
            if channel.starts_with("mixture") {
                mixture_cap(self, &mut knob, &mut collar);
            } else {
                knob.ellipsoid(end, Vec3::splat(radius), 44, 26);
            }
            (GRIP_BLACK, WORN_STEEL)
        };
        let path = format!("/P38g/CockpitInterior/EngineQuadrant/{channel}");
        let stem = if throttle { CADMIUM } else { DARK_STEEL };
        [
            control(&path, stem, blade, &joint),
            control(&format!("{path}/Knob"), material, knob, &joint),
            control(&format!("{path}/Wear"), strap, collar, &joint),
        ]
    }

    fn shank(&self, blade: &mut MeshBuilder, collar: &mut MeshBuilder) {
        let (channel, pivot, end) = (self.channel, self.pivot, self.end);
        let throttle = channel.starts_with("throttle");
        let axis = self.axis();
        let tangent = X.cross(axis);
        // Stagger the transversal bends. The inner blade must already
        // be inboard when it passes beneath the other throttle ball.
        let (bend, rise) = match channel {
            "throttle_right" => (0.081, 0.063),
            "throttle_left" => (0.102, 0.036),
            "mixture_left" | "mixture_right" => (0.074, 0.008),
            _ => (0.115, 0.008),
        };
        let lower = pivot + axis * 0.014;
        let elbow = pivot + axis * bend;
        let offset = X * (end.x - pivot.x);
        let raised = elbow + offset + axis * rise;
        blade.casting(
            lower.lerp(elbow, 0.5),
            axis * (0.5 * (bend - 0.014) + 0.0015),
            tangent * 0.0058,
            X * 0.0022,
            0.002,
        );
        let transverse = raised - elbow;
        let edge = transverse.cross(tangent).normalize();
        let bend = if channel.starts_with("mixture") {
            &mut *blade
        } else {
            &mut *collar
        };
        bend.casting(
            elbow.lerp(raised, 0.5),
            transverse * 0.5,
            tangent * 0.0055,
            edge * 0.0026,
            0.002,
        );
        let length = (end - raised).length();
        if throttle {
            collar.casting(
                raised.lerp(end, 0.5),
                axis * (length * 0.5 + 0.001),
                tangent * 0.0055,
                X * 0.003,
                0.002,
            );
            blade.screw(elbow - X * 0.002, -X, 0.0033, 0.89);
            throttle_collar(collar, end, axis);
        } else {
            self.spindle(raised, blade, collar);
        }
    }

    fn spindle(&self, raised: Vec3, blade: &mut MeshBuilder, collar: &mut MeshBuilder) {
        let (channel, end, axis) = (self.channel, self.end, self.axis());
        collar.tube(raised - axis * 0.002, end, 0.003, 0.0037, 24);
        if channel.starts_with("mixture") {
            let foot = raised - axis * 0.001;
            blade.tube(foot, end - axis * 0.007, 0.005, 0.00625, 24);
            return;
        }
        blade.revolve(
            end,
            -axis,
            &[
                [0.008, 0.003],
                [0.008, 0.0082],
                [0.012, 0.007],
                [0.014, 0.0055],
                [0.029, 0.0049],
                [0.030, 0.0044],
                [0.030, 0.003],
                [0.008, 0.003],
            ],
            28,
        );
    }
}

fn throttle_collar(collar: &mut MeshBuilder, end: Vec3, axis: Vec3) {
    collar.revolve(
        end,
        -axis,
        &[
            [0.015, 0.0024],
            [0.015, 0.0086],
            [0.0187, 0.0086],
            [0.0202, 0.0078],
            [0.0202, 0.0065],
            [0.024, 0.0065],
            [0.025, 0.0057],
            [0.025, 0.0024],
            [0.015, 0.0024],
        ],
        28,
    );
}

// A shallow parting groove runs around the equator in the F restoration.
// Cut it into the grip to keep the specular break at grazing angles.
fn split_ball(mesh: &mut MeshBuilder, centre: Vec3, r: f32) {
    let mut profile = Vec::new();
    for i in 0..14 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_2 / 14.;
        profile.push([-r * angle.cos(), r * angle.sin()]);
    }
    profile.extend([
        [-0.00054, r],
        [-0.00023, r - 0.00010],
        [-0.00011, r - 0.00027],
    ]);
    let other = profile
        .iter()
        .rev()
        .map(|&[x, y]| [-x, y])
        .collect::<Vec<_>>();
    profile.extend(other);
    mesh.revolve(centre, X, &profile, 48);
}

// The F restoration and the annular highlights in Z-4986 show a stepped
// push button on a canted sleeve. The inclination is a fit to the visible
// rims in the wing view, Z-4986 and T.O. 01-75FB-1 fig. 6.
fn mixture_cap(lever: &Lever, body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let axial = glam::Quat::from_rotation_x(0.211) * lever.axis();
    let (lean, rise) = 0.18_f32.sin_cos();
    let up = axial * rise + X * lean;
    let p = lever.end;
    let rim = lever.radius;
    body.revolve(
        p,
        up,
        &[
            [-0.0102, 0.],
            [-0.0102, 0.0082],
            [-0.0095, 0.0102],
            [-0.0083, rim],
            [-0.0074, rim],
            [-0.0008, rim],
            [0.00015, 0.01145],
            [0.0005, 0.01055],
            [0.00055, 0.0097],
            [0.0033, 0.0097],
            [0.0035, 0.0064],
            [0.0035, 0.00565],
            [0.006, 0.00565],
            [0.0065, 0.0061],
            [0.008, 0.00615],
            [0.00925, 0.00575],
            [0.0098, 0.005],
            [0.0101, 0.0036],
            [0.0102, 0.],
        ],
        40,
    );
    metal.revolve(
        p,
        up,
        &[
            [0.00125, 0.0093],
            [0.00125, 0.0104],
            [0.00172, 0.01085],
            [0.00315, 0.01085],
            [0.0037, 0.01055],
            [0.00415, 0.0099],
            [0.00415, 0.00745],
            [0.00375, 0.0069],
            [0.00325, 0.0069],
            [0.00325, 0.0093],
            [0.00125, 0.0093],
        ],
        36,
    );
}

fn radial(t: f32) -> Vec3 {
    Y * t.sin() + Z * t.cos()
}

fn shutter_levers(h: &mut Housing) {
    let [a, b, _, _] = OFFSETS;
    for (i, tip, angle) in [
        (b, Vec3::new(-0.285, 0.686, 0.266), 0.31),
        (a, Vec3::new(-0.268, 0.650, 0.266), -0.07),
    ] {
        let base = slot(FORE, i);
        let n = radial(angle);
        let bend = base + n * 0.065;
        let step = bend + X * 0.015;
        h.enamel.casting(
            base.lerp(bend, 0.5),
            n * 0.0327,
            X.cross(n) * 0.005,
            X * 0.0021,
            0.003,
        );
        h.enamel.casting(
            (bend + step) * 0.5,
            X * 0.009,
            n.cross(X) * 0.005,
            n * 0.0024,
            0.002,
        );
        h.enamel.tube(step, tip, 0.00355, 0.0046, 24);
        h.rubber.ellipsoid(tip, Vec3::splat(0.012), 22, 14);
        h.rubber.tube(
            tip - (tip - step).normalize() * 0.019,
            tip,
            0.006,
            0.009,
            20,
        );
    }
}

pub(super) fn sectors(h: &mut Housing) {
    guide::channels(h, AFT, AFT_R, 1.045);
    guide::channels(h, FORE, FORE_R, 0.928);
    shutter_levers(h);
}
