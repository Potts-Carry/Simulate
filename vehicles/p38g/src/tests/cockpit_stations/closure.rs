//! Intersect the assembled skin with transverse planes. Sampling only the
//! vertices would miss a gap between a straight guide and a curved pane.

use super::{P38MeshPrim, Vec3, prims};
use std::f32::consts::FRAC_PI_2;

type Interval = (f32, f32);

fn is_skin(part: &P38MeshPrim) -> bool {
    let path = part.prim_path.as_str();
    if let Some(name) = path.strip_prefix("/P38g/Canopy/") {
        return name.starts_with("Glazing/")
            || name.starts_with("Sash")
            || name == "HatchFrames/Retainer"
            || matches!(
                name,
                "HatchFrames"
                    | "InteriorFrames"
                    | "Frames"
                    | "Receivers"
                    | "BowSeals"
                    | "SillSeals"
                    | "Sills"
            );
    }
    matches!(
        path,
        "/P38g/Gondola/UpperOlive" | "/P38g/Gondola/CockpitSillRails"
    )
}

fn intersect([a, b, c]: [Vec3; 3], y: f32) -> Option<Interval> {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for (l, r) in [(a, b), (b, c), (c, a)] {
        if (l.y > y) != (r.y > y) {
            let p = l.lerp(r, (y - l.y) / (r.y - l.y));
            let angle = p.x.atan2(p.z - 0.3263);
            min = min.min(angle);
            max = max.max(angle);
        }
    }
    (min <= max && max - min < std::f32::consts::PI).then_some((min, max))
}

fn sections(assembly: &[P38MeshPrim], first: f32, n: usize) -> Vec<Vec<Interval>> {
    let mut strips = vec![Vec::<Interval>::new(); n];
    for mesh in assembly.iter().filter(|p| is_skin(p)) {
        let points: Vec<Vec3> = mesh
            .vertices
            .iter()
            .map(|v| {
                mesh.rest_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3())
                    .as_vec3()
            })
            .collect();
        for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
            let tri = [a, b, c].map(|k| points[k as usize]);
            let begin = tri.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let end = tri.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let index = |y: f32| ((y - first) * 1000.).floor() as usize;
            let lo = index(begin);
            let hi = index(end).saturating_add(1).min(n);
            if let Some(rows) = strips.get_mut(lo..hi) {
                for (k, row) in rows.iter_mut().enumerate() {
                    if let Some(span) = intersect(tri, first + (lo + k) as f32 / 1000.) {
                        row.push(span);
                    }
                }
            }
        }
    }
    strips
}

#[test]
fn the_shut_roof_and_windows_cover_every_direction_between_the_sills() {
    let start = super::d::fs_to_y(super::d::HATCH_AFT_FRAME_FS_IN) - 0.005;
    let end = super::d::fs_to_y(super::d::WINDSCREEN_TOP_FRAME_FS_IN) + 0.005;
    let n = ((end - start) * 1000.).ceil() as usize;
    let mut slices = sections(&prims(), start, n);
    // 0.1 mrad represents about 60 micrometres at the crown.
    const EPS: f32 = 0.0001;
    for (i, row) in slices.iter_mut().enumerate() {
        row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut bound = -FRAC_PI_2;
        let y = start + i as f32 * 0.001;
        for &(a, b) in row.iter() {
            if a > bound + EPS {
                assert!(
                    bound >= FRAC_PI_2 - EPS,
                    "open at y={y}, angles {bound} to {a}"
                );
                break;
            }
            bound = bound.max(b);
        }
        assert!(
            bound >= FRAC_PI_2 - EPS,
            "open at y={y} from {bound} to sill"
        );
    }
}
