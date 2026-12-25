//! Writes the direct legs of a route as Doc 4444, Appendix 2, Item 15 c) asks for them.

use super::{RouteField, RouteToken};

impl RouteField {
    /// The route as a filed message has it, with `DCT` between two points that no airway and no
    /// procedure joins.
    ///
    /// Two points in coordinates, or by bearing and distance, need no `DCT` between them. The ends
    /// stay as they are written: whether the departure lies on the first airway is not in the text.
    #[must_use]
    pub fn to_filed_text(&self) -> String {
        let mut words = Vec::with_capacity(self.tokens.len());
        let mut last: Option<&RouteToken> = None;
        for token in &self.tokens {
            if token.is_fix_or_point() {
                if last.is_some_and(|from| needs_direct(from, token)) {
                    words.push(RouteToken::Direct.to_icao());
                }
                last = Some(token);
            } else if !matches!(
                token,
                RouteToken::FlightRuleChange(_) | RouteToken::Stay { .. }
            ) {
                last = None;
            }
            words.push(token.to_icao());
        }
        words.join(" ")
    }
}

fn needs_direct(from: &RouteToken, to: &RouteToken) -> bool {
    let procedure_joins = is_procedure(from) || is_procedure(to);
    !procedure_joins && !(is_position(from) && is_position(to))
}

fn is_procedure(token: &RouteToken) -> bool {
    matches!(token, RouteToken::Identifier(name) if is_procedure_name(name))
}

/// Whether a point is given by its position and not by its name.
fn is_position(token: &RouteToken) -> bool {
    match token {
        RouteToken::LatLonDegMin { .. }
        | RouteToken::LatLonOptMin { .. }
        | RouteToken::LatLonDms { .. }
        | RouteToken::Frd(_) => true,
        RouteToken::SpeedLevelChange { point, .. } | RouteToken::CruiseClimb { point, .. } => {
            is_position(point)
        }
        _ => false,
    }
}

/// Whether `word` is formed like the designator of a published departure or arrival: letters, the
/// number of the revision, and in many countries one more letter (`PORTT4`, `LEK2B`).
///
/// No airway, fix, or navaid is spelled with three or more letters before a digit.
pub(crate) fn is_procedure_name(word: &str) -> bool {
    let without_route = word
        .strip_suffix(|c: char| c.is_ascii_uppercase())
        .unwrap_or(word);
    let name = without_route.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = without_route.len().saturating_sub(name.len());
    (1..=2).contains(&digits) && name.len() >= 3 && name.bytes().all(|b| b.is_ascii_uppercase())
}
