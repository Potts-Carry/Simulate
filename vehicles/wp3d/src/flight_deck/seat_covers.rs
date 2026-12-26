//! Sewn box covers of the crew seats' backs: a flat rear panel, side panels that splay forward,
//! the draw strap down the middle, and the fleece that shows past the edges (`cockpit_01`).
//!
//! The co-pilot's back was fitted through that photograph's camera (0.2 px): 0.35 m wide at the
//! hem, 0.39 m at the top, 0.56 m tall;
//! the cloth's slack is posed by eye.

use glam::Vec3;

use super::seats::SeatFrame;
use crate::mesh::{Inside, MeshBuilder};
use crate::upholstery::pad;

/// Depth of the back's rear and front faces from its middle, metres.
const HALF_DEPTH_M: f32 = 0.056;
/// How much wider the front of the cover is than its rear panel, each side, metres.
const SPLAY_M: f32 = 0.012;
/// Height of the hem above the foot of the back, metres: the orange shell shows below it.
const HEM_M: f32 = 0.045;
/// Rows of cloth from the hem to the top.
const ROWS: u32 = 36;
/// Points across the rear panel, and across each of the other three.
const REAR_POINTS: u32 = 28;

/// Half-width of the rear panel `t` of the way up from the hem.
fn rear_half_m(t: f32) -> f32 {
    0.177 + 0.016 * t
}

/// Slack of the rear panel at `x` of its half-width and `t` of its height, metres outward.
fn slack_m(x: f32, t: f32, seed: f32) -> f32 {
    let edge = (1.0 - x * x).max(0.0);
    let gather = 1.0 - 0.6 * t;
    // Drawn in along the strap, and puffed beside it where the cover is gathered at the foot.
    let strap = -0.0060 * (-(x / 0.07).powi(2)).exp();
    let beside = 0.0055 * (-((x.abs() - 0.30) / 0.17).powi(2)).exp();
    let drift = 0.0022 * (x * 9.0 + 2.6 * t + seed).sin() + 0.0014 * (t * 13.0 + 3.0 * x).sin();
    // Hem and top seam are drawn taut, a little rounded.
    let taut = (t.min(1.0 - t) / 0.05).clamp(0.0, 1.0);
    ((strap + beside * gather + drift) * taut + 0.003) * edge
}

/// One closed row of the cover, from the inboard rear edge round the front and back again.
fn row(seat: SeatFrame, t: f32, inset: f32, seed: f32) -> Vec<Vec3> {
    let rear = rear_half_m(t) - inset;
    let front = rear + SPLAY_M;
    let middle = seat.foot() + seat.up * (HEM_M + (seat.height - HEM_M) * t);
    let at = |x: f32, depth: f32| middle + Vec3::X * x + seat.fwd * depth;
    let back = inset - HALF_DEPTH_M;
    let mut points: Vec<Vec3> = (0..=REAR_POINTS)
        .map(|i| {
            let x = 2.0 * i as f32 / REAR_POINTS as f32 - 1.0;
            // Rounded where the panels are sewn together.
            let round = 0.007 * ((x.abs() - 0.94) / 0.06).max(0.0).powi(2);
            at(x * rear, back + round - slack_m(x, t, seed))
        })
        .collect();
    let ahead = HALF_DEPTH_M - inset;
    for (k, side) in [(0_u8, 1.0_f32), (1, -1.0)] {
        let run = (1..=6_u8).map(|i| {
            let s = f32::from(i) / 7.0;
            let s = if k == 0 { s } else { 1.0 - s };
            let bulge = 0.004 * (std::f32::consts::PI * s).sin();
            let x = rear + (front - rear) * s + bulge;
            at(side * x, back + 0.007 + (ahead - back - 0.007) * s)
        });
        points.extend(run);
        if k == 0 {
            points.extend((0..=8_u8).map(|i| {
                let x = 1.0 - f32::from(i) / 4.0;
                at(front * x, ahead + 0.003 * (1.0 - x * x))
            }));
        }
    }
    points
}

/// Lofts the cover of the back of `seat`, and lays the fleece over its front.
pub(super) fn build_back(cloth: &mut MeshBuilder, fleece: &mut MeshBuilder, seat: SeatFrame) {
    let seed = seat.srp.x * 7.0;
    let mut rings = vec![row(seat, 0.0, 0.012, seed)];
    rings.extend((0..=ROWS).map(|i| row(seat, 0.004 + 0.976 * i as f32 / ROWS as f32, 0.0, seed)));
    rings.push(row(seat, 0.993, 0.007, seed));
    rings.push(row(seat, 1.0, 0.022, seed));
    let columns = rings.first().map_or(0, Vec::len);
    let first = cloth.vertex_count();
    cloth.loft(&rings, true, Inside::Axis);
    cloth.centre_girth(first, rings.len(), columns.wrapping_add(1));
    let across = Vec3::X * (rear_half_m(0.5) + SPLAY_M + 0.004);
    pad(
        fleece,
        seat.foot() + seat.up * 0.06 + seat.fwd * (HALF_DEPTH_M - 0.002),
        seat.up * (seat.height - 0.055),
        across,
        seat.fwd * 0.018,
        0,
    );
}

/// Flat draw strap down the middle of the rear panel.
pub(super) fn draw_strap(webbing: &mut MeshBuilder, seat: SeatFrame) {
    let rows: Vec<Vec<Vec3>> = (0..=24_u8)
        .map(|i| {
            let t = 0.03 + 0.95 * f32::from(i) / 24.0;
            let c = seat.foot() + seat.up * (seat.height * t) - seat.fwd * (HALF_DEPTH_M - 0.0035);
            let sway = Vec3::X * (0.005 * (t * 5.0 + seat.srp.x).sin());
            [-0.0095_f32, 0.0095]
                .map(|x| c + sway + Vec3::X * x)
                .to_vec()
        })
        .collect();
    webbing.loft_open(&rows, Inside::Point(seat.foot() + seat.fwd * 2.0));
}

/// An armrest folded up beside the back on `side`: the pad, and the plate and bolts it turns on.
pub(super) fn folded_armrest(
    pads: &mut MeshBuilder,
    plates: &mut MeshBuilder,
    bolts: &mut MeshBuilder,
    seat: SeatFrame,
    side: f32,
) {
    let foot = seat.foot() + Vec3::X * (side * 0.226);
    pads.casting(
        foot + seat.up * 0.258 + seat.fwd * 0.012,
        seat.fwd * 0.036,
        seat.up * 0.120,
        Vec3::X * 0.026,
        0.014,
    );
    plates.casting(
        foot - Vec3::X * (side * 0.012) + seat.up * 0.115 + seat.fwd * 0.040,
        seat.fwd * 0.060,
        seat.up * 0.105,
        Vec3::X * 0.007,
        0.030,
    );
    for (up, ahead) in [(0.185_f32, 0.022_f32), (0.120, 0.030)] {
        let at = foot + seat.up * up + seat.fwd * ahead;
        let out = Vec3::X * side;
        bolts.tube(at + out * 0.004, at + out * 0.030, 0.0115, 0.0100, 18);
    }
}
