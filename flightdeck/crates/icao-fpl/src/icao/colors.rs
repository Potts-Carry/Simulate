//! Colors and markings of the aircraft (Item 19 `A/`).

#[cfg(test)]
mod tests;

use crate::error::{ValidationField, ValidationIssue};

const LONGEST: usize = 500;

/// Authorized contractions, from "Codes for Aircraft Colors" in FAA Order JO 7110.10, Appendix B.
const CODES: [(&str, &str); 20] = [
    ("A", "amber"),
    ("B", "blue"),
    ("BE", "beige"),
    ("BK", "black"),
    ("BR", "brown"),
    ("G", "green"),
    ("GD", "gold"),
    ("GY", "gray"),
    ("M", "maroon"),
    ("O", "orange"),
    ("OD", "olive drab"),
    ("P", "purple"),
    ("PK", "pink"),
    ("R", "red"),
    ("S", "silver"),
    ("T", "tan"),
    ("TQ", "turquoise"),
    ("V", "violet"),
    ("W", "white"),
    ("Y", "yellow"),
];

/// Writes colors the way a field shows them while they are typed: like [`normalize_colors`], but
/// without characters that a flight plan cannot carry, and with the space or `:` that the next
/// word follows.
#[must_use]
pub fn type_colors(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(LONGEST));
    for ch in raw.chars() {
        push_color_char(&mut out, ch, |ch| ch.is_ascii_alphanumeric());
    }
    out.truncate(LONGEST);
    out
}

/// Says in words what `colors` mean: "White, blue" for `W:B` as for `WHITE:BLUE`. `None` when they
/// are empty.
#[must_use]
pub fn spell_out_colors(colors: &str) -> Option<String> {
    let words = normalize_colors(colors)
        .split(':')
        .map(spell_out_color)
        .collect::<Vec<_>>()
        .join(", ");
    let mut letters = words.chars();
    let first = letters.next()?;
    Some(first.to_ascii_uppercase().to_string() + letters.as_str())
}

/// A contraction stands for a color only on its own. Among other words it stays as it is, so that
/// `W B` does not look like two colors.
fn spell_out_color(color: &str) -> String {
    if let Some(name) = color_name(color) {
        return name.to_owned();
    }
    color
        .split(' ')
        .map(|word| {
            if color_name(word).is_some() || word.bytes().any(|b| b.is_ascii_digit()) {
                word.to_owned()
            } else {
                word.to_ascii_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn color_name(code: &str) -> Option<&'static str> {
    CODES
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, name)| *name)
}

/// Writes colors the way a flight plan has them: uppercase, single spaces, and `:` between colors.
///
/// People separate colors in many ways ("White, blue", "white/blue"). All of them become `:`.
/// Characters that a flight plan cannot carry stay, so that [`validate_colors`] can report them.
#[must_use]
pub fn normalize_colors(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        push_color_char(&mut out, ch, |_| true);
    }
    out.truncate(out.trim_end_matches([' ', ':']).len());
    out
}

fn push_color_char(out: &mut String, ch: char, is_accepted: impl Fn(char) -> bool) {
    if matches!(ch, ':' | '：' | ',' | '/' | ';' | '&' | '+') {
        if out.ends_with(' ') {
            out.pop();
        }
        if !out.is_empty() && !out.ends_with(':') {
            out.push(':');
        }
    } else if ch.is_whitespace() {
        if !out.is_empty() && !out.ends_with([' ', ':']) {
            out.push(' ');
        }
    } else if is_accepted(ch) {
        out.push(ch.to_ascii_uppercase());
    }
}

/// Says what keeps `colors` from being filed. Colors are only `required` in some plans.
#[must_use]
pub fn validate_colors(colors: &str, required: bool) -> Option<ValidationIssue> {
    let colors = colors.trim();
    let (code, message) = if colors.is_empty() {
        if !required {
            return None;
        }
        (
            "missing_aircraft_color",
            "Enter the colors of the aircraft.",
        )
    } else if colors.len() > LONGEST {
        (
            "aircraft_color_too_long",
            "The colors may not have more than 500 characters.",
        )
    } else if !colors
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b':')
    {
        (
            "invalid_aircraft_color_charset",
            "The colors may only have letters from A to Z, digits, spaces and colons.",
        )
    } else {
        return None;
    };
    Some(ValidationIssue::error(
        ValidationField::AircraftColor,
        code,
        message,
    ))
}
