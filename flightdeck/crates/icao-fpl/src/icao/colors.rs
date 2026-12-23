//! Colors and markings of the aircraft (Item 19 `A/`).

use crate::error::{ValidationField, ValidationIssue};

const LONGEST: usize = 500;

/// Writes colors the way a flight plan has them: uppercase, single spaces, and `:` between colors.
///
/// People separate colors in many ways ("White, blue", "white/blue"). All of them become `:`.
/// Characters that a flight plan cannot carry stay, so that [`validate_colors`] can report them.
#[must_use]
pub fn normalize_colors(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, ':' | '：' | ',' | '/' | ';' | '&' | '+') {
            if out.ends_with(' ') {
                out.pop();
            }
            if !out.is_empty() && !out.ends_with(':') {
                out.push(':');
            }
        } else if !ch.is_whitespace() {
            out.push(ch.to_ascii_uppercase());
        } else if !out.is_empty() && !out.ends_with([' ', ':']) {
            out.push(' ');
        }
    }
    out.truncate(out.trim_end_matches([' ', ':']).len());
    out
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

#[cfg(test)]
mod tests {
    use super::{normalize_colors, validate_colors};

    #[test]
    fn colors_can_be_written_the_way_people_write_them() {
        for typed in [
            "White, blue",
            "white/blue",
            " white : blue ",
            "WHITE ; BLUE,",
            "white & blue",
            "white：blue",
        ] {
            assert_eq!(normalize_colors(typed), "WHITE:BLUE", "{typed}");
        }
        assert_eq!(normalize_colors("yellow  red tail"), "YELLOW RED TAIL");
        assert_eq!(normalize_colors(" , "), "");
    }

    #[test]
    fn a_letter_that_cannot_be_sent_is_reported_and_not_dropped() {
        let colors = normalize_colors("weiß, blau");
        assert_eq!(colors, "WEIß:BLAU");
        let issue = validate_colors(&colors, true).unwrap();
        assert_eq!(issue.code, "invalid_aircraft_color_charset");
    }

    #[test]
    fn empty_colors_are_a_problem_only_where_they_are_required() {
        assert!(validate_colors(" ", false).is_none());
        assert_eq!(
            validate_colors("", true).unwrap().code,
            "missing_aircraft_color"
        );
        assert!(validate_colors("WHITE:BLUE", true).is_none());
    }
}
