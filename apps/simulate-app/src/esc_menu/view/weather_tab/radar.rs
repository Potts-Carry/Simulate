//! The storm radars' panels on the weather tab.

use indicate_instrument_scene::HAlign;

use super::{GAP, ROW_H, ROW_PITCH, column_width, stepper};
use crate::esc_menu::Step;
use crate::esc_menu::view::{HubView, Palette, RadarKnob, WidgetId, WidgetStyle};
use crate::flight::StormRadarControls;

/// Height of a panel's title.
const TITLE_H: f32 = 14.0;

pub(super) fn build(view: &mut HubView, controls: &StormRadarControls, [x, y]: [f32; 2]) {
    let StormRadarControls {
        lower_fuselage: scope,
        tail,
    } = controls;
    panel(
        view,
        "LOWER FUSELAGE RADAR",
        (RadarKnob::Transmit, scope.transmitting),
        &[
            (
                RadarKnob::Tilt,
                "TILT",
                format!("{:+.0} DEG", scope.tilt_deg),
            ),
            (
                RadarKnob::Range,
                "RANGE",
                format!("{:.0} NM", scope.range_nm),
            ),
            (RadarKnob::Gain, "GAIN", format!("{:+.0} DB", scope.gain_db)),
        ],
        [x, y],
    );
    panel(
        view,
        "TAIL DOPPLER RADAR",
        (RadarKnob::TailTransmit, tail.transmitting),
        &[
            (
                RadarKnob::TailRange,
                "RANGE",
                format!("{:.0} KM", tail.range_km),
            ),
            (
                RadarKnob::TailWindHeight,
                "WIND AT",
                format!("{:.1} KM", tail.wind_height_km),
            ),
        ],
        [x, y + TITLE_H + 2.0 * ROW_PITCH + 8.0],
    );
}

/// One radar's title, transmit switch and `knobs`, two to a row.
fn panel(
    view: &mut HubView,
    title: &str,
    (switch, transmitting): (RadarKnob, bool),
    knobs: &[(RadarKnob, &str, String)],
    [x, y]: [f32; 2],
) {
    view.text([x, y], 11.0, HAlign::Left, Palette::LABEL, title);
    let width = column_width(2);
    let place = |slot: usize| {
        let left = x + (slot % 2) as f32 * (width + GAP);
        [left, y + TITLE_H + (slot / 2) as f32 * ROW_PITCH]
    };
    let [left, top] = place(0);
    view.widget(
        WidgetId::Radar(switch, Step::Next),
        [left, top, width, ROW_H],
        if transmitting { "TRANSMIT" } else { "STANDBY" },
        WidgetStyle::Chip,
        transmitting,
    );
    for (slot, (knob, label, value)) in (1..).zip(knobs) {
        stepper(view, (place(slot), width), label, value, |step| {
            WidgetId::Radar(*knob, step)
        });
    }
}
