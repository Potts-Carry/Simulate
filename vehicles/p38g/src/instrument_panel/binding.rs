//! The corner survey fixes the crown, the two lower steps and the
//! clearance cuts. Keep the straight runs and blend short chords on
//! the pressed curves. The returned strip section is inferred.

use super::{FRONT_Y_M, Opening};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder};
use glam::{Vec2, Vec3};

fn tangent(a: Vec2, b: Vec2, c: Vec2, edge: Vec2) -> Vec2 {
    let prev = (b - a).normalize_or_zero();
    let next = (c - b).normalize_or_zero();
    if prev.dot(next) < 0.775 {
        edge
    } else {
        (prev + next).normalize_or(edge)
    }
}

pub(super) fn contour() -> Vec<[f32; 2]> {
    let points = p38g_cockpit_contract().main_instrument_panel_outline_m;
    let cycle = points
        .iter()
        .copied()
        .map(Vec2::from)
        .cycle()
        .take(points.len() + 3)
        .collect::<Vec<_>>();
    let mut outline = Vec::new();
    for q in cycle.windows(4) {
        let &[a, b, c, d] = q else { continue };
        outline.push(b.to_array());
        let step = c - b;
        let length = step.length();
        if !(0.006..0.044).contains(&length) {
            continue;
        }
        let dir = step.normalize_or_zero();
        let t0 = tangent(a, b, c, dir);
        let t1 = tangent(b, c, d, dir);
        if t0.dot(dir).min(t1.dot(dir)) > 0.9999 {
            continue;
        }
        let u = b + t0 * (length / 3.).min(a.distance(b) * 0.46);
        let v = c - t1 * (length / 3.).min(c.distance(d) * 0.46);
        for f in [1. / 3., 2. / 3.] {
            let bc = u.lerp(v, f);
            let left = b.lerp(u, f).lerp(bc, f);
            let right = bc.lerp(v.lerp(c, f), f);
            outline.push(left.lerp(right, f).to_array());
        }
    }
    outline
}

pub(super) fn bind(mesh: &mut MeshBuilder, openings: &[Opening]) {
    let sections = sections();
    let mut bends = Vec::new();
    for triple in sections.windows(3) {
        let &[a, b, c] = triple else { continue };
        let across = |dir: Vec3| dir.normalize_or(Vec3::X).cross(Vec3::NEG_Y);
        let mid = (across(b - a) + across(c - b)).normalize_or(Vec3::Z);
        let miter = mid / mid.dot(across(b - a)).max(0.69);
        let clearance = edge_width(a, b, c, miter, openings).min(pressed_width(b));
        bends.push((b, miter, clearance));
    }
    let profile = [
        (0., 0.),
        (0.036, 0.195),
        (0.116, 0.322),
        (0.284, 0.398),
        (0.481, 0.415),
        (0.719, 0.386),
        (0.886, 0.315),
        (0.973, 0.181),
        (1., 0.),
    ];
    // Taper into tight corners on both approaches. A single narrow
    // section between full-width chords can turn the return inside out.
    let rows = bends
        .iter()
        .map(|&(point, miter, width)| {
            let local = bends
                .iter()
                .map(|&(other, _, limit)| limit + 0.36 * point.distance(other))
                .fold(width, f32::min);
            profile
                .into_iter()
                .map(|(u, h)| point + (miter * u + Vec3::NEG_Y * h) * local)
                .collect()
        })
        .collect::<Vec<_>>();
    mesh.loft(&rows, false, Inside::Winding);
}

// On the two short steps an offset larger than the bend radius would
// reverse the inner edge. Reserve at least a third of each chord,
// including where both of its ends turn inwards.
fn edge_width(a: Vec3, b: Vec3, c: Vec3, miter: Vec3, openings: &[Opening]) -> f32 {
    let bound = |edge: Vec3| {
        let dot = miter.dot(edge);
        if dot > 0. {
            0.33 * edge.length_squared() / dot
        } else {
            0.0075
        }
    };
    let end = bound(c - b).min(bound(a - b));
    openings
        .iter()
        .map(|o| o.at(0.).distance(b) - o.hole_radius() - super::FLANGE_M)
        .fold(end, f32::min)
        .clamp(0.00085, 0.0075)
}

// The small steps at the lower corners show a narrow edge line.
// Ease the roll out on both straight runs before the stamped step.
fn pressed_width(p: Vec3) -> f32 {
    let across = (p.x.abs() - 0.304) / 0.037;
    let down = (-p.z - 0.160) / 0.032;
    let t = across.min(down).clamp(0., 1.);
    0.0075 - (0.0075 - 0.00132) * t * t * (3. - 2. * t)
}

fn sections() -> Vec<Vec3> {
    let outline = contour();
    let pt = |&[x, z]: &[f32; 2]| Vec3::new(x, FRONT_Y_M, z);
    let edge = outline.iter().map(pt);
    let mut curve = Vec::new();
    for (a, b) in edge.clone().zip(edge.cycle().skip(1)) {
        let spans = (a.distance(b) / 0.0075).ceil() as usize;
        for i in 0..spans {
            curve.push(a.lerp(b, i as f32 / spans as f32));
        }
    }
    curve.extend_from_within(..3.min(curve.len()));
    curve
}
