//! The lower transverse channel carries the same strip and bedding
//! across the lightening holes seen on the two wings. Z-4986 shows
//! the perforated bracket through the full width between the uprights.

use super::{MeshBuilder, Vec3, W, X};
use crate::canopy::{INNER_CHANNEL_M, inner_pane};

pub(super) fn bottom(frame: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let [a, b, _, upper] = inner_pane();
    let up = (upper - a).reject_from_normalized(X).normalize();
    let n = up.cross(X);
    let foot = a.midpoint(b);
    let span = X * (W - 0.003);
    let depth = INNER_CHANNEL_M;
    frame.casting(
        foot - up * 0.0006 + n * (0.5 * depth),
        span,
        n * (depth * 0.5 + 0.0015),
        up * 0.001,
        0.0012,
    );
    for (d, length) in [(-0.0008, 0.009), (depth + 0.0008, 0.012)] {
        let p = foot + n * d;
        frame.casting(
            p + up * (length * 0.5),
            span,
            up * (length * 0.5),
            n * 0.001,
            0.002,
        );
        let lip = p + up * length;
        trim.tube(lip - span, lip + span, 0.0014, 0.0014, 12);
    }
}

pub(super) fn fold(frame: &mut MeshBuilder, centre: Vec3, half_depth: f32, height: f32) {
    let w = half_depth;
    let h = height;
    let b = 0.0006;
    let profile = [
        (-w + b, -h),
        (w - b, -h),
        (w, -h + b),
        (w, h - b),
        (w - b, h),
        (-w + b, h),
        (-w, h - b),
        (-w, -h + b),
    ];
    let cuts = [-W, W].map(|x| profile.map(|(y, z)| centre + Vec3::new(x, y, z)).to_vec());
    frame.folded_channel(&cuts);
}

// Position the cross strip against both lower margins in the wing
// negatives. Its section and seating against the glass are inferred.
pub(super) fn rail(frame: &mut MeshBuilder) {
    let [a, b, _, upper] = inner_pane();
    let up = (upper - a).reject_from_normalized(X).normalize();
    let n = up.cross(X);
    let mid = a.midpoint(b);
    let width = |t: f32| 0.155 - (a.x - upper.x).abs() * t / (upper - a).dot(up);
    let shape = [
        (0.060, -0.0018),
        (0.062, -0.0038),
        (0.078, -0.0038),
        (0.080, -0.002),
        (0.080, -0.00015),
        (0.060, -0.00015),
    ];
    let rows = [-1., 1.].map(|side| {
        shape
            .map(|(t, d)| mid + up * t + n * d + side * width(t) * X)
            .to_vec()
    });
    frame.folded_channel(&rows);
}
