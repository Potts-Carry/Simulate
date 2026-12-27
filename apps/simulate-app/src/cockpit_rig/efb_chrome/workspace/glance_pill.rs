//! The one-line pill over the corner map.

use super::super::{EfbChrome, EfbLabel, EfbPanel};
use crate::efb_plan::EfbWorkspace;
use crate::esc_menu::view::word_wrap::clip_words;
use crate::esc_menu::view::{ADVANCE_PER_SIZE, Palette, fit_chars, glyph_safe};

/// Text size of a line that fits, and of the longest one before it is cut, design units.
const TEXT: [f32; 2] = [7.8, 6.6];

/// Tells the active leg, or what became of a panel's route, as far as the map is wide.
pub(super) fn attach_glance_pill(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    own_deg: [f64; 2],
    gs_kt: f64,
) {
    let code = ws
        .status_banner
        .starts_with("EFB PANEL CODE")
        .then(|| ws.status_banner.clone());
    let told_by_panel = || {
        (ws.status_banner.starts_with("PANEL ROUTE")
            || ws.status_banner.starts_with("EFB PANEL CONNECTED"))
        .then(|| ws.status_banner.clone())
    };
    let glance = ws.glance_pill_text(own_deg, gs_kt);
    // A device waits for the code, so it comes before the leg.
    let Some(glance) = code.or(glance).or_else(told_by_panel) else {
        return;
    };
    let [mx, my, mw, _] = chrome.map;
    let (pill_h, pad) = (18.0, 5.0);
    let glance = glyph_safe(&glance, usize::MAX);
    let [full, least] = TEXT;
    let length = glance.chars().count().max(1) as f32;
    let size = ((mw - 2.0 * pad) / (length * ADVANCE_PER_SIZE)).clamp(least, full);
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
        text: clip_words(&glance, max_chars),
        max_chars,
    });
}
