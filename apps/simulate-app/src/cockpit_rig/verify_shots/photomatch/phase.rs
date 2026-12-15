//! Fit rotation about each shaft only after the exterior camera is fixed.
//! A blade tip is ambiguous by one third of a turn. Hidden discs supply
//! no observations. Blurred tips constrain the centre of the visible arc.

use super::{Match, PinholePose};
use glam::{DVec2, DVec3};

/// Phase in radians about aircraft +Y, left and right as seen from the seat.
pub(super) fn phases(m: &Match) -> [Option<f64>; 2] {
    let [left, right] = &m.photo.blade_tips;
    [
        fit(&m.solved.pose, -1.0, left),
        fit(&m.solved.pose, 1.0, right),
    ]
}

fn fit(camera: &PinholePose, side: f64, tips: &[[f64; 2]]) -> Option<f64> {
    if tips.is_empty() {
        return None;
    }
    // At 0.1 degrees the grid is finer than the width of a tip in the scans.
    (0..1200)
        .map(|k| (f64::from(k) / 10.0).to_radians())
        .map(|a| (a, error(camera, side, tips, a)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(a, _)| a)
}

fn error(camera: &PinholePose, side: f64, tips: &[[f64; 2]], phase: f64) -> f64 {
    let hub = DVec3::new(
        side * f64::from(sim_p38g::BOOM_X),
        f64::from(sim_p38g::PROP_HUB_Y + sim_p38g::PROP_BLADE_OFFSET_M),
        f64::from(sim_p38g::PROP_HUB_Z),
    );
    let ends = [0., 1., 2.].map(|b| {
        let angle = phase + b * std::f64::consts::TAU / 3.0;
        let delta = DVec3::new(angle.cos(), 0., -angle.sin()) * f64::from(sim_p38g::PROP_RADIUS_M);
        camera.project(hub + delta).map(DVec2::from_array)
    });
    tips.iter()
        .map(|&tip| {
            ends.iter()
                .flatten()
                .map(|end| end.distance_squared(DVec2::from_array(tip)))
                .fold(f64::INFINITY, f64::min)
        })
        .sum()
}
