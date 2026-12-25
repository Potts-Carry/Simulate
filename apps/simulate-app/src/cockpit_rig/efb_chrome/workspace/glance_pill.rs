//! The one-line pill over the corner map.

use super::super::{EfbChrome, EfbLabel, EfbPanel};
use crate::efb_plan::EfbWorkspace;
use crate::esc_menu::view::word_wrap::clip_words;
use crate::esc_menu::view::{Palette, fit_chars, glyph_safe};

/// Tells the active leg, or what became of a panel's route, as far as the map is wide.
pub(super) fn attach_glance_pill(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    own_deg: [f64; 2],
    gs_kt: f64,
) {
    let told_by_panel = || {
        (ws.status_banner.starts_with("PANEL ROUTE")
            || ws.status_banner.starts_with("EFB PANEL CONNECTED"))
        .then(|| ws.status_banner.clone())
    };
    let glance = ws.glance_pill_text(own_deg, gs_kt);
    let Some(glance) = glance.or_else(told_by_panel) else {
        return;
    };
    let [mx, my, mw, _] = chrome.map;
    let (pill_h, pad, size) = (18.0, 5.0, 7.8);
    let max_chars = fit_chars(mw - 2.0 * pad, size);
    chrome.panels.push(EfbPanel {
        rect: [mx, my + 28.0, mw, pill_h],
        fill: Palette::PANEL,
        edge: None,
    });
    chrome.labels.push(EfbLabel {
        at: [mx + pad, my + 28.0 + pill_h * 0.5],
        size,
        color: Palette::READOUT,
        text: clip_words(&glyph_safe(&glance, usize::MAX), max_chars),
        max_chars,
    });
}
