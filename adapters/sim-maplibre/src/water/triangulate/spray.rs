//! Sample the marine boundary by arc length, independently of the number
//! of vertices supplied by the map. One immutable stream serves both eyes.

use glam::DVec2;

const MAX_SOURCES: usize = 4096;
const SPACING_M: f64 = 3.0;

pub(super) fn sources(
    edges: &[[[f64; 2]; 2]],
    tile_m: f64,
    project: impl Fn([f64; 2]) -> [f32; 3],
) -> Vec<[f32; 4]> {
    if edges.is_empty() || !tile_m.is_finite() || tile_m <= 0.0 {
        return Vec::new();
    }
    let length = |[a, b]: &[[f64; 2]; 2]| DVec2::from(*a).distance(DVec2::from(*b));
    let total = edges.iter().map(length).sum::<f64>();
    // Spread the budget over the entire coast even on a densely cut tile.
    let spacing = (SPACING_M / tile_m).max(total / MAX_SOURCES as f64);
    let mut remaining = 0.5 * spacing;
    let mut out = Vec::new();
    for &[a, b] in edges {
        let delta = DVec2::from(b) - DVec2::from(a);
        let span = delta.length();
        while remaining < span {
            let point = DVec2::from(a) + delta * (remaining / span);
            remaining += spacing;
            // The distance atlas needs the halo. Only the tile containing
            // the launch point owns the spray, including on an island.
            if (0.0..1.0).contains(&point.x) && (0.0..1.0).contains(&point.y) {
                let [e, n, u] = project(point.to_array());
                // Water lies to the right on both outer rings and holes.
                // Flip map Y to north, then take the right-hand normal.
                out.push([e, n, u, (-delta.x).atan2(-delta.y) as f32]);
                if out.len() == MAX_SOURCES {
                    return out;
                }
            }
        }
        remaining -= span;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local([x, y]: [f64; 2]) -> [f32; 3] {
        [x as f32, -y as f32, 0.0]
    }

    #[test]
    fn ownership_excludes_buffer_and_direction_follows_winding() {
        let [a, b] = [[-0.125, 0.5], [1.125, 0.5]];
        let east = sources(&[[a, b]], 24.0, local);
        let west = sources(&[[b, a]], 24.0, local);
        assert_eq!(east.len(), 8);
        assert_eq!(west.len(), 8);
        for ([x, _, _, dir], [reverse, _, _, back]) in east.iter().zip(west.iter().rev()) {
            assert!((0.0..1.0).contains(x) && x == reverse);
            assert!(dir.sin() < -0.999 && back.sin() > 0.999);
        }
    }

    #[test]
    fn dense_coasts_spread_the_budget_to_the_last_edge() {
        let coast = (0..64)
            .map(|row| {
                let y = f64::from(row) / 64.0;
                [[0.0, y], [1.0, y]]
            })
            .collect::<Vec<_>>();
        let points = sources(&coast, 4900.0, local);
        assert_eq!(points.len(), MAX_SOURCES);
        assert!(
            points
                .first()
                .is_some_and(|[x, y, ..]| *x < 0.01 && *y == 0.0)
        );
        assert!(
            points
                .last()
                .is_some_and(|[x, y, ..]| *x > 0.99 && *y < -0.98)
        );
    }

    #[test]
    fn extra_vertices_do_not_change_density_or_phase() {
        let a = [0.0, 0.5];
        let m = [0.25, 0.5];
        let b = [1.0, 0.5];
        assert_eq!(
            sources(&[[a, b]], 24.0, local),
            sources(&[[a, m], [m, m], [m, b]], 24.0, local)
        );
        assert!(sources(&[], 100.0, local).is_empty());
    }
}
