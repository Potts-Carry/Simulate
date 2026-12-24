//! Fixed wing skin outboard of the gondola, cut out for the flaps and ailerons.

use std::f32::consts::PI;

use glam::Vec3;

use super::{AILERON, INNER, OUTER, hinge};
use crate::airframe::WING_GONDOLA_X;
use crate::mesh::{Inside, MeshBuilder};
use crate::stations::{BOOM_X, SEMI_SPAN, wing_surface_point};

/// Chordwise divisions of the skin aft of the hinge line, where the wing is not cut out.
const AFT_STEPS: usize = 8;

/// Chord fractions at span station `x`: `us` as far as the hinge line of the flap or aileron
/// there and, unless the panel is cut out, on to the trailing edge. Panels side by side so meet
/// point to point, and no light shows between them.
pub(crate) fn chord_us(x: f32, us: &[f32], cut_out: bool) -> Vec<f32> {
    let hinge_u = hinge(x, x.abs() >= AILERON.0);
    let mut chord: Vec<f32> = us.iter().map(|u| u * hinge_u).collect();
    if !cut_out {
        chord.extend((1..=AFT_STEPS).map(|i| {
            let t = 0.5 * (1.0 - (PI * i as f32 / AFT_STEPS as f32).cos());
            hinge_u + (1.0 - hinge_u) * t
        }));
    }
    chord
}

pub(crate) fn wing_panel(
    mesh: &mut MeshBuilder,
    upper: bool,
    side: f32,
    us: &[f32],
    inside: Inside,
) {
    let bands: &[(&[f32], bool)] = &[
        (&[WING_GONDOLA_X, INNER.0], false),
        (&[INNER.0, 1.35, INNER.1], true),
        (&[INNER.1, BOOM_X, OUTER.0], false),
        (&[OUTER.0, 3.55, OUTER.1], true),
        (&[OUTER.1, AILERON.0], false),
        (&[AILERON.0, 4.80, 6.20, AILERON.1], true),
        (
            &[AILERON.1, 7.50, 7.62, 7.72, 7.80, 7.86, 7.90, SEMI_SPAN],
            false,
        ),
    ];
    for &(xs, cut_out) in bands {
        let rows: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|x| {
                let x = x * side;
                let chord = chord_us(x, us, cut_out).into_iter();
                chord.map(|u| wing_surface_point(x, u, upper)).collect()
            })
            .collect();
        mesh.loft_open(&rows, inside);
        if upper && cut_out {
            close_cut_out(mesh, xs, side, us);
        }
    }
}

/// Closes the wing where a flap or an aileron is cut out: along the hinge line and at both ends.
fn close_cut_out(mesh: &mut MeshBuilder, xs: &[f32], side: f32, us: &[f32]) {
    let pair = |x: f32, u: f32| {
        [true, false]
            .map(|top| wing_surface_point(x, u, top))
            .to_vec()
    };
    let rear: Vec<Vec<Vec3>> = xs
        .iter()
        .map(|x| {
            let x = x * side;
            pair(x, hinge(x, x.abs() >= AILERON.0))
        })
        .collect();
    mesh.loft_open(&rear, Inside::Point(Vec3::Y * 10.0));
    for (x, sign) in [(xs.first(), side), (xs.last(), -side)] {
        if let Some(x) = x {
            let x = x * side;
            let aft = us.len().saturating_sub(1);
            let chord = chord_us(x, us, false).into_iter().skip(aft);
            let rib: Vec<Vec<Vec3>> = chord.map(|u| pair(x, u)).collect();
            mesh.loft_open(&rib, Inside::Point(Vec3::X * (x - sign)));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn panels_beside_a_cut_out_meet_point_to_point() {
        let prims = crate::p38g_mesh_prims();
        let place = |v: [f32; 3]| v.map(|c| (c * 5.0e4).round() as i32);
        let ends = [INNER.0, INNER.1, OUTER.0, OUTER.1, AILERON.0, AILERON.1];
        let at_an_end = |v: [f32; 3]| ends.iter().any(|x| (v[0].abs() - x).abs() < 1e-5);
        // Both skins together, for the ribs of the upper one end on the lower one.
        let mut joints: BTreeMap<_, u32> = BTreeMap::new();
        for skin in prims
            .iter()
            .filter(|p| ["/P38g/Wing/UpperOlive", "/P38g/Wing/LowerGray"].contains(&&*p.prim_path))
        {
            for tri in skin.indices.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|i| skin.vertices[i as usize].position);
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    let along = at_an_end(p) && at_an_end(q);
                    let (p, q) = (place(p), place(q));
                    if along && p[0] == q[0] && p != q {
                        let faces = joints.entry([p.min(q), p.max(q)]).or_default();
                        *faces = faces.wrapping_add(1);
                    }
                }
            }
        }
        assert!(joints.len() > 800, "{} joints", joints.len());
        let open = joints.values().filter(|&&faces| faces < 2).count();
        assert_eq!(open, 0, "of {} joints", joints.len());
    }
}
