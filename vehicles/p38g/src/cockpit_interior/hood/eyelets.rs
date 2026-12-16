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
        ],
        28,
    );
    metal.screw(at + n * 0.00115, n, 0.0035, turn);
}

fn port_return(hem: &mut MeshBuilder, rows: &[Vec<Vec3>]) {
    // The binding hooks up along the board on the port side.
    let stations = [
        (1., 0.),
        (0.954, 0.039),
        (0.918, 0.085),
        (0.919, 0.119),
        (0.945, 0.133),
        (0.978, 0.157),
        (0.983, 0.174),
        (0.944, 0.212),
    ];
    let anchors = stations.map(|(t, u)| Vec3::new(t, u, 0.));
    let edge: Vec<_> = fair_curve(&anchors, 9)
        .into_iter()
        .filter_map(|q| patch(rows, q.x, q.y))
        .map(|bed| bed.at + bed.normal * 0.0017)
        .collect();
    hem.conduit(&edge, 0.0039, 16);
}

// The wing negatives expose four studs on the right and five
// on the left. The two near the crown are obscured.
const MARKS: [(f32, f32); 11] = [
    (0.0268, 0.9635),
    (0.0568, 0.8833),
    (0.0785, 0.7902),
    (0.1222, 0.7042),
    (0.0625, 0.596),
    (0.0625, 0.404),
    (0.0604, 0.3185),
    (0.0596, 0.2155),
    (0.0533, 0.1164),
    (0.3723, 0.0416),
    (0.7266, 0.03),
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
    port_return(hem, rows);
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
