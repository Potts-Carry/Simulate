//! Closes hairline cracks between sheets of one skin. Sheets that meet along a curve but divide
//! it at different places part between their vertices, and what lies behind sparkles through.

use std::collections::BTreeMap;

use glam::{IVec3, Vec2, Vec3};

use super::{MeshBuilder, Wp3dMeshVertex};

/// Widest crack closed, metres.
const REACH_M: f32 = 0.012;
/// Vertices closer than this to the end of an edge are taken for that end, metres.
const END_M: f32 = 0.0005;
/// Vertices closer than this are one place of the surface, metres.
const JOINT_M: f32 = 0.0001;
/// Cosine of the sharpest turn between two sheets that is still smooth.
const SMOOTH_COS: f32 = 0.82;

/// Position in steps of 20 micrometres, by which vertices of different sheets are the same.
type Place = [i32; 3];

fn place(vertex: &Wp3dMeshVertex) -> Place {
    (Vec3::from_array(vertex.position) * 5.0e4)
        .round()
        .as_ivec3()
        .to_array()
}

fn edge(a: &Wp3dMeshVertex, b: &Wp3dMeshVertex) -> (Place, Place) {
    let (a, b) = (place(a), place(b));
    if a < b { (a, b) } else { (b, a) }
}

/// The edges only one triangle has, and the vertices they end at.
struct Seams {
    open: BTreeMap<(Place, Place), [Wp3dMeshVertex; 2]>,
    ends: BTreeMap<Place, Wp3dMeshVertex>,
}

impl Seams {
    fn between(sheets: &[&mut MeshBuilder]) -> Self {
        let mut uses: BTreeMap<(Place, Place), (u32, [Wp3dMeshVertex; 2])> = BTreeMap::new();
        for sheet in sheets {
            for triangle in sheet.triangles() {
                let [Some(a), Some(b), Some(c)] = triangle.map(|i| sheet.vertex(i)) else {
                    continue;
                };
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    if place(&p) != place(&q) {
                        let entry = uses.entry(edge(&p, &q)).or_insert((0, [p, q]));
                        entry.0 = entry.0.wrapping_add(1);
                    }
                }
            }
        }
        let open: BTreeMap<_, _> = uses
            .into_iter()
            .filter_map(|(edge, (count, ends))| (count == 1).then_some((edge, ends)))
            .collect();
        let ends = open.values().flatten().map(|v| (place(v), *v)).collect();
        Self { open, ends }
    }

    /// Places of other edges' vertices lying along the open edge from `a` to `b`, in that order,
    /// with normals and surface coordinates between those of the two.
    fn along(&self, a: &Wp3dMeshVertex, b: &Wp3dMeshVertex) -> Vec<Wp3dMeshVertex> {
        if !self.open.contains_key(&edge(a, b)) {
            return Vec::new();
        }
        let start = Vec3::from_array(a.position);
        let span = Vec3::from_array(b.position) - start;
        let length = span.length();
        let mut found: Vec<(f32, Wp3dMeshVertex)> = self
            .ends
            .values()
            .filter_map(|vertex| {
                let from = Vec3::from_array(vertex.position) - start;
                let t = from.dot(span) / (length * length);
                let inside = (END_M..length - END_M).contains(&(t * length));
                let near = from.distance(span * t) < REACH_M;
                let uv = Vec2::from_array(a.uv).lerp(Vec2::from_array(b.uv), t);
                let normal = Vec3::from_array(a.normal).lerp(Vec3::from_array(b.normal), t);
                (inside && near).then_some((
                    t,
                    Wp3dMeshVertex {
                        position: vertex.position,
                        normal: normal.normalize_or(Vec3::Z).to_array(),
                        uv: uv.to_array(),
                    },
                ))
            })
            .collect();
        found.sort_by(|p, q| p.0.total_cmp(&q.0));
        found.into_iter().map(|(_, vertex)| vertex).collect()
    }
}

/// Divides the open edges of `sheets` at each other's vertices, so that the sheets join, and
/// shades them as one surface.
pub(crate) fn stitch(sheets: &mut [&mut MeshBuilder]) {
    let seams = Seams::between(sheets);
    for sheet in &mut *sheets {
        sheet.divide_at(&seams);
    }
    blend_joints(sheets);
}

/// Cell of a grid of `JOINT_M`, and the vertices in it as position and normal.
type Cells = BTreeMap<Place, Vec<[Vec3; 2]>>;

fn cell(position: Vec3) -> IVec3 {
    (position / JOINT_M).floor().as_ivec3()
}

/// Shades sheets as one smooth surface where they meet. Each alone takes the direction of its
/// edge from the one side it has, which shows as a step in the light along the joint.
pub(crate) fn blend_joints(sheets: &mut [&mut MeshBuilder]) {
    let mut cells: Cells = BTreeMap::new();
    for vertex in sheets.iter().flat_map(|sheet| &sheet.vertices) {
        let [position, normal] = [vertex.position, vertex.normal].map(Vec3::from_array);
        let known = cells.entry(cell(position).to_array()).or_default();
        known.push([position, normal]);
    }
    for vertex in sheets.iter_mut().flat_map(|sheet| &mut sheet.vertices) {
        let [position, own] = [vertex.position, vertex.normal].map(Vec3::from_array);
        let mut shared: Vec<Vec3> = Vec::new();
        for i in 0..27 {
            let beside = cell(position) + IVec3::new(i % 3, i / 3 % 3, i / 9) - IVec3::ONE;
            for &[other, normal] in cells.get(&beside.to_array()).into_iter().flatten() {
                let joined = other.distance(position) < JOINT_M && normal.dot(own) > SMOOTH_COS;
                if joined && shared.iter().all(|n| n.dot(normal) < 0.999_99) {
                    shared.push(normal);
                }
            }
        }
        let sum: Vec3 = shared.iter().sum();
        vertex.normal = sum.normalize_or(own).to_array();
    }
}

