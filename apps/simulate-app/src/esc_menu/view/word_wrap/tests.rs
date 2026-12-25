//! Wrapped text keeps every word inside the width, and cut text says so.

use super::{CUT_MARK, clip_words, mark_cut, wrap_words};
use crate::esc_menu::view::glyph_safe;

#[test]
fn lines_break_between_words_and_keep_all_of_them() {
    let text = "NOT FOUND: AAA, BBBBB,  CCC AND DDDD";
    let lines = wrap_words(text, 12);
    assert_eq!(lines, ["NOT FOUND:", "AAA, BBBBB,", "CCC AND DDDD"]);
    assert_eq!(wrap_words("ONE LINE", 8), ["ONE LINE"]);
    assert!(wrap_words("  ", 8).is_empty());
}

#[test]
fn a_word_longer_than_a_line_is_broken_and_loses_nothing() {
    let lines = wrap_words("LINK ABCDEFGHIJKL OK", 5);
    assert_eq!(lines, ["LINK", "ABCDE", "FGHIJ", "KL OK"]);
    assert_eq!(wrap_words("AB", 0), ["A", "B"], "a width of nothing ends");
}

#[test]
fn text_that_fits_is_left_alone_and_cut_text_ends_in_a_mark_after_a_whole_word() {
    assert_eq!(clip_words("KDOV  TO KEWR", 13), "KDOV  TO KEWR");
    assert_eq!(clip_words("KDOV  TO KEWR", 12), "KDOV  TO...");
    assert_eq!(clip_words("KDOV KEWR KJFK", 12), "KDOV KEWR...");
    assert_eq!(clip_words("ABCDEFGHIJ", 8), "ABCDE...", "one long word");
    assert_eq!(mark_cut("KDOV", 12), "KDOV...");
    assert_eq!(clip_words("ABCDEF", 2), "..", "never wider than asked");
}

#[test]
fn the_panel_glyph_pack_draws_the_mark() {
    assert_eq!(glyph_safe(CUT_MARK, 8), CUT_MARK);
}
