//! A-3 position indicator. In the pilot's view the dial radius is 210
//! drawing units, positive right and down. The three wheel apertures
//! share a profile. The instrument pack supplies mask and rotor printing.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{DMat4, Vec2, Vec3};

use super::{BEZEL_PROUD_M, DIAL_BLANK, FACE_RECESS_M, Opening, disc};
use crate::mesh::{
    MeshBuilder, P38ControlJoint, P38MeshPrim, P38MeshVertex, P38PartRole, mat, part,
};

pub(super) const SLOT: &str = "flap_and_gear_position";
const FACE: f32 = BEZEL_PROUD_M - FACE_RECESS_M;
const R: f32 = 210.;
const CARD: f32 = 81.;
const N: Vec3 = Vec3::NEG_Y;

#[derive(Clone, Copy)]
struct Rotor {
    name: &'static str,
    pivot: Vec2,
    direction: f32,
    flap: bool,
}

const fn wheel(name: &'static str, x: f32, y: f32, direction: f32) -> Rotor {
    Rotor {
        name,
        pivot: Vec2::new(x, y),
        direction,
        flap: false,
    }
}

// The displaced nose wheel and the right wheel fold to the left in
// the diagram. The flap index sweeps clockwise through a quarter turn.
const ROTORS: [Rotor; 4] = [
    wheel("Left", -119., -9., 1.),
    wheel("Right", 119., -9., -1.),
    wheel("Nose", 0., -122., -1.),
    Rotor {
        name: "Flap",
        pivot: Vec2::new(0., 110.),
        direction: 1.,
        flap: true,
    },
];

fn point(o: &Opening, p: Vec2) -> Vec3 {
    o.at(FACE) + Vec3::new(p.x, 0., -p.y) * (o.dial_radius() / R)
}

impl Rotor {
    // The narrow ends hide the amber stripe as the wheel symbol
    // closes the wing outline or reaches the bottom stop.
    fn aperture(self) -> Vec<Vec2> {
        let (radius, start, stop) = if self.flap {
            (76., -0.02, 1.65)
        } else {
            (76., 0.215, 1.356)
        };
        let mut path = if self.flap {
            vec![[7., -11.], [74., -2.]]
        } else {
            vec![[6., -8.], [52., -8.], [54., 7.], [74., 11.]]
        };
        for i in 0..=18 {
            let t: f32 = start + (stop - start) * (i as f32 / 18.);
            path.push([radius * t.cos(), radius * t.sin()]);
        }
        if self.flap {
            path.extend([[-10., 75.], [-10., 13.], [7., 11.]]);
        } else {
            path.extend([[11., 74.], [7., 54.], [-10., 53.], [-10., 10.], [6., 8.]]);
        }
        rounded(&path)
            .into_iter()
            .map(|q| self.pivot + Vec2::new(self.direction * q.x, q.y))
            .collect()
    }

    fn card(self, frame: DMat4, o: &Opening) -> P38MeshPrim {
        let centre = point(o, self.pivot) - N * if self.flap { 0.00095 } else { 0.00064 };
        let radius = o.dial_radius() * CARD / R;
        let mut sheet = MeshBuilder::new();
        disc(&mut sheet, centre, radius);
        let design = if self.flap {
            "flap_disc"
        } else if self.direction > 0. {
            "port_wheel_disc"
        } else {
            "wheel_disc"
        };
        let mut prim = part(
            &format!(
                "/P38g/CockpitInterior/InstrumentPanel/Position/{}/{design}/rotor",
                self.name
            ),
            P38PartRole::DisplaySurface,
            DIAL_BLANK,
            frame,
            sheet,
        );
        // At rest the OFF legend is in the aperture. At zero extension
        // the wheel lies along the wing. The texture points to the right.
        let zero = if self.direction > 0. { 0. } else { PI };
        let off = if self.direction > 0. {
            -0.75 * PI
        } else {
            -0.25 * PI
        };
        for v in &mut prim.vertices {
            let d = Vec3::from_array(v.position) - centre;
            let p = Vec2::from_angle(-off).rotate(Vec2::new(d.x, -d.z)) / radius;
            v.uv = (Vec2::splat(0.5) + p * 0.5)
                .clamp(Vec2::ZERO, Vec2::ONE)
                .to_array();
        }
        let span = if self.flap { 40. } else { 1. };
        let gain = self.direction * FRAC_PI_2 / span;
        prim.control_joints.push(P38ControlJoint {
            channel: if self.flap {
                "flap_angle"
            } else {
                "gear_position"
            },
            origin_m: centre.to_array(),
            axis: Vec3::Y.to_array(),
            per_unit: gain,
            rest: (off - zero) / gain,
            slides: false,
        });
        prim
    }
}

fn rounded(path: &[[f32; 2]]) -> Vec<Vec2> {
    let mut rim = Vec::new();
    let closed: Vec<_> = path.iter().cycle().take(path.len() + 2).copied().collect();
    for triple in closed.windows(3) {
        let &[a, b, c] = triple else { continue };
        let [a, b, c] = [a, b, c].map(Vec2::from);
        let arc = |p: Vec2| b + (p - b).clamp_length_max((b.distance(p) * 0.4).min(4.));
        for u in [0., 0.33, 0.67, 1.] {
            rim.push(arc(a).lerp(b, u).lerp(b.lerp(arc(c), u), u));
        }
    }
    rim
}

// The mask replaces the quad so the four printed discs are actually
// visible through the apertures. Preserve the same outer UV corners.
pub(super) fn perforate(face: &mut P38MeshPrim, o: &Opening) {
    let mut border = vec![
        Vec2::new(-R, -R),
        Vec2::new(R, -R),
        Vec2::new(R, R),
        Vec2::new(-R, R),
    ];
    let mut holes = Vec::new();
    for rotor in ROTORS {
        holes.push(border.len() as u32);
        border.extend(rotor.aperture());
    }
    face.vertices = border
        .iter()
        .map(|&p| P38MeshVertex {
            position: point(o, p).to_array(),
            normal: N.to_array(),
            uv: ((Vec2::ONE + p / R) * 0.5).to_array(),
        })
        .collect();
    // In the image basis +v points down, reversing winding.
    face.indices.clear();
    let input = border.into_iter().map(|p| p.as_dvec2().to_array());
    earcut::Earcut::new().earcut(input, &holes, &mut face.indices);
    for tri in face.indices.as_chunks_mut::<3>().0 {
        tri.swap(0, 1);
    }
}

pub(super) fn hardware(frame: DMat4, o: &Opening) -> Vec<P38MeshPrim> {
    let mut parts = Vec::new();
    let mut lips = MeshBuilder::new();
    for rotor in ROTORS {
        let rim = rotor.aperture();
        for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
            let (a, b) = (point(o, a), point(o, b));
            let d = N * 0.00038;
            lips.polygon(&[a, b, b - d, a - d], (b - a).cross(N) * rotor.direction);
        }
        parts.push(rotor.card(frame, o));
    }
    for x in [-130., 130.] {
        for y in [-133., 123.] {
            lips.screw(point(o, Vec2::new(x, y)), N, 0.00162, x * 0.005 + y * 0.027);
        }
    }
    parts.push(part(
        "/P38g/CockpitInterior/InstrumentPanel/Position/Returns",
        P38PartRole::CabinInterior,
        mat([0.045, 0.043, 0.04], 0.54, 0.36),
        frame,
        lips,
    ));
    parts
}
