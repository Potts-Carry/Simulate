//! Positions are fractions along the longitudinal and transverse
//! cloth sections. The panel return and the last eyelets share the
//! triangulated surface, including the slack above the levers.

use super::{MeshBuilder, Vec3, fair_curve};

struct Bed {
    at: Vec3,
    normal: Vec3,
}

fn patch(rows: &[Vec<Vec3>], t: f32, u: f32) -> Option<Bed> {
    let interval = |t: f32, count: usize| {
        let scale = t.clamp(0., 1.) * count.saturating_sub(1) as f32;
        let i = (scale as usize).min(count.saturating_sub(2));
        (i, scale - i as f32)
    };
    let (i, h) = interval(t, rows.len());
    let (j, k) = interval(u, rows.first()?.len());
    let quad = rows.get(i..)?.first_chunk::<2>()?;
    let &[a, b] = quad.first()?.get(j..)?.first_chunk::<2>()?;
    let &[c, d] = quad.last()?.get(j..)?.first_chunk::<2>()?;
    let (dt, du) = if h > k {
        (c - a, d - c)
    } else {
        (d - b, b - a)
    };
    Some(Bed {
        at: a + dt * h + du * k,
        normal: dt.cross(du).try_normalize()?,
    })
}

fn snap(metal: &mut MeshBuilder, seam: &mut MeshBuilder, bed: Bed, turn: f32) {
    let Bed { at, normal: n } = bed;
    seam.revolve(
        at,
        n,
        &[
            [-0.0016, 0.],
            [-0.0014, 0.0075],
            [0.0003, 0.008],
            [0.0011, 0.007],
            [0.0013, 0.0059],
            [0.0012, 0.],
        ],
        24,
    );
    metal.revolve(
        at,
        n,
        &[
            [0.0004, 0.0066],
            [0.0016, 0.0065],
            [0.0022, 0.0056],
            [0.0021, 0.0048],
            [0.001, 0.0046],
            [0.00045, 0.0049],
            [0.0004, 0.0066],
        ],
        28,
    );
    metal.screw(at + n * 0.00115, n, 0.0035, turn);
}

fn bound_edge(
    trim: &mut MeshBuilder,
    rows: &[Vec<Vec3>],
    stations: &[(f32, f32)],
    lift: f32,
    radius: f32,
) {
    let anchors = stations
        .iter()
        .map(|&(t, u)| Vec3::new(t, u, 0.))
        .collect::<Vec<_>>();
    let edge: Vec<_> = fair_curve(&anchors, 9)
        .into_iter()
        .filter_map(|q| patch(rows, q.x, q.y))
        .map(|bed| bed.at + bed.normal * lift)
        .collect();
    trim.conduit(&edge, radius, 16);
}

fn returns(hem: &mut MeshBuilder, seam: &mut MeshBuilder, rows: &[Vec<Vec3>]) {
    let port = [
        (1., 0.),
        (0.9642, 0.0455),
        (0.8984, 0.0876),
        (0.9015, 0.1165),
        (0.9488, 0.1363),
        (0.9781, 0.1535),
        (0.986, 0.1702),
        (0.949, 0.215),
    ];
    bound_edge(hem, rows, &port, 0.0017, 0.0039);
    // Two white ridges against a dark fold in the left-wing view.
    // Their depth and the hidden length at the board are estimates.
    let outer = [
        (0.936, 0.823),
        (0.945, 0.839),
        (0.959, 0.862),
        (0.977, 0.884),
        (0.98, 0.9),
        (0.969, 0.919),
        (0.978, 0.94),
        (0.966, 0.954),
    ];
    let inner = [
        (0.924, 0.829),
        (0.92, 0.85),
        (0.938, 0.875),
        (0.958, 0.888),
        (0.98, 0.9),
    ];
    bound_edge(seam, rows, &outer, 0.00085, 0.00445);
    bound_edge(hem, rows, &outer, 0.0045, 0.00268);
    bound_edge(hem, rows, &inner, 0.00165, 0.00245);
}

// The wing negatives expose four studs on the right and five
// on the left. The two near the crown are obscured.
const MARKS: [(f32, f32); 11] = [
    (0.03269, 0.96367),
    (0.05311, 0.8787),
    (0.06714, 0.7797),
    (0.10048, 0.68365),
    (0.0625, 0.596),
    (0.0625, 0.404),
    (0.05028, 0.34654),
    (0.04715, 0.22909),
    (0.03973, 0.1222),
    (0.37117, 0.04283),
    (0.72532, 0.02687),
];

// Tension around each stud draws a shallow hollow toward the
// support. Keep both edges and the centres of the studs fixed.
pub(super) fn tension(rows: &mut [Vec<Vec3>]) {
    let anchors: Vec<_> = MARKS
        .into_iter()
        .filter_map(|(t, u)| patch(rows, t, u))
        .collect();
    let last = rows.len().saturating_sub(1);
    for (i, row) in rows.iter_mut().enumerate() {
        let n = row.len().saturating_sub(1);
        for (j, point) in row.iter_mut().enumerate() {
            let margin = i.min(last - i).min(j.min(n - j)) as f32;
            if margin <= 0. {
                continue;
            }
            for anchor in &anchors {
                let r = point.distance_squared(anchor.at);
                if r >= 0.0016 {
                    continue;
                }
                let f = r / 0.0003;
                let pull = f * (-f).exp() * (1. - r / 0.0016);
                *point += anchor.normal * pull * 0.0056 * (margin / 3.).min(1.);
            }
        }
    }
}

pub(super) fn set(
    metal: &mut MeshBuilder,
    hem: &mut MeshBuilder,
    seam: &mut MeshBuilder,
    rows: &[Vec<Vec3>],
) {
    returns(hem, seam, rows);
    let bead: Vec<_> = (0..=220)
        .filter_map(|i| patch(rows, 0.029, i as f32 / 220.))
        .map(|bed| bed.at + bed.normal * 0.0003)
        .collect();
    seam.conduit(&bead, 0.00072, 8);
    for (i, (t, u)) in MARKS.into_iter().enumerate() {
        if let Some(bed) = patch(rows, t, u) {
            snap(metal, seam, bed, i as f32 * 2.785);
        }
    }
}
