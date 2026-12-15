//! Pilot-facing pressing between the wheel shaft and the top of the
//! starboard upright. In the wing pair the lower lip falls about 52 mm
//! from the wheel axis to the trim dial. The two rounded ends, cover
//! overlap and inset fasteners all follow that same inclined plane.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;

use super::{MeshBuilder, P38ControlJoint, P38MeshPrim, axle, control, hub};
use crate::mesh::{Inside, mat};

const LENGTH: f32 = 0.254;
const DEPTH: f32 = 0.069;

struct Pressing {
    origin: Vec3,
    along: Vec3,
    up: Vec3,
    normal: Vec3,
}

pub(super) fn build(
    pitch: P38ControlJoint,
    alloy: &mut MeshBuilder,
    dark: &mut MeshBuilder,
) -> P38MeshPrim {
    let along = Vec3::new(1., 0., -0.207).normalize();
    let up = Vec3::new(0.207, 0.246, 1.).normalize();
    let plate = Pressing {
        origin: hub() + axle() * 0.059,
        along,
        up,
        normal: along.cross(up),
    };
    let mut skin = MeshBuilder::new();
    plate.case(&mut skin, alloy, dark);
    plate.lid(&mut skin, alloy, dark);
    plate.trim_cover(&mut skin, alloy);
    let finish = mat([0.205, 0.198, 0.181], 0.48, 0.36);
    control(
        "/P38g/CockpitInterior/ControlColumn/Arm",
        finish,
        skin,
        &[pitch],
    )
}

impl Pressing {
    fn at(&self, u: f32, v: f32, d: f32) -> Vec3 {
        self.origin + self.along * u + self.up * v + self.normal * d
    }

    fn perimeter(&self, d: f32, inset: f32) -> Vec<Vec3> {
        let mut points = Vec::with_capacity(74);
        for (x, r, angle) in [(0., 0.051, FRAC_PI_2), (LENGTH, 0.0485, -FRAC_PI_2)] {
            for i in 0..=36 {
                let t = angle + PI * i as f32 / 36.;
                let (s, c) = t.sin_cos();
                points.push(self.at(x + c * (r - inset), s * (r - inset), d));
            }
        }
        points
    }

    fn case(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder, dark: &mut MeshBuilder) {
        let rings = [
            (-DEPTH, 0.005),
            (-DEPTH + 0.0014, 0.0015),
            (-DEPTH + 0.005, 0.),
            (-0.009, 0.),
            (-0.007, 0.0008),
            (-0.006, 0.0008),
            (-0.005, -0.0004),
            (-0.003, -0.0004),
            (-0.001, 0.0004),
            (0., 0.0024),
        ]
        .map(|(depth, inset)| self.perimeter(depth, inset));
        skin.loft(&rings, true, Inside::Axis);
        let mut piping = self.perimeter(-0.0055, 0.00015);
        piping.push(self.at(0., 0.05085, -0.0055));
        alloy.conduit(&piping, 0.00078, 8);
        let n = -axle();
        alloy.revolve(
            self.origin,
            n,
            &[
                [-0.005, 0.035],
                [0., 0.035],
                [0.001, 0.033],
                [0.002, 0.031],
                [0.003, 0.030],
                [0.008, 0.030],
                [0.009, 0.029],
            ],
            60,
        );
        dark.revolve(
            self.origin,
            n,
            &[[0.008, 0.030], [0.016, 0.030], [0.017, 0.028]],
            60,
        );
        for side in [-1., 1.] {
            let mut seal: Vec<_> = (0..=30)
                .map(|i| {
                    let t = FRAC_PI_2 + PI * i as f32 / 30.;
                    self.at(t.cos() * 0.051, t.sin() * 0.051, -0.0355 + side * 0.019)
                })
                .collect();
            if let Some(tip) = seal.last().copied() {
                seal.push(tip + self.along * 0.007);
            }
            dark.conduit(&seal, 0.0012, 10);
        }
    }

    fn lid(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder, dark: &mut MeshBuilder) {
        let a = self.along;
        let f = self.normal;
        let top = self.up;
        let c = self.at(0.146, 0.050, -0.035);
        dark.casting(c, a * 0.055, f * 0.026, top * 0.0016, 0.005);
        for x in [-0.050, 0.050] {
            for y in [-0.021, 0.021] {
                alloy.screw(c + a * x + f * y + top * 0.00155, top, 0.0024, x * 110. + y);
            }
        }
        for x in [0.028, 0.226] {
            let at = self.at(x, 0.051 - x * 0.0098, -0.0345);
            skin.casting(at, a * 0.018, f * 0.033, top * 0.0016, 0.0038);
            for k in [-1., 1.] {
                for y in [-0.021, 0., 0.021] {
                    alloy.screw(
                        at + a * k * 0.006 + f * y + top * 0.00165,
                        top,
                        0.00255,
                        k + y * 41.,
                    );
                }
            }
        }
    }

    fn trim_cover(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder) {
        let a = self.along;
        let b = self.up;
        let n = self.normal;
        let c = self.at(0.222, 0., 0.0019);
        skin.casting(c, a * 0.071, b * 0.045, n * 0.0024, 0.039);
        let at = self.at(0.153, 0., 0.0019);
        skin.tube(at - n * 0.002, at + n * 0.003, 0.006, 0.0059, 28);
        alloy.screw(at + n * 0.003, n, 0.00325, 0.42);
        alloy.revolve(
            self.at(0.198, -0.005, 0.004),
            n,
            &[[0., 0.006], [0.002, 0.006], [0.0022, 0.004], [0.0022, 0.]],
            28,
        );
        alloy.screw(self.at(0.198, -0.005, 0.0062), n, 0.0033, 1.42);
    }
}
