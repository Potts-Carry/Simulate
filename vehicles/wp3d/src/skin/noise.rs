//! Deterministic 3D value noise and smooth interpolation helpers for `Wp3dSkin`.

use glam::Vec3;

fn hash(i: [i32; 3]) -> f32 {
    let [ix, iy, iz] = i;
    let mut h = (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iy as u32).wrapping_mul(0xd816_3841)
        ^ (iz as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Smooth deterministic value noise in `[0, 1]` with unit cell size.
pub(crate) fn value(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let [bx, by, bz] = [i.x as i32, i.y as i32, i.z as i32];
    let corner = |dx: i32, dy: i32, dz: i32| {
        hash([
            bx.wrapping_add(dx),
            by.wrapping_add(dy),
            bz.wrapping_add(dz),
        ])
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), u.x);
    let x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), u.x);
    let x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), u.x);
    let x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), u.x);
    lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z)
}

/// Three-octave fractal value noise at `scale` features per metre, in `[0, 1]`.
pub(crate) fn fractal(p: Vec3, scale: f32) -> f32 {
    (value(p * scale) * 0.55
        + value(p * scale * 2.3 + Vec3::splat(17.0)) * 0.30
        + value(p * scale * 5.9 + Vec3::splat(41.0)) * 0.15)
        .clamp(0.0, 1.0)
}

/// Cubic Hermite step from `edge0` to `edge1` (works in either order).
pub(crate) fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-9 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth curve through `knots`, a cubic with no flat spots at the knots, and its slope.
pub(crate) fn fair_knots(knots: &[(f32, f32)], x: f32) -> (f32, f32) {
    let at = |i: usize| knots.get(i.min(knots.len().saturating_sub(1))).copied();
    let k = knots
        .windows(2)
        .position(|pair| pair.last().is_some_and(|b| x <= b.0))
        .unwrap_or(knots.len().saturating_sub(2));
    let (Some(a), Some(b), Some(before), Some(after)) = (
        at(k),
        at(k.wrapping_add(1)),
        at(k.saturating_sub(1)),
        at(k.wrapping_add(2)),
    ) else {
        return (0.0, 0.0);
    };
    let span = (b.0 - a.0).max(1e-4);
    let t = ((x - a.0) / span).clamp(0.0, 1.0);
    let slope = |p: (f32, f32), q: (f32, f32)| (q.1 - p.1) / (q.0 - p.0).max(1e-4);
    let (m0, m1) = (slope(before, b) * span, slope(a, after) * span);
    let (t2, t3) = (t * t, t * t * t);
    let y = a.1 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + m0 * (t3 - 2.0 * t2 + t)
        + b.1 * (3.0 * t2 - 2.0 * t3)
        + m1 * (t3 - t2);
    let dy = (a.1 - b.1) * (6.0 * t2 - 6.0 * t)
        + m0 * (3.0 * t2 - 4.0 * t + 1.0)
        + m1 * (3.0 * t2 - 2.0 * t);
    (y, dy / span)
}

/// Piecewise smooth Hermite interpolation through sorted `(x, y)` knots.
pub(crate) fn interp_knots(knots: &[(f32, f32)], x: f32) -> f32 {
    let Some(&first) = knots.first() else {
        return 0.0;
    };
    if x <= first.0 {
        return first.1;
    }
    for pair in knots.windows(2) {
        if let &[(x0, y0), (x1, y1)] = pair
            && x <= x1
        {
            let t = ((x - x0) / (x1 - x0).max(1e-4)).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            return y0 + (y1 - y0) * s;
        }
    }
    knots.last().map_or(first.1, |&(_, y)| y)
}
