//! The weather radar's panel on the weather tab.

use indicate_instrument_scene::HAlign;
use sim_radar::RadarControls;

use super::{GAP, ROW_H, ROW_PITCH, column_width, stepper};
use crate::esc_menu::Step;
use crate::esc_menu::view::{HubView, Palette, RadarKnob, WidgetId, WidgetStyle};

pub(super) fn build(view: &mut HubView, controls: &RadarControls, [x, y]: [f32; 2]) {
    view.text(
        [x, y],
        11.0,
        HAlign::Left,
        Palette::LABEL,
        "LOWER FUSELAGE RADAR",
    );
    let width = column_width(2);
    let place = |column: f32, row: f32| {
        let left = x + column * (width + GAP);
        [left, y + 14.0 + row * ROW_PITCH]
    };
    let [left, top] = place(0.0, 0.0);
    view.widget(
        WidgetId::Radar(RadarKnob::Transmit, Step::Next),
        [left, top, width, ROW_H],
        if controls.transmitting {
            "TRANSMIT"
        } else {
            "STANDBY"
        },
        WidgetStyle::Chip,
        controls.transmitting,
    );
    for (knob, label, value, at) in [
        (
            RadarKnob::Tilt,
            "TILT",
            format!("{:+.0} DEG", controls.tilt_deg),
            place(1.0, 0.0),
        ),
        (
            RadarKnob::Range,
            "RANGE",
            format!("{:.0} NM", controls.range_nm),
            place(0.0, 1.0),
        ),
        (
            RadarKnob::Gain,
            "GAIN",
            format!("{:+.0} DB", controls.gain_db),
            place(1.0, 1.0),
        ),
    ] {
        stepper(view, (at, width), label, &value, |step| {
            WidgetId::Radar(knob, step)
        });
    }
}
