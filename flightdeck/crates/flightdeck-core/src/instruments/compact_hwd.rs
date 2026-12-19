//! Centered, high-legibility off-axis compact HWD glance strip (`HMD_FRAME` `1200 x 600`).
//!
//! Keeps the central side-window view unobstructed for outside traffic while placing large
//! crisp numeric readouts (`IAS`, `ALT`, `HDG`, `BANK`, `VS`) along the lower band and a
//! clear vector `NOSE` return arrow at top-center. Uses only `PANEL_GLYPHS`-verified ASCII
//! characters (`A-Z`, `0-9`, `' '`, `'-'`, `'.'`, `'/'`, `'°'`).

use indicate_instrument_scene::{Anchor, LayerId, PaintMode, Rgba8, SceneError, SceneWriter};
use indicate_instrument_state::{PanelData, Sig, SignalStatus};

const FRAME_CENTER_X: f32 = 600.0;
const BAR_LEFT: f32 = 90.0;
const BAR_RIGHT: f32 = 1110.0;
const BAR_TOP: f32 = 424.0;
const BAR_BOTTOM: f32 = 548.0;
const LABEL_Y: f32 = 456.0;
const VALUE_Y: f32 = 506.0;
const NOSE_CUE_Y: f32 = 118.0;

const HUD_GREEN: Rgba8 = Rgba8::rgba(90, 255, 130, 255);
const HUD_DIM: Rgba8 = Rgba8::rgba(90, 255, 130, 140);
const HUD_AMBER: Rgba8 = Rgba8::rgba(255, 196, 61, 255);
const BAR_BG: Rgba8 = Rgba8::rgba(6, 16, 26, 190);

fn live(sig: Sig<f32>) -> bool {
    sig.status == SignalStatus::Valid && sig.value.is_finite() && sig.value.abs() < 1_000_000.0
}

fn map_err(err: SceneError) -> String {
    format!("{err:?}")
}

/// Draws the centered off-axis compact glance strip into `writer`.
pub(super) fn draw_compact_hwd(
    data: &PanelData,
    yaw_rad: f32,
    writer: &mut SceneWriter<'_>,
) -> Result<(), String> {
    writer.begin_layer(LayerId::Background).map_err(map_err)?;
    if yaw_rad.is_finite() && yaw_rad.abs() > 0.05 {
        draw_nose_return_arrow(writer, yaw_rad)?;
    }
    writer.fill_color(BAR_BG).map_err(map_err)?;
    writer
        .rect(
            PaintMode::Fill,
            BAR_LEFT,
            BAR_TOP,
            BAR_RIGHT - BAR_LEFT,
            BAR_BOTTOM - BAR_TOP,
        )
        .map_err(map_err)?;
    writer.stroke(HUD_GREEN, 2.2).map_err(map_err)?;
    writer
        .rect(
            PaintMode::Stroke,
            BAR_LEFT,
            BAR_TOP,
            BAR_RIGHT - BAR_LEFT,
            BAR_BOTTOM - BAR_TOP,
        )
        .map_err(map_err)?;
    writer.stroke(HUD_DIM, 1.4).map_err(map_err)?;
    for x in [294.0_f32, 498.0, 702.0, 906.0] {
        writer
            .line(x, BAR_TOP + 12.0, x, BAR_BOTTOM - 12.0)
            .map_err(map_err)?;
    }
    writer.end_layer(LayerId::Background).map_err(map_err)?;

    writer.begin_layer(LayerId::Tapes).map_err(map_err)?;
    draw_readouts(data, writer)?;
    writer.end_layer(LayerId::Tapes).map_err(map_err)?;

    if data.presentation.unusual {
        writer.begin_layer(LayerId::Annunciation).map_err(map_err)?;
        writer.fill_color(HUD_AMBER).map_err(map_err)?;
        writer
            .text(
                FRAME_CENTER_X,
                BAR_TOP - 28.0,
                26.0,
                Anchor::CENTER,
                "UNUSUAL ATTITUDE",
            )
            .map_err(map_err)?;
        writer.end_layer(LayerId::Annunciation).map_err(map_err)?;
    }
    Ok(())
}

