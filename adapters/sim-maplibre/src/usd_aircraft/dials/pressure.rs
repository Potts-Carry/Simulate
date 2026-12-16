//! Rotating pressure scale behind a sector cut through the altimeter.
//! The face and ring share a centre and separate texture rectangles.

use super::needle::Solid;
use super::{FaceFrame, linear_rgb};
use crate::usd_aircraft::{PartRole, PartSurface, SurfaceDetail, UsdMeshPart};
use glam::{DMat4, Vec3};
use sim_core::InstrumentNeedles;
use sim_indicate::SlotDial;
use std::f32::consts::PI;

fn radial(a: f32) -> Vec3 {
    if a.abs() > PI - 1e-6 {
        return Vec3::NEG_X;
    }
    Vec3::new(a.cos(), 0., -a.sin())
}

// A real return along each edge of the opening keeps a sliver of
// the moving scale behind the lip in oblique views.
fn sheet(radius: f32, depth: f32, opening: Option<[f32; 3]>) -> Solid {
    let mut solid = Solid::default();
    let y = Vec3::Y * depth;
    let [ri, ro, half] = opening.unwrap_or([0.563, 0.863, 0.]);
    let mut angles: Vec<_> = (-60..=60).map(|j| j as f32 * (PI / 60.)).collect();
    if opening.is_some() {
        angles.extend([-half, half]);
        angles.sort_unstable_by(f32::total_cmp);
    }
    for pair in angles.windows(2) {
        let &[start, end] = pair else {
            continue;
        };
        let a = radial(start) * radius;
        let b = radial(end) * radius;
        let middle = (start + end) * 0.5;
        let n = radial(middle);
        let draw = |mesh: &mut Solid, p, q, u, v| {
            mesh.quad([p, q, u, v], Vec3::NEG_Y);
            mesh.quad([p + y, q + y, u + y, v + y], Vec3::Y);
        };
        let wall = |mesh: &mut Solid, p, q, out| mesh.quad([p, q, q + y, p + y], out);
        if opening.is_some() {
            solid.triangle([Vec3::ZERO, a * ri, b * ri], Vec3::NEG_Y);
            solid.triangle([y, a * ri + y, b * ri + y], Vec3::Y);
            draw(&mut solid, a * ro, b * ro, b, a);
            wall(&mut solid, a, b, n);
        }
        if middle.abs() < half {
            wall(&mut solid, a * ri, b * ri, n);
            wall(&mut solid, a * ro, b * ro, -n);
        } else {
            draw(&mut solid, a * ri, b * ri, b * ro, a * ro);
        }
        if opening.is_none() {
            wall(&mut solid, a * ri, b * ri, -n);
            wall(&mut solid, a * ro, b * ro, n);
        }
    }
    if opening.is_some() {
        for side in [-1., 1.] {
            let ray = radial(side * half);
            let (a, b) = (ray * radius * ri, ray * radius * ro);
            solid.quad([a, b, b + y, a + y], ray.cross(Vec3::Y) * side);
        }
    }
    for v in &mut solid.vertices {
        let p = Vec3::from(v.position) / (2. * radius);
        v.uv = [p.x + 0.5, 0.5 - p.z];
    }
    solid
}

pub(super) fn install(
    face: &mut UsdMeshPart,
    frame: &FaceFrame,
    slot: &SlotDial,
    rect: [f32; 4],
    sector: [f32; 3],
) -> UsdMeshPart {
    let m = frame.m_per_mm;
    let radius = slot.dial.face_radius_mm() * m;
    let mut plate = sheet(radius, 0.24 * m, Some(sector));
    for v in &mut plate.vertices {
        v.position = (frame.centre + Vec3::from(v.position)).to_array();
    }
    face.vertices = plate.vertices;
    face.indices = plate.indices;
    let card = sheet(radius, 0.36 * m, None);
    let centre = frame.centre + Vec3::Y * (0.48 * m);
    UsdMeshPart {
        prim_path: format!("{}/PressureScale", face.prim_path),
        role: PartRole::InstrumentCard,
        material: face.material,
        double_sided: false,
        rest_to_aircraft: face.rest_to_aircraft * DMat4::from_translation(centre.as_dvec3()),
        custom_hinge_axis: None,
        needle_channel: InstrumentNeedles::card_channel(slot.slot, 0),
        control_joints: Vec::new(),
        detail: SurfaceDetail::default(),
        surface: PartSurface::Display {
            uv_rect: rect,
            glow_rgb: slot.dial.glow().map_or([0.; 3], linear_rgb),
        },
        vertices: card.vertices,
        indices: card.indices,
    }
}

// Supporting arms and counterweights stay dark when the paint is
// excited by the cockpit lamps. Give each the same channel as its tip.
pub(super) fn carrier(part: &UsdMeshPart, hand: usize, radius: f32) -> UsdMeshPart {
    let (half, end, tail, weight) = match hand {
        0 => (0.009, 0.584, 0.212, 0.031),
        1 => (0.027, 0.397, 0.27, 0.102),
        _ => (0.024, 0.78, 0.335, 0.047),
    };
    let mut solid = Solid::default();
    let mut plate = |points: &[[f32; 2]]| {
        let boundary: Vec<_> = points
            .iter()
            .map(|&[x, z]| glam::Vec2::new(x, z) * radius)
            .collect();
        solid.prism(&boundary, 0.003 * radius, 0.);
    };
    plate(&[[-half, 0.07], [-half, end], [half, end], [half, 0.07]]);
    plate(&[
        [-half, -0.07],
        [-weight, -tail + 0.019],
        [-weight + 0.017, -tail],
        [weight - 0.017, -tail],
        [weight, -tail + 0.019],
        [half, -0.07],
    ]);
    UsdMeshPart {
        prim_path: format!("{}/Carrier", part.prim_path),
        role: PartRole::InstrumentNeedle,
        material: super::HUB,
        double_sided: false,
        rest_to_aircraft: part.rest_to_aircraft,
        custom_hinge_axis: None,
        needle_channel: part.needle_channel,
        control_joints: Vec::new(),
        detail: SurfaceDetail::default(),
        surface: PartSurface::Material,
        vertices: solid.vertices,
        indices: solid.indices,
    }
}
