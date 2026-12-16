//! Pilot-facing pressing between the wheel shaft and the top of the
//! starboard upright. In the wing pair the lower lip falls about 52 mm
//! from the wheel axis to the trim dial. The two rounded ends, cover
//! overlap and inset fasteners all follow that same inclined plane.

mod impression;
pub(crate) mod notice;
use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;

use super::{MeshBuilder, P38ControlJoint, P38MeshPrim, axle, control, hub};
use crate::mesh::{Inside, mat};

const LENGTH: f32 = 0.254;
const DEPTH: f32 = 0.087;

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
    let plate = Pressing::frame();
    let mut skin = MeshBuilder::new();
    plate.case(&mut skin, alloy, dark);
    impression::emboss(&plate, &mut skin);
    plate.lid(&mut skin, alloy, dark);
    plate.shoulder(&mut skin, alloy, dark);
    plate.trim_cover(&mut skin, alloy);
    super::pedestal::elbow(&mut skin, alloy, dark);
    let finish = mat([0.205, 0.198, 0.181], 0.48, 0.36);
    control(
        "/P38g/CockpitInterior/ControlColumn/Arm",
        finish,
        skin,
        &[pitch],
    )
}

impl Pressing {
    fn frame() -> Self {
        let along = Vec3::new(1., 0., -0.207).normalize();
        let up = Vec3::new(0.207, 0.246, 1.).normalize();
        Self {
            origin: hub() + axle() * 0.059,
            along,
            up,
            normal: along.cross(up),
        }
    }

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
                [0.009, 0.0267],
                [-0.005, 0.0267],
                [-0.005, 0.035],
            ],
            60,
        );
        dark.revolve(
            self.origin,
            n,
            &[
                [0.008, 0.030],
                [0.016, 0.030],
                [0.017, 0.028],
                [0.017, 0.0267],
                [0.008, 0.0267],
                [0.008, 0.030],
            ],
            60,
        );
    }

    // Z-4986 sees the six screws in the long plate and the separate
    // returns at the ends of the casting. Their axes follow the top
    // surface, pitched with the housing and independent of wheel roll.
    fn lid(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder, dark: &mut MeshBuilder) {
        let a = self.along;
        let f = self.normal;
        let top = (self.up + a * 0.00985).normalize();
        let along = top.cross(f).normalize();
        let c = self.at(0.1815, 0.0492, -0.043);
        dark.casting(c, along * 0.0624, f * 0.0225, top * 0.00158, 0.0049);
        for x in [-0.056, 0., 0.056] {
            for y in [-0.0178, 0.0178] {
                alloy.screw(
                    c + along * x + f * y + top * 0.00158,
                    top,
                    0.00231,
                    x * 55. + y * 89.,
                );
            }
        }
        for offset in [-0.004, 0.004] {
            let p = c + along * offset;
            dark.slab(p + top * 0.0018, along * 0.00045, f * 0.0212, top * 0.00023);
        }
        let p = self.at(0.280, 0.042, -0.044);
        skin.casting(p, along * 0.031, f * 0.042, top * 0.008, 0.0055);
        let mut bolts = Vec::new();
        for d in [-0.026, 0., 0.024] {
            bolts.push(p + along * 0.018 + f * d);
            if d == 0. {
                bolts.push(p + along * 0.006 + f * d);
            }
        }
        for bolt in bolts {
            let centre = bolt + top * 0.008;
            dark.tube(centre, centre + top * 0.00068, 0.0036, 0.0036, 24);
            alloy.screw(centre + top * 0.00068, top, 0.0024, bolt.y * 24.);
        }
    }

    fn shoulder(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder, dark: &mut MeshBuilder) {
        let u = self.along;
        let v = self.up;
        let rings = [
            (-0.095, 0.051),
            (-0.093, 0.054),
            (-0.090, notice::RADIUS),
            (-0.013, notice::RADIUS),
            (-0.011, 0.0542),
            (-0.009, 0.053),
            (-0.0082, 0.050),
        ]
        .map(|(depth, r)| {
            let at = notice::offset(self, depth);
            let mut row: Vec<_> = (0..=40)
                .map(|k| {
                    let a = k as f32 * PI / 40.;
                    at + (v * a.cos() - u * a.sin()) * r
                })
                .collect();
            row.push(at + u * 0.029 - v * r);
            row.push(at + u * 0.033 - v * (r - 0.003));
            row.push(at + u * 0.033 + v * (r - 0.003));
            row.push(at + u * 0.029 + v * r);
            row
        });
        skin.loft(&rings, false, Inside::Winding);
        let [first, .., last] = &rings;
        skin.cast_face(first, notice::offset(self, -0.095), -self.normal);
        skin.cast_face(last, notice::offset(self, -0.0082), self.normal);
        for (x, d) in [
            (0.022, -0.055),
            (0.029, -0.055),
            (0.0255, -0.0695),
            (0.0255, -0.039),
        ] {
            let c = self.at(x, 0.05623, d);
            dark.revolve(
                c,
                v,
                &[
                    [0., 0.004],
                    [0.00055, 0.00375],
                    [0.00055, 0.00275],
                    [-0.00026, 0.0024],
                    [-0.00026, 0.004],
                    [0., 0.004],
                ],
                24,
            );
            alloy.screw(c, v, 0.0025, x * 293.);
        }
        notice::backing(self, dark);
        self.forward_end(skin, alloy);
    }

    // The top curve is foreshortened in the two wing views. Its
    // forward rim is exposed when the wheel comes aft in Z-4986.
    fn forward_end(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder) {
        let shaft = self.at(0.001, 0.003, -0.093);
        let dir = -self.normal;
        skin.revolve(
            shaft,
            dir,
            &[
                [0., 0.],
                [0., 0.038],
                [0.005, 0.0375],
                [0.006, 0.036],
                [0.041, 0.036],
                [0.044, 0.0355],
                [0.047, 0.032],
                [0.050, 0.026],
                [0.051, 0.018],
                [0.051, 0.],
            ],
            56,
        );
        alloy.revolve(
            shaft,
            dir,
            &[
                [0.001, 0.038],
                [0.0018, 0.0395],
                [0.004, 0.0395],
                [0.005, 0.037],
                [0.005, 0.03665],
                [0.001, 0.03665],
                [0.001, 0.038],
            ],
            48,
        );
        alloy.screw(shaft + self.up * 0.036 + dir * 0.025, self.up, 0.0032, 0.96);
    }

    fn trim_cover(&self, skin: &mut MeshBuilder, alloy: &mut MeshBuilder) {
        let a = self.along;
        let b = self.up;
        let n = self.normal;
        let c = self.at(0.222, 0., 0.0019);
        skin.casting(c, a * 0.071, b * 0.045, n * 0.0024, 0.039);
        for (x, y) in [(0.157, -0.0009), (0.2278, -0.04365)] {
            let seat = self.at(x, y, 0.0024);
            skin.revolve(
                seat,
                n,
                &[
                    [-0.003, 0.],
                    [-0.003, 0.0064],
                    [0.0013, 0.0064],
                    [0.0021, 0.0054],
                    [0.0024, 0.0049],
                    [0.0024, 0.],
                ],
                28,
            );
            alloy.screw(seat + n * 0.0024, n, 0.00316, x * 80.);
        }
        alloy.revolve(
            self.at(0.202, -0.0025, 0.004),
            n,
            &[
                [0., 0.],
                [0., 0.006],
                [0.002, 0.006],
                [0.0022, 0.004],
                [0.0022, 0.],
            ],
            28,
        );
        alloy.screw(self.at(0.202, -0.0025, 0.0062), n, 0.0044, 1.42);
    }
}
