//! Free lower edges of the dark hood. The binding dips below the port
//! engine levers and rises above the flap lever on the starboard side.
//! Each is measured in the opposite wing view. The lateral depth,
//! hidden attachment and small folds between the snaps are estimates.

use super::{MeshBuilder, Vec3, fair_curve};

// Millimetres in aircraft axes. The first and last sections share the
// rolled aft edge and the instrument board flange.
const STARBOARD: &[[f32; 3]] = &[
    [390., 332., 312.],
    [413., 364., 306.],
    [415., 397., 301.],
    [415., 428., 297.],
    [417., 460., 301.],
    [417., 492., 295.],
    [415., 524., 292.],
    [412., 561., 301.],
    [413., 586., 298.],
    [409., 606., 297.],
    [400., 615., 300.],
    [390., 623., 305.],
    [379., 627., 315.],
    [365., 631., 329.],
    [355., 638., 345.],
    [341., 641., 364.],
    [330., 644., 368.],
    [329., 664., 350.],
    [326., 680., 336.],
    [331., 703., 317.],
    [342., 743., 295.],
    [367., 781., 298.],
    [380., 813., 307.],
    [373., 845., 306.],
];

const PORT: &[[f32; 3]] = &[
    [390., 332., 312.],
    [412., 364., 299.],
    [415., 396., 291.],
    [413., 428., 277.],
    [413., 464., 258.],
    [410., 484., 249.],
    [411., 502., 256.],
    [417., 520., 277.],
    [415., 535., 291.],
    [418., 552., 289.],
    [418., 566., 287.],
    [418., 603., 282.],
    [418., 621., 287.],
    [416., 648., 299.],
    [413., 664., 297.],
    [412., 692., 291.],
    [410., 724., 292.],
    [405., 740., 296.],
    [401., 757., 293.],
    [397., 770., 294.],
    [393., 796., 298.],
    [385., 808., 304.],
    [376., 834., 311.],
    [375., 845., 309.],
];

pub(super) fn path(right: bool) -> Vec<Vec3> {
    let marks = if right { STARBOARD } else { PORT };
    let sign = if right { 1. } else { -1. };
    let anchors: Vec<_> = marks
        .iter()
        .map(|&p| Vec3::from(p) * Vec3::new(sign, 1., 1.) * 0.001)
        .collect();
    fair_curve(&anchors, 6)
}

fn hem_at(edge: &[Vec3], y: f32) -> Vec3 {
    for pair in edge.windows(2) {
        if let &[a, b] = pair
            && b.y >= y
        {
            let t = ((y - a.y) / (b.y - a.y).max(0.00001)).clamp(0., 1.);
            return a.lerp(b, t);
        }
    }
    edge.last().copied().unwrap_or_default()
}

pub(super) fn adjust(row: &mut [Vec3], edges: &[Vec<Vec3>; 2], t: f32) {
    let Some((&first, &last)) = row.first().zip(row.last()) else {
        return;
    };
    if t <= 0. || t >= 1. {
        return;
    }
    let blend = (t.min(1. - t) * 42.).min(1.);
    for (p, edge) in [first, last].into_iter().zip(edges) {
        let delta = hem_at(edge, p.y) - p;
        for q in row.iter_mut() {
            let along = (q.z - p.z).hypot(q.x - p.x);
            let width = 0.14 + delta.length() * 0.93;
            let fraction = (along / width).min(1.);
            let amount = (1. - fraction * fraction).powi(2);
            let wave = (q.y * 95. + along * 32.).sin() + 0.55 * (q.y * 184. - along * 73.).sin();
            let depth = wave * (along * 39.).sin() * 0.002 * amount;
            if amount > 0. {
                let offset = delta * amount + super::rad(*q) * depth;
                let mut fit = *q + offset * blend;
                // Leave space for the bow foot and the flange of the
                // transverse rib under the cover at FS 115.
                let bow = ((0.057 - (fit.y - 0.348).abs()) / 0.037).clamp(0., 1.);
                let rib = ((0.069 - (fit.y - 0.628).abs()) / 0.047).clamp(0., 1.);
                let toe = ((fit.x.abs() - 0.372) / 0.041).clamp(0., 1.);
                let relief = if p.x < 0. { 0.031 } else { 0.018 };
                let tuck = toe * (bow * 0.015 + rib * relief) * blend;
                fit.x -= p.x.signum() * tuck;
                fit.z += tuck * 0.67;
                *q = crate::canopy_frames::under_bead(fit);
            }
        }
    }
}

pub(super) fn binding(hem: &mut MeshBuilder, seam: &mut MeshBuilder, rows: &[Vec<Vec3>]) {
    for side in [-1., 1.] {
        let edge: Vec<_> = rows
            .iter()
            .filter_map(|r| if side < 0. { r.first() } else { r.last() })
            .copied()
            .collect();
        let pipe: Vec<_> = edge.iter().map(|&p| p - side * Vec3::X * 0.0017).collect();
        hem.conduit(&pipe, 0.00365, 16);
        let ridge: Vec<_> = pipe.iter().map(|p| *p + Vec3::Z * 0.0047).collect();
        seam.conduit(&ridge, 0.00135, 12);
    }
}
