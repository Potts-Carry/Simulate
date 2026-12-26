//! How the vinyl of the cabin lining hangs: swags between fastening points, gathers along a hem,
//! slack ceiling panels, and wrinkled duct covers (`cabin_07`, `cabin_08`,
//! `csl_2004_at_work_looking_forward`).
//!
//! The photographs give the kind of fold and its rough size (3 to 10 in apart, up to about 2 in
//! deep). Where each single fold lies is made up from its bay's number.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::mesh::{Inside, MeshBuilder};

use super::materials::inches;

/// Distance between the fastening points of a shoulder blanket.
const SWAG_IN: f32 = 19.0;
/// Distance between the ties of a duct cover.
const TIE_IN: f32 = 28.5;

/// Settled value in `0..1` for bay `n` of kind `salt`.
fn vary(n: f32, salt: f32) -> f32 {
    ((n * 12.989 + salt * 78.233).sin() * 43.758).rem_euclid(1.0)
}

/// Fold section with a narrow crest and a wide valley, one to each unit of `x`.
fn crest(x: f32) -> f32 {
    (0.5 + 0.5 * (TAU * x).cos()).powi(2)
}

/// Slack of the shoulder blankets, inches inboard of the wall, at height fraction `t`: laced
/// along the ceiling, belling out above the hem, and held back at each frame.
pub(super) fn shoulder_sag_in(fs: f32, t: f32, side: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let along = (fs - 302.0) / SWAG_IN + 0.69 * side;
    let bay = along.floor();
    let x = 2.0 * (along - bay) - 1.0;
    let free = (1.0 - x.abs().powf(2.6)).max(0.0);
    let bell = (PI * t.powf(0.62)).sin().max(0.0);
    let (a, b, c) = (
        vary(bay, side + 1.3),
        vary(bay, side + 4.1),
        vary(bay, side + 7.7),
    );
    // Folds that hang in arcs from one fastening to the next, no two bays alike.
    let arc = t + (0.10 + 0.34 * a) * x * x + 0.16 * (b - 0.5) * x;
    let swags = (0.7 + 0.8 * c) * crest(arc * (2.0 + 1.3 * b) + a);
    // Whole lengths belly between the frames that carry them.
    let long = (fs - 302.0) / 57.0 + 0.23 * side;
    let belly = (PI * long.rem_euclid(1.0)).sin().max(0.0).powf(0.6);
    // Cloth gathered on its lacing.
    let gather = 0.5 + 0.5 * (fs * 1.55 + 1.4 * (fs * 0.21).sin()).sin();
    let laced = 0.40 * (-(1.0 - t) * 6.5).exp() + 0.30 * (-t * 8.0).exp();
    0.5 + bell * (0.9 + 2.3 * belly + free.sqrt() * swags) + gather * laced
}

/// Sag of a ceiling panel below its battens, inches: `bay` runs `0..1` from one batten to the
/// next, `n` numbers the panel, and `bl` is the place across it.
pub(super) fn ceiling_sag_in(n: f32, bay: f32, bl: f32) -> f32 {
    let slack = (4.0 * bay * (1.0 - bay)).max(0.0);
    let skew = (vary(n, 2.0) - 0.5) * 5.0 * (bay - 0.5);
    let folds = crest((bl + skew) / (7.0 + 3.0 * vary(n, 5.0)) + vary(n, 9.0));
    0.30 + (0.75 + 0.45 * vary(n, 3.0)) * slack.powf(0.6) + 0.40 * slack * folds
}

/// Slack of the dado between ledge and deck, inches, at height fraction `rise`.
pub(super) fn dado_slack_in(fs: f32, rise: f32) -> f32 {
    let free = (PI * rise.clamp(0.0, 1.0)).sin().max(0.0);
    let bay = (fs / 26.0).floor();
    let lean = (vary(bay, 6.0) - 0.5) * 0.5;
    let x = (fs / 26.0).rem_euclid(1.0);
    let held = (PI * x).sin().max(0.0).sqrt();
    free * (0.45 + held * (0.35 + 0.55 * crest(3.0 * x + lean * rise + vary(bay, 1.0))))
}

/// Vinyl cover over a duct along `[from, to]` at `[bl, wl]`, `[wide, deep]` in half-section:
/// drawn in at its ties, slack and wrinkled between them.
pub(super) fn duct_cover(
    mesh: &mut MeshBuilder,
    [from, to]: [f32; 2],
    [bl, wl]: [f32; 2],
    [wide, deep]: [f32; 2],
) {
    const ROUND: u32 = 24;
    let bays = ((to - from) / TIE_IN).round().max(1.0);
    let steps = (bays as u32).saturating_mul(10);
    let ring = |i: u32| -> Vec<Vec3> {
        let along = bays * i as f32 / steps as f32;
        let fs = from + (to - from) * i as f32 / steps as f32;
        let bay = along.floor().min(bays - 1.0);
        let x = along - bay;
        let free = (PI * x).sin().max(0.0).powf(0.45);
        let end = (i.min(steps - i) as f32 / 2.0).min(1.0);
        let shrink = (0.90 + 0.10 * free) * (0.72 + 0.28 * end);
        (0..ROUND)
            .map(|k| {
                let turn = TAU * k as f32 / ROUND as f32;
                let (s, c) = turn.sin_cos();
                let round = |v: f32| v.signum() * v.abs().powf(0.62);
                // Gathers at a tie run along the duct; slack folds lie across it, slantwise.
                let gather = 0.16 * (1.0 - free) * (9.0 * turn).cos();
                let slant = 2.4 * x + 0.35 * (turn + TAU * vary(bay, 3.0)).sin();
                let folds = 0.42 * free * (vary(bay, 8.0) + 0.4) * crest(slant + vary(bay, 4.0));
                // The slack collects underneath.
                let droop = 0.55 * free * (0.5 - 0.5 * s);
                let grow = gather + folds * (0.6 - 0.4 * s);
                station_to_m(
                    fs,
                    bl + (wide * shrink + grow) * round(c),
                    wl + (deep * shrink + grow) * round(s) - droop,
                )
            })
            .collect()
    };
    let rings: Vec<Vec<Vec3>> = (0..=steps).map(ring).collect();
    mesh.loft(&rings, true, Inside::Axis);
}

/// Cloth tape tied round a duct at each of its gathers.
pub(super) fn duct_ties(
    mesh: &mut MeshBuilder,
    [from, to]: [f32; 2],
    [bl, wl]: [f32; 2],
    [wide, deep]: [f32; 2],
) {
    let bays = ((to - from) / TIE_IN).round().max(1.0);
    for n in 1..(bays as u32) {
        let fs = from + (to - from) * n as f32 / bays;
        let round = |v: f32| v.signum() * v.abs().powf(0.62);
        let loop_round: Vec<Vec3> = (0..=28_u32)
            .map(|k| {
                let (s, c) = (TAU * k as f32 / 28.0).sin_cos();
                station_to_m(
                    fs,
                    bl + (0.90 * wide + 0.12) * round(c),
                    wl + (0.90 * deep + 0.12) * round(s),
                )
            })
            .collect();
        mesh.conduit(&loop_round, inches(0.16), 5);
    }
}
