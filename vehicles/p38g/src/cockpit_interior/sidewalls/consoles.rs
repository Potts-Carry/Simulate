use super::{Liners, polyline, wall};
use glam::Vec3;

pub(super) fn populate(p: &mut Liners) {
    switch_rail(p);
}

fn switch_rail(p: &mut Liners) {
    for side in [-1.0, 1.0] {
        let mut loom = Vec::new();
        for (y, z) in [
            (0.79, 0.40),
            (0.67, 0.44),
            (0.61, 0.452),
            (0.551, 0.432),
            (0.518, 0.38),
            (0.515, 0.28),
            (0.50, 0.23),
        ] {
            let pt = wall(side, y, z, 0.019);
            loom.push(pt);
            p.metal
                .tube(pt, pt + Vec3::X * (side * 0.018), 0.005, 0.005, 10);
        }
        polyline(&mut p.metal, &loom, 0.004, 12);
    }
}
