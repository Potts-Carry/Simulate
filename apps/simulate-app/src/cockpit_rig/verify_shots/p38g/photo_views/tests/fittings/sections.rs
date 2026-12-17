//! Project triangle edges before cutting both sides of a narrow strip.
//! A centre-line comparison alone would miss changes of gauge.
use super::{DVec2, DVec3};
use sim_p38g::P38MeshPrim;

pub(super) fn edges(part: &P38MeshPrim, project: impl Fn(DVec3) -> DVec2) -> Vec<[DVec2; 2]> {
    let vertices: Vec<_> = part
        .vertices
        .iter()
        .map(|v| {
            let world = part
                .rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)));
            project(world)
        })
        .collect();
    part.indices
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|tri| {
            let [a, b, c] = tri.map(|ix| vertices[ix as usize]);
            [[a, b], [b, c], [c, a]]
        })
        .collect()
}

pub(super) fn across(lines: &[[DVec2; 2]], mark: DVec2, tangent: DVec2) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &[a, b] in lines {
        let u = tangent.dot(a - mark);
        let v = tangent.dot(b - mark);
        if (u < 0.) == (v < 0.) {
            continue;
        }
        let offset = tangent.perp_dot(a.lerp(b, u / (u - v)) - mark);
        if offset.abs() < 10. {
            lo = lo.min(offset);
            hi = hi.max(offset);
        }
    }
    ((lo + hi) * 0.5, hi - lo)
}
