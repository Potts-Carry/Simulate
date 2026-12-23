//! What one click of a radar's knob does.

use super::StormRadarControls;
use crate::esc_menu::Step;
use crate::esc_menu::view::RadarKnob;

/// Range settings of the scope, nautical miles.
const RANGES_NM: [f64; 5] = [10.0, 20.0, 40.0, 80.0, 160.0];
const TILT_STEP_DEG: f64 = 1.0;
const GAIN_STEP_DB: f64 = 5.0;
/// Range settings of the tail radar's console, km.
const TAIL_RANGES_KM: [f64; 4] = [10.0, 20.0, 40.0, 75.0];
const WIND_HEIGHT_STEP_KM: f64 = 1.0;

/// `controls` with `knob` turned one click.
pub(super) fn turned(
    mut controls: StormRadarControls,
    knob: RadarKnob,
    step: Step,
) -> StormRadarControls {
    let StormRadarControls {
        lower_fuselage: scope,
        tail,
    } = &mut controls;
    let sign = match step {
        Step::Prev => -1.0,
        Step::Next => 1.0,
    };
    match knob {
        RadarKnob::Transmit => scope.transmitting = !scope.transmitting,
        RadarKnob::Tilt => scope.tilt_deg += sign * TILT_STEP_DEG,
        RadarKnob::Range => scope.range_nm = next_of(&RANGES_NM, scope.range_nm, step),
        RadarKnob::Gain => scope.gain_db += sign * GAIN_STEP_DB,
        RadarKnob::TailTransmit => tail.transmitting = !tail.transmitting,
        RadarKnob::TailRange => tail.range_km = next_of(&TAIL_RANGES_KM, tail.range_km, step),
        RadarKnob::TailWindHeight => tail.wind_height_km += sign * WIND_HEIGHT_STEP_KM,
    }
    controls
}

/// The setting next to `now` on a switch with these `stops`, or `now` at its end.
fn next_of(stops: &[f64], now: f64, step: Step) -> f64 {
    let next = match step {
        Step::Prev => stops.iter().rev().find(|stop| **stop < now),
        Step::Next => stops.iter().find(|stop| **stop > now),
    };
    next.copied().unwrap_or(now)
}
