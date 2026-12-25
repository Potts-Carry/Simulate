//! The status at the foot of the Mission Dock. It names what the reader left out of a
//! route, so it takes the lines it needs and the dock's body gives up their height, down to
//! what the open tab draws.

use super::EfbLabel;
use crate::esc_menu::view::word_wrap::{mark_cut, wrap_words};
use crate::esc_menu::view::{Palette, fit_chars, glyph_safe};

/// Text size of the status, design units.
const TEXT: f32 = 7.6;
/// Distance between two lines of the status, design units.
const LINE_H: f32 = 10.0;
/// Middle of the last line above the dock's lower edge, design units.
const LAST_LINE_UP: f32 = 13.0;
/// Space left and right of the dock's body and status, design units.
const SIDE: f32 = 8.0;
/// Top of the body below the dock's upper edge: the header, tabs, and summary are above it.
const BODY_TOP: f32 = 81.0;
/// What the dock's height leaves of the body beside the parts above it and one status line.
const AROUND_BODY: f32 = 106.0;

/// The dock's body and the status under it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DockFoot {
    /// What is left for the open tab, design units `[x, y, w, h]`.
    pub(super) body: [f32; 4],
    /// The status, one label a line from the top.
    pub(super) labels: Vec<EfbLabel>,
}

/// Lays `status` out at the foot of `dock` (design units `[x, y, w, h]`), whose open tab
/// draws `tab_h` high. A status that needs more than the tab leaves ends in an ellipsis;
/// one line is always there.
pub(super) fn dock_foot(status: &str, [dx, dy, dw, dh]: [f32; 4], tab_h: f32) -> DockFoot {
    let width = dw - 2.0 * SIDE;
    let body_h = dh - AROUND_BODY;
    let columns = fit_chars(width, TEXT);
    let more_lines = ((body_h - tab_h) / LINE_H).floor().max(0.0) as usize;
    let max_lines = more_lines.saturating_add(1);

    // Glyphs first: one that the panel pack lacks becomes a space, where a line may break.
    let mut lines = wrap_words(&glyph_safe(status, usize::MAX), columns);
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = mark_cut(last, columns);
        }
    }

    let grown = lines.len().saturating_sub(1) as f32 * LINE_H;
    let first_y = dy + dh - LAST_LINE_UP - grown;
    let labels = lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| EfbLabel {
            at: [dx + SIDE, first_y + i as f32 * LINE_H],
            size: TEXT,
            color: Palette::VALUE,
            text,
            max_chars: columns,
        })
        .collect();
    DockFoot {
        body: [dx + SIDE, dy + BODY_TOP, width, body_h - grown],
        labels,
    }
}

#[cfg(test)]
mod tests;
