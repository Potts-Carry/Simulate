//! Faces turn the way their skin does, so none is culled or lit from behind.

use std::collections::BTreeMap;

use glam::Vec3;

use crate::mesh::P38MeshPrim;
use crate::p38g_mesh_prims;

type Edge = [[i32; 3]; 2];

/// Edges that two faces of `prim` run along in the same direction: one of the two is inside out.
fn turned_edges(prim: &P38MeshPrim) -> usize {
    let mut edges: BTreeMap<Edge, (usize, usize)> = BTreeMap::new();
    for tri in prim.indices.as_chunks::<3>().0 {
        let at = tri.map(|i| {
            prim.vertices[i as usize]
                .position
                .map(|v| (v * 2e4).round() as i32)
        });
        if at[0] == at[1] || at[1] == at[2] || at[2] == at[0] {
            continue;
        }
        for (a, b) in [(at[0], at[1]), (at[1], at[2]), (at[2], at[0])] {
            let run = edges.entry([a.min(b), a.max(b)]).or_default();
            if a < b {
                run.0 += 1;
            } else {
                run.1 += 1;
            }
        }
    }
    let turned = |&(up, down): &(usize, usize)| up + down == 2 && up != down;
    edges.into_values().filter(turned).count()
}

/// Area of the faces of `prim` that look away from their own shading normals, square metres.
fn backlit_m2(prim: &P38MeshPrim) -> f32 {
    prim.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|tri| {
            let v = tri.map(|i| prim.vertices[i as usize]);
            let [a, b, c] = v.map(|v| Vec3::from(v.position));
            let normal: Vec3 = v.iter().map(|v| Vec3::from(v.normal)).sum();
            let face = 0.5 * (b - a).cross(c - a);
            (face.dot(normal) < 0.0).then(|| face.length())
        })
        .sum()
}

#[test]
fn no_face_is_turned_against_its_neighbours_or_its_normals() {
    let mut faults = Vec::new();
    for prim in p38g_mesh_prims() {
        let turned = turned_edges(&prim);
        if turned > 2 {
            faults.push(format!("{}: {turned} edges", prim.prim_path));
        }
        let backlit = backlit_m2(&prim);
        if backlit > 0.002 {
            faults.push(format!("{}: {backlit} m2 backlit", prim.prim_path));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
