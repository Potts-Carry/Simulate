//! Perforated sheet. Through holes share a rim with each face and a
//! return wall along the thickness. Local negative Y faces the observer.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::mesh::MeshBuilder;

const HOLE_SEGMENTS: usize = 64;

/// Rim of a circular opening, clockwise from twelve o'clock in the pilot view.
fn bore([x, z]: [f32; 2], radius: f32) -> Vec<Vec2> {
    // Small bores in a row can leave a chain of sub-threshold ears
    // along a tangent. Keep the chord above about half a millimetre.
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
        mesh.polygon(&corners, Vec3::new(e.y, 0., -e.x));
    }
}

fn area2(plate: &[Vec2], face: [usize; 3]) -> f32 {
    let [a, b, c] = face.map(|i| plate.get(i));
    match (a, b, c) {
        (Some(a), Some(b), Some(c)) => (*b - *a).perp_dot(*c - *a),
        _ => 0.,
    }
}

fn rotations([a, b, c]: [usize; 3]) -> [[usize; 3]; 3] {
    [[a, b, c], [b, c, a], [c, a, b]]
}

// An ear tangent to the next hole can be too thin for the 3-D mesh.
// Switch its diagonal only inside a convex pair, leaving all bore edges,
// positions and triangle winding intact.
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

pub(crate) fn punched_plate(
    outline: &[[f32; 2]],
    half_thickness: f32,
    holes: &[([f32; 2], f32)],
) -> MeshBuilder {
    slotted_plate(outline, half_thickness, holes, &[])
}

/// Switch plates have both round bores and rectangular slots. The
/// slot arguments are centre and half extents in the local XZ plane.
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

/// Both the perimeter and the individual apertures run clockwise in XZ.
pub(crate) fn pierced_sheet(
    outline: &[[f32; 2]],
    half_thickness: f32,
    apertures: impl IntoIterator<Item = Vec<Vec2>>,
) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    // Face outward at the perimeter and into the bores at the returns.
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

impl super::P38MeshPrim {
    /// Print on the stock itself. Keep the bored edges and folded sides
    /// within the tile, leaving 1/64 of its width for mip filtering.
    pub(crate) fn printed(mut self, centre: Vec3, right: Vec3, up: Vec3, radius: f32) -> Self {
        for vertex in &mut self.vertices {
            let d = (Vec3::from_array(vertex.position) - centre) * (31. / 64. / radius);
            vertex.uv = [d.dot(right), -d.dot(up)].map(|x| x + 0.5);
        }
        self
    }
}
