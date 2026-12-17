//! Offset the two faces about the surveyed fabric. The visible
//! edge stays centred on the welt even where it turns up a shoulder.
//! Thickness is an estimate from the scale of the binding.

use super::{Inside, MeshBuilder, Vec3};

const HALF_M: f32 = 0.00038;

fn skins(rows: &[Vec<Vec3>]) -> [Vec<Vec<Vec3>>; 2] {
    let mut front = Vec::with_capacity(rows.len());
    let mut back = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let before = rows.get(i.saturating_sub(1)).unwrap_or(row);
        let after = rows.get(i + 1).unwrap_or(row);
        let mut outside = Vec::with_capacity(row.len());
        let mut inside = Vec::with_capacity(row.len());
        for (j, ((&p, &a), &b)) in row.iter().zip(before).zip(after).enumerate() {
            let left = row.get(j.saturating_sub(1)).copied().unwrap_or(p);
            let right = row.get(j + 1).copied().unwrap_or(p);
            let off = (right - left).cross(b - a).normalize_or(super::rad(p)) * HALF_M;
            outside.push(p + off);
            inside.push(p - off);
        }
        front.push(outside);
        back.push(inside);
    }
    [front, back]
}

pub(super) fn cover(mesh: &mut MeshBuilder, rows: &[Vec<Vec3>]) {
    let [outer, inner] = skins(rows);
    mesh.loft_open(&outer, Inside::Winding);
    mesh.loft_open(&inner, Inside::ReverseWinding);
    if let Some((out, inside)) = outer.first().zip(inner.first()) {
        mesh.loft_open(&[inside.clone(), out.clone()], Inside::Winding);
    }
    if let Some((out, inside)) = outer.last().zip(inner.last()) {
        mesh.loft_open(&[out.clone(), inside.clone()], Inside::Winding);
    }
    let port = |wall: &[Vec<Vec3>]| wall.iter().filter_map(|r| r.first().copied()).collect();
    let starboard = |wall: &[Vec<Vec3>]| wall.iter().filter_map(|r| r.last().copied()).collect();
    mesh.loft_open(&[port(&outer), port(&inner)], Inside::Winding);
    mesh.loft_open(&[starboard(&inner), starboard(&outer)], Inside::Winding);
}
