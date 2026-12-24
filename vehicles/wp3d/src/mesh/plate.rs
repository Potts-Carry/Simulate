//! Perforated sheet for instrument panels, switch boards, and bulkheads.
//! Through holes share a rim with each face and a return wall along the thickness.
//! Local negative Y faces the observer.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::mesh::MeshBuilder;

const HOLE_SEGMENTS: usize = 64;

fn bore([x, z]: [f32; 2], radius: f32) -> Vec<Vec2> {
    let count = if radius < 0.0045 { 32 } else { HOLE_SEGMENTS };
    (0..count)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / count as f32).sin_cos();
            Vec2::new(x + radius * s, z + radius * c)
        })
        .collect()
}

fn side(mesh: &mut MeshBuilder, rim: &[Vec2], depth: f32) {
    let pt = |v: Vec2, y| Vec3::new(v.x, y, v.y);
    for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
        let e = b - a;
        let corners = [pt(a, -depth), pt(b, -depth), pt(b, depth), pt(a, depth)];
        mesh.polygon(&corners, Vec3::new(e.y, 0.0, -e.x));
    }
}

fn area2(plate: &[Vec2], face: [usize; 3]) -> f32 {
    let [a, b, c] = face.map(|i| plate.get(i));
    match (a, b, c) {
        (Some(a), Some(b), Some(c)) => (*b - *a).perp_dot(*c - *a),
        _ => 0.0,
    }
}

fn rotations([a, b, c]: [usize; 3]) -> [[usize; 3]; 3] {
    [[a, b, c], [b, c, a], [c, a, b]]
}

fn triangulate(plate: &[Vec2], starts: &[usize]) -> Vec<[usize; 3]> {
    let mut indices = Vec::new();
    let vertices = plate.iter().map(|p| p.as_dvec2().to_array());
    earcut::Earcut::new().earcut(vertices, starts, &mut indices);
    let mut faces = indices.as_chunks::<3>().0.to_vec();
    let min = super::MIN_NORMAL_SQUARED.sqrt();
    for i in 0..faces.len() {
        let Some((before, after)) = faces.split_at_mut_checked(i) else {
            continue;
        };
        let Some((ear, tail)) = after.split_first_mut() else {
            continue;
        };
        if area2(plate, *ear).abs() >= min {
            continue;
        }
        'edges: for [a, b, c] in rotations(*ear) {
            for other in before.iter_mut().chain(tail.iter_mut()) {
                let Some([_, _, d]) = rotations(*other)
                    .into_iter()
                    .find(|&[x, y, _]| x == c && y == b)
                else {
                    continue;
                };
                let sign = area2(plate, *other).signum();
                let ab = [a, b, d];
                let ac = [a, d, c];
                if sign * area2(plate, ab) >= min && sign * area2(plate, ac) >= min {
                    *ear = ab;
                    *other = ac;
                    break 'edges;
                }
            }
        }
    }
    faces
}

pub(crate) fn slotted_plate(
    outline: &[[f32; 2]],
    half_thickness: f32,
    holes: &[([f32; 2], f32)],
    slots: &[([f32; 2], [f32; 2])],
) -> MeshBuilder {
    let circles = holes.iter().map(|&(c, r)| bore(c, r));
    let slots = slots.iter().map(|&([x, y], [u, v])| {
        [
            [x - u, y + v],
            [x + u, y + v],
            [x + u, y - v],
            [x - u, y - v],
        ]
        .map(Vec2::from)
        .to_vec()
    });
    pierced_sheet(outline, half_thickness, circles.chain(slots))
}

pub(crate) fn pierced_sheet(
    outline: &[[f32; 2]],
    half_thickness: f32,
    apertures: impl IntoIterator<Item = Vec<Vec2>>,
) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let mut plate: Vec<Vec2> = outline.iter().rev().copied().map(Vec2::from).collect();
    let mut starts = Vec::new();
    side(&mut mesh, &plate, half_thickness);
    for rim in apertures {
        side(&mut mesh, &rim, half_thickness);
        starts.push(plate.len());
        plate.extend(rim);
    }
    for [i, j, k] in triangulate(&plate, &starts) {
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

impl MeshBuilder {
    /// Adds every face of `other`.
    pub(crate) fn join(&mut self, other: Self) {
        let base = u32::try_from(self.vertices.len()).unwrap_or(u32::MAX);
        self.vertices.extend(other.vertices);
        self.indices
            .extend(other.indices.into_iter().map(|i| i.saturating_add(base)));
    }

    /// Bakes a rigid mounting transform into the vertices of this builder.
    pub(crate) fn placed(mut self, centre: Vec3, rotation: glam::Quat) -> Self {
        for vertex in &mut self.vertices {
            vertex.position = (centre + rotation * Vec3::from(vertex.position)).to_array();
            vertex.normal = (rotation * Vec3::from(vertex.normal)).to_array();
        }
        self
    }
}
