//! The sign of the place that the pilot has selected: its own symbol, larger, on a light ground with a black line along
//! its outline and a thin light edge outside of that. The sign is the same on every map, so it always has the inks of a
//! light chart, which stand out on the light ground.

use super::airport::AirportGlyphKind;
use super::waypoint::WaypointSpriteSpec;
use super::{Rgba, SpriteProgram, blend_sdf, navaid::NavaidSpriteSpec, sd_circle};

/// Before the name of a symbol, it asks for the sign of the selected place.
pub(super) const PREFIX: &str = "selected:";

const WHITE: Rgba = Rgba(1.0, 1.0, 1.0, 1.0);
const BLACK: Rgba = Rgba(0.0, 0.0, 0.0, 1.0);

/// The paper that a sign is printed on: how much of red, green and blue it gives back. White paper dazzles on a dark map
/// at night. The paper darkens the inks as well, so they stand out on it as they do on white.
const PAPER: [f32; 3] = [0.84, 0.85, 0.87];

/// How far the light ground, the black line and the light edge reach from the outline of the symbol, in points.
const GROUND: f32 = 1.8;
const LINE: f32 = 4.4;
const EDGE: f32 = 5.6;

/// Farther than any pixel of a sign.
const FAR: f32 = 1e9;

/// The dot of a spot that has no symbol of its own.
pub(super) const SPOT_CANVAS_POINTS: f32 = 16.0;
const SPOT_RADIUS: f32 = 6.0;

pub(super) fn sample_spot(x: f32, y: f32, aa: f32, acc: &mut [f32; 4]) {
    blend_sdf(acc, sd_circle(x, y, SPOT_RADIUS), aa, BLACK);
}

/// How much larger the symbol is in the sign. Small symbols grow more, so that all signs have about the same size.
pub(super) const fn growth(symbol: SpriteProgram) -> f32 {
    match symbol {
        SpriteProgram::Airport(airport) => match airport.kind {
            AirportGlyphKind::OverviewCircle | AirportGlyphKind::OverviewMilitary => 1.5,
            AirportGlyphKind::ExtendedHard => 1.3,
            _ => 1.2,
        },
        SpriteProgram::Navaid(NavaidSpriteSpec::Ndb { .. } | NavaidSpriteSpec::NdbDme { .. }) => {
            1.15
        }
        SpriteProgram::Navaid(_) => 1.3,
        SpriteProgram::Waypoint(waypoint) => match waypoint {
            WaypointSpriteSpec::RnavFlyOverCompulsory | WaypointSpriteSpec::RnavFlyOverOpen => 1.3,
            WaypointSpriteSpec::VfrCheckpointFlag => 1.4,
            WaypointSpriteSpec::PlanetarySite => 1.5,
            WaypointSpriteSpec::ReportingCompulsory | WaypointSpriteSpec::ReportingOpen => 1.6,
            WaypointSpriteSpec::CnfCross => 1.9,
            WaypointSpriteSpec::RnavCompulsory
            | WaypointSpriteSpec::RnavOpen
            | WaypointSpriteSpec::VfrWaypoint => 1.75,
        },
        SpriteProgram::Spot => 1.0,
    }
}

/// The symbol without what stands beside it, such as the star of a beacon, which would spoil the outline.
pub(super) fn body(symbol: SpriteProgram) -> SpriteProgram {
    match symbol {
        SpriteProgram::Airport(mut airport) => {
            airport.has_beacon = false;
            SpriteProgram::Airport(airport)
        }
        other => other,
    }
}

/// The room around the symbol for its outline, in points.
pub(super) const MARGIN: f32 = EDGE + 1.0;

/// Puts the ground and the outline under `ink`, a square picture of the symbol with `side` pixels a side and `scale`
/// pixels in a point. The colours are multiplied by the opacity.
pub(super) fn outline(ink: &mut [[f32; 4]], side: usize, scale: f32) {
    let aa = 0.85 / scale;
    let distances = distances_from(ink, side, scale);
    let outside = outside(&distances, side, GROUND - aa);
    for ((pixel, distance), is_outside) in ink.iter_mut().zip(distances).zip(outside) {
        let distance = if is_outside { distance } else { -EDGE };
        let mut below = [0.0_f32; 4];
        blend_sdf(&mut below, distance - EDGE, aa, WHITE);
        blend_sdf(&mut below, distance - LINE, aa, BLACK);
        blend_sdf(&mut below, distance - GROUND, aa, WHITE);
        let [.., opacity] = *pixel;
        for (channel, below) in pixel.iter_mut().zip(below) {
            *channel += below * (1.0 - opacity);
        }
        for (channel, paper) in pixel.iter_mut().zip(PAPER) {
            *channel *= paper;
        }
    }
}

/// How far each pixel is from the symbol, in points, up to the edge of the sign.
fn distances_from(ink: &[[f32; 4]], side: usize, scale: f32) -> Vec<f32> {
    let reach = (MARGIN * scale).ceil() as usize;
    let seeds: Vec<f32> = ink
        .iter()
        .map(|[.., opacity]| match 0.5 - opacity {
            covered if covered <= 0.0 => 0.0,
            // On the line itself. The missing part of the pixel is a part of the distance.
            missing if missing < 0.5 => missing * missing,
            _ => FAR,
        })
        .collect();
    sweep(&sweep(&seeds, side, reach), side, reach)
        .into_iter()
        .map(|squared| (squared.sqrt() - 0.5) / scale)
        .collect()
}

/// Which pixels can be reached from the corner without coming as close to the symbol as `least`. The others are the
/// symbol, its ground, and what they enclose, also where only a narrow gap leads in.
fn outside(distances: &[f32], side: usize, least: f32) -> Vec<bool> {
    let mut reached = vec![false; distances.len()];
    let mut open = vec![0_usize];
    while let Some(at) = open.pop() {
        let (Some(distance), Some(is_reached)) = (distances.get(at), reached.get_mut(at)) else {
            continue;
        };
        if *is_reached || *distance <= least {
            continue;
        }
        *is_reached = true;
        let column = at % side;
        if column > 0 {
            open.push(at - 1);
        }
        if column + 1 < side {
            open.push(at + 1);
        }
        if at >= side {
            open.push(at - side);
        }
        open.push(at + side);
    }
    reached
}

/// The least of `seeds` plus the squared distance to it, along the rows and as far as `reach`. The result lies on its
/// side: a second sweep covers the columns and puts it upright again.
fn sweep(seeds: &[f32], side: usize, reach: usize) -> Vec<f32> {
    let mut turned = vec![FAR; seeds.len()];
    for (row, seeds) in seeds.chunks_exact(side).enumerate() {
        for column in 0..side {
            let first = column.saturating_sub(reach);
            let least = seeds
                .iter()
                .enumerate()
                .skip(first)
                .take(column + reach + 1 - first)
                .map(|(other, seed)| {
                    let away = other.abs_diff(column) as f32;
                    seed + away * away
                })
                .fold(FAR, f32::min);
            if let Some(slot) = turned.get_mut(column * side + row) {
                *slot = least;
            }
        }
    }
    turned
}