impl MeshBuilder {
    fn triangles(&self) -> impl Iterator<Item = [u32; 3]> {
        self.indices.as_chunks::<3>().0.iter().copied()
    }

    fn vertex(&self, index: u32) -> Option<Wp3dMeshVertex> {
        self.vertices.get(index as usize).copied()
    }

    fn divide_at(&mut self, seams: &Seams) {
        let mut waiting: Vec<[u32; 3]> = self.triangles().collect();
        waiting.reverse();
        self.indices.clear();
        while let Some(triangle) = waiting.pop() {
            let [a, b, c] = triangle;
            let divided = [[a, b, c], [b, c, a], [c, a, b]]
                .into_iter()
                .find_map(|turned| {
                    let [from, to, _] = turned;
                    let between = seams.along(&self.vertex(from)?, &self.vertex(to)?);
                    (!between.is_empty()).then_some((turned, between))
                });
            let Some(([from, to, apex], between)) = divided else {
                self.indices.extend_from_slice(&triangle);
                continue;
            };
            let mut previous = from;
            for vertex in between {
                let next = u32::try_from(self.vertices.len()).unwrap_or(0);
                self.vertices.push(vertex);
                waiting.push([previous, next, apex]);
                previous = next;
            }
            waiting.push([previous, to, apex]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{x_to_bl, y_to_fs, z_to_wl};
    use crate::mesh::{Inside, Wp3dMeshPrim};

    /// Edges of the skin made of `prims` that still pass a neighbour's vertex by, as station,
    /// buttock line and waterline of one end.
    fn cracks(prims: &[&Wp3dMeshPrim]) -> Vec<[f32; 3]> {
        let mut sheets: Vec<MeshBuilder> = prims
            .iter()
            .map(|prim| MeshBuilder {
                vertices: prim.vertices.clone(),
                indices: prim.indices.clone(),
            })
            .collect();
        let sheets: Vec<&mut MeshBuilder> = sheets.iter_mut().collect();
        let seams = Seams::between(&sheets);
        let edges = seams.open.values();
        edges
            .filter(|[a, b]| !seams.along(a, b).is_empty())
            .map(|[a, _]| {
                let [x, y, z] = a.position;
                [y_to_fs(y), x_to_bl(x), z_to_wl(z)]
            })
            .collect()
    }

    fn arc(points: u32, z: f32) -> Vec<Vec3> {
        (0..=points)
            .map(|i| {
                let (s, c) = (i as f32 / points as f32).sin_cos();
                Vec3::new(c, s, z)
            })
            .collect()
    }

    #[test]
    fn sheets_that_divide_their_common_edge_differently_are_joined() {
        let (mut fine, mut coarse) = (MeshBuilder::new(), MeshBuilder::new());
        fine.loft_open(&[arc(9, 0.0), arc(9, 1.0)], Inside::Winding);
        coarse.loft_open(&[arc(4, -1.0), arc(4, 0.0)], Inside::Winding);
        let edges = |fine: &mut MeshBuilder, coarse: &mut MeshBuilder| {
            let seams = Seams::between(&[fine, coarse]);
            let level = |v: &Wp3dMeshVertex| v.position[2] == 0.0;
            seams.open.values().filter(|v| v.iter().all(level)).count()
        };
        assert_eq!(edges(&mut fine, &mut coarse), 13);
        stitch(&mut [&mut fine, &mut coarse]);
        assert_eq!(edges(&mut fine, &mut coarse), 0);
        // And light falls on both sides of the joint alike, without a saw-tooth.
        let mut normals: BTreeMap<Place, Vec<Vec3>> = BTreeMap::new();
        for vertex in fine.vertices.iter().chain(&coarse.vertices) {
            if vertex.position[2] == 0.0 {
                let normal = Vec3::from_array(vertex.normal);
                normals.entry(place(vertex)).or_default().push(normal);
                let radial = Vec3::from_array(vertex.position).normalize();
                assert!(normal.dot(radial) > 0.995, "{normal} at {radial}");
            }
        }
        for shared in normals.values() {
            assert!(shared.iter().all(|n| n.distance(shared[0]) < 1e-4));
        }
    }

    #[test]
    fn the_aircraft_skins_have_no_cracks() {
        let prims = crate::wp3d_mesh_prims();
        for skin in [
            &[
                "Fuselage/UpperWhite",
                "Fuselage/LowerGrey",
                "Fuselage/NoseAntiGlare",
            ][..],
            &["Wing/UpperSkin"],
            &["Wing/LowerSkin"],
            &["Empennage/HorizontalTail"],
            &["Empennage/VerticalTail", "Empennage/DorsalFin"],
        ] {
            let parts: Vec<&Wp3dMeshPrim> = skin
                .iter()
                .filter_map(|name| {
                    let path = format!("/Wp3d/{name}");
                    prims.iter().find(|prim| prim.prim_path == path)
                })
                .collect();
            assert_eq!(parts.len(), skin.len());
            let mut found = cracks(&parts);
            // The open foot of the fin stands inside the cabin roof.
            found.retain(|&[_, _, wl]| !skin.contains(&"Empennage/DorsalFin") || wl > 207.5);
            assert!(found.is_empty(), "{skin:?} at {found:?}");
        }
    }
}