fn draw_readouts(data: &PanelData, writer: &mut SceneWriter<'_>) -> Result<(), String> {
    let ias_text = if live(data.ias_kt) {
        format!("{:.0}", data.ias_kt.value.max(0.0))
    } else {
        "---".to_owned()
    };
    draw_cell(writer, 192.0, "IAS KT", &ias_text, HUD_GREEN)?;

    let alt_label = format!("{} FT", data.altitude.class.label());
    let alt_text = if live(data.altitude.value_ft) {
        format!("{:.0}", data.altitude.value_ft.value)
    } else {
        "----".to_owned()
    };
    draw_cell(writer, 396.0, &alt_label, &alt_text, HUD_GREEN)?;

    let hdg_text = if live(data.heading.value_rad) {
        let deg = ((data.heading.value_rad.value.to_degrees() % 360.0) + 360.0) % 360.0;
        let rounded = (deg.round() as i32).rem_euclid(360);
        format!("{rounded:03}°")
    } else {
        "---".to_owned()
    };
    draw_cell(writer, 600.0, "HDG", &hdg_text, HUD_GREEN)?;

    let (bank_text, bank_color) = if live(data.roll_rad) {
        let deg = data.roll_rad.value.to_degrees();
        let mag = deg.abs().round() as i32;
        let color = if mag > 35 { HUD_AMBER } else { HUD_GREEN };
        let text = if mag == 0 {
            "0°".to_owned()
        } else if deg < 0.0 {
            format!("L {mag}°")
        } else {
            format!("R {mag}°")
        };
        (text, color)
    } else {
        ("---".to_owned(), HUD_DIM)
    };
    draw_cell(writer, 804.0, "BANK", &bank_text, bank_color)?;

    let vs_text = if live(data.vsi_fpm) {
        format!("{:.0}", data.vsi_fpm.value)
    } else {
        "---".to_owned()
    };
    draw_cell(writer, 1008.0, "VS FPM", &vs_text, HUD_GREEN)?;
    Ok(())
}

fn draw_cell(
    writer: &mut SceneWriter<'_>,
    cx: f32,
    label: &str,
    value: &str,
    value_color: Rgba8,
) -> Result<(), String> {
    writer.fill_color(HUD_DIM).map_err(map_err)?;
    writer
        .text(cx, LABEL_Y, 19.0, Anchor::CENTER, label)
        .map_err(map_err)?;
    writer.fill_color(value_color).map_err(map_err)?;
    writer
        .text(cx, VALUE_Y, 42.0, Anchor::CENTER, value)
        .map_err(map_err)?;
    Ok(())
}

fn draw_nose_return_arrow(writer: &mut SceneWriter<'_>, yaw_rad: f32) -> Result<(), String> {
    let dir = if yaw_rad > 0.0 { -1.0_f32 } else { 1.0_f32 };
    let tip_x = FRAME_CENTER_X + dir * 138.0;
    let base_x = FRAME_CENTER_X + dir * 74.0;
    writer.fill_color(HUD_GREEN).map_err(map_err)?;
    writer.stroke(HUD_GREEN, 3.4).map_err(map_err)?;
    writer
        .line(base_x, NOSE_CUE_Y, tip_x, NOSE_CUE_Y)
        .map_err(map_err)?;
    writer
        .line(tip_x, NOSE_CUE_Y, tip_x - dir * 20.0, NOSE_CUE_Y - 14.0)
        .map_err(map_err)?;
    writer
        .line(tip_x, NOSE_CUE_Y, tip_x - dir * 20.0, NOSE_CUE_Y + 14.0)
        .map_err(map_err)?;
    writer
        .text(FRAME_CENTER_X, NOSE_CUE_Y, 28.0, Anchor::CENTER, "NOSE")
        .map_err(map_err)
}
