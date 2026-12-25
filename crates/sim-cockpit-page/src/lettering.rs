//! What can be written on the page, and how it is broken into lines.
//!
//! The simulator's lettering has the letters, the digits and five signs. Whatever else a
//! label holds is written with the nearest of them, because a sign the lettering does not
//! have would leave the whole picture undrawn.

/// How far one letter stands from the next, as a share of the height of the capitals.
const ADVANCE: f32 = indicate_instrument_scene::NOMINAL_ADVANCE_RATIO;

fn letter(sign: char) -> &'static str {
    match sign {
        '-' | '_' | '–' | '—' | '−' | '‑' | '~' => "-",
        '.' => ".",
        '/' | '|' | '\\' => "/",
        '°' | 'º' => "°",
        '&' | '+' => " AND ",
        '%' => "PCT",
        '=' => " IS ",
        '<' => " BELOW ",
        '>' => " ABOVE ",
        '²' => "2",
        '³' => "3",
        'µ' | 'μ' => "u",
        '\u{3a9}' | '\u{2126}' => "ohm",
        // Letters of other alphabets are seen to be missing.
        sign if sign.is_alphanumeric() => "-",
        _ => " ",
    }
}

/// `text` with one space at most between its words, in signs the page can write, each
/// letter as it is.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for sign in text.chars() {
        if sign.is_ascii_alphanumeric() {
            out.push(sign);
        } else {
            out.push_str(letter(sign));
        }
    }
    let mut words = String::with_capacity(out.len());
    for word in out.split_ascii_whitespace() {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(word);
    }
    words
}

/// The same in capitals, as a panel is engraved.
pub(crate) fn engraved(text: &str) -> String {
    plain(text).to_ascii_uppercase()
}

/// How wide `text` is at capitals of the height `size`.
pub(crate) fn width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * ADVANCE
}

/// How many letters of the height `size` fit into `wide`; one at least.
pub(crate) fn letters_in(wide: f32, size: f32) -> usize {
    let fit = (wide / (size * ADVANCE) + 1e-3).floor();
    if fit >= 1.0 { fit as usize } else { 1 }
}

/// `text` cut to `most` letters, with two dots where something is missing.
pub(crate) fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut kept: String = text.chars().take(most.saturating_sub(2)).collect();
    kept.truncate(kept.trim_end().len());
    kept.push_str(if most >= 2 { ".." } else { "." });
    kept
}

/// Breaks `text` between its words into lines of `most` letters, `lines` of them at most.
/// A word longer than a line is broken where the line ends. What does not fit is cut off,
/// with two dots.
pub(crate) fn wrap(text: &str, most: usize, lines: usize) -> Vec<String> {
    let most = most.max(1);
    let mut done: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut long = 0_usize;
    for word in text.split_ascii_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        if !line.is_empty() && long + 1 + word.len() > most {
            done.push(std::mem::take(&mut line));
            long = 0;
        }
        while word.len() > most {
            let rest = word.split_off(most);
            done.push(word.into_iter().collect());
            word = rest;
        }
        if !line.is_empty() {
            line.push(' ');
            long = long.wrapping_add(1);
        }
        long += word.len();
        line.extend(word);
    }
    if !line.is_empty() {
        done.push(line);
    }
    if done.len() > lines {
        done.truncate(lines);
        if let Some(last) = done.last_mut() {
            let kept: String = last.chars().take(most.saturating_sub(2)).collect();
            *last = format!("{}..", kept.trim_end());
        }
    }
    done
}

/// `value` with as many digits after the point as a scale `span` long needs.
pub(crate) fn number(value: f64, span: f64) -> String {
    let decimals = if span >= 100.0 {
        0
    } else if span >= 10.0 {
        1
    } else {
        2
    };
    let text = format!("{value:.decimals$}");
    // A value that rounds to nothing has no sign.
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|sign| sign == '0' || sign == '.') => rest.to_owned(),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use indicate_instrument_glyphs::PANEL_GLYPHS;

    use super::*;

    #[test]
    fn whatever_a_label_holds_can_be_written() {
        let mut signs: String = (0_u8..=255).map(char::from).collect();
        signs.push_str("–—−≥Ωμ燃油ЖŁ🔥\u{2126}");
        for text in [plain(&signs), engraved(&signs)] {
            for sign in text.chars() {
                assert!(PANEL_GLYPHS.lookup(sign).is_some(), "{sign:?}");
            }
        }
    }

    #[test]
    fn signs_are_written_as_the_nearest_there_is() {
        assert_eq!(engraved("Fuel & oil_temp (°C)"), "FUEL AND OIL-TEMP °C");
        assert_eq!(plain("kg/m³"), "kg/m3");
        assert_eq!(plain("80 %"), "80 PCT");
        // A letter there is no sign for is seen to be missing.
        assert_eq!(engraved("Łuk"), "-UK");
    }

    #[test]
    fn lines_break_between_words() {
        assert_eq!(
            wrap("LEFT ENGINE FIRE DETECT", 11, 3),
            ["LEFT ENGINE", "FIRE DETECT"]
        );
        // One letter less, and the first line no longer holds two words.
        assert_eq!(
            wrap("LEFT ENGINE FIRE DETECT", 10, 4),
            ["LEFT", "ENGINE", "FIRE", "DETECT"]
        );
        assert_eq!(wrap("", 10, 3), Vec::<String>::new());
    }

    #[test]
    fn a_word_longer_than_a_line_is_broken() {
        assert_eq!(wrap("PRESSURIZATION", 6, 3), ["PRESSU", "RIZATI", "ON"]);
        assert_eq!(wrap("A PRESSURE", 6, 3), ["A", "PRESSU", "RE"]);
    }

    #[test]
    fn what_does_not_fit_is_seen_to_be_cut() {
        assert_eq!(wrap("ONE TWO THREE FOUR", 7, 2), ["ONE TWO", "THREE.."]);
        assert_eq!(wrap("ONE TWO SIX", 3, 2), ["ONE", "T.."]);
        assert_eq!(cut("BATTERY", 7), "BATTERY");
        assert_eq!(cut("BATTERY", 6), "BATT..");
        assert_eq!(cut("BATTERY", 1), ".");
    }

    #[test]
    fn a_line_holds_as_many_letters_as_it_is_wide() {
        // At capitals of 7 a letter takes 6.
        assert_eq!(letters_in(60.0, 7.0), 10);
        assert_eq!(letters_in(59.0, 7.0), 9);
        assert_eq!(letters_in(2.0, 7.0), 1);
        assert!((width("ABCDE", 7.0) - 30.0).abs() < 1e-4);
    }

    #[test]
    fn a_number_is_as_fine_as_its_scale() {
        assert_eq!(number(24.31, 30.0), "24.3");
        assert_eq!(number(65_500.4, 80_000.0), "65500");
        assert_eq!(number(0.256, 1.0), "0.26");
        assert_eq!(number(-0.04, 30.0), "0.0");
        assert_eq!(number(-0.06, 30.0), "-0.1");
    }
}
