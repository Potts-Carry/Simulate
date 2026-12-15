//! Perforated sheet. Through holes share a rim with each face and a
//! return wall along the thickness. Local negative Y faces the observer.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::mesh::MeshBuilder;

const HOLE_SEGMENTS: usize = 64;

/// Rim of a circular opening, clockwise from twelve o'clock in the pilot view.
fn bore([x, z]: [f32; 2], radius: f32) -> Vec<Vec2> {
    (0..HOLE_SEGMENTS)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / HOLE_SEGMENTS as f32).sin_cos();
            Vec2::new(x + radius * s, z + radius * c)
        })
        .collect()
}

fn side(mesh: &mut MeshBuilder, rim: &[Vec2], depth: f32) {
    let pt = |v: Vec2, y| Vec3::new(v.x, y, v.y);
    for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
        let e = b - a;
        let corners = [pt(a, -depth), pt(b, -depth), pt(b, depth), pt(a, depth)];
        mesh.polygon(&corners, Vec3::new(e.y, 0., -e.x));
    }
}

pub(crate) fn punched_plate(
    outline: &[[f32; 2]],
    half_thickness: f32,
    holes: &[([f32; 2], f32)],
) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Face outward at the perimeter and into the bores at the returns.
    let mut plate: Vec<Vec2> = outline.iter().rev().copied().map(Vec2::from).collect();
    let mut starts = Vec::with_capacity(holes.len());
    side(&mut mesh, &plate, half_thickness);
    for &(centre, radius) in holes {
        let rim = bore(centre, radius);
        side(&mut mesh, &rim, half_thickness);
        starts.push(plate.len());
        plate.extend(rim);
    }
    let mut indices = Vec::new();
    let vertices = plate.iter().map(|p| p.as_dvec2().to_array());
    earcut::Earcut::new().earcut(vertices, &starts, &mut indices);
    for &[i, j, k] in indices.as_chunks::<3>().0 {
        let (Some(a), Some(b), Some(c)) = (plate.get(i), plate.get(j), plate.get(k)) else {
            continue;
        };
        for sign in [-1.0_f32, 1.0] {
            let tri = [a, b, c].map(|p| Vec3::new(p.x, sign * half_thickness, p.y));
            mesh.polygon(&tri, sign * Vec3::Y);
        }
    }
    mesh
}

#[cfg(test)]
pub(crate) fn circle_inside(outline: &[[f32; 2]], centre: [f32; 2], radius: f32) -> bool {
    let point = Vec2::from(centre);
    let mut inside = false;
    for (&a, &b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let (p, q) = (Vec2::from(a), Vec2::from(b));
        let edge = q - p;
        let t = (point - p).dot(edge) / edge.length_squared();
        if point.distance(p + t.clamp(0., 1.) * edge) < radius {
            return false;
        }
        if (p.y > point.y) != (q.y > point.y) && point.x < p.x + (point.y - p.y) * edge.x / edge.y {
            inside = !inside;
        }
    }
    inside
}

impl MeshBuilder {
    /// Bake a rigid mounting frame into the vertices for a part sharing
    /// a moving joint with hardware modelled in aircraft axes.
    pub(crate) fn placed(mut self, centre: Vec3, rotation: glam::Quat) -> Self {
        for vertex in &mut self.vertices {
            vertex.position = (centre + rotation * Vec3::from(vertex.position)).to_array();
            vertex.normal = (rotation * Vec3::from(vertex.normal)).to_array();
        }
        self
    }
}
