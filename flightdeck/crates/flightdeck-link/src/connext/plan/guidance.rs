//! A synthetic origin can participate in classification only inside this parser.
use super::{ParsedFpnRoute, decode_fpn_token, gfp, parse_fpn_coord};
use flightdeck_ownship::{OwnshipState, RouteWaypoint, guidance::PanelGuidance};

pub(super) fn pair(
    text: &str,
    points: &[RouteWaypoint],
    position: Option<&OwnshipState>,
) -> Option<PanelGuidance> {
    let [from, to] = points else { return None };
    let on = text.strip_prefix("FPN/RP:ON:");
    let (lhs, _) = on
        .or_else(|| text.strip_prefix("FPN/RP:OF:"))?
        .split_once("..")?;
    let mut own = OwnshipState::default();
    if let Some(pos) = position {
        own.gnss_valid = pos.gnss_valid;
        own.latitude_deg = pos.latitude_deg;
        own.longitude_deg = pos.longitude_deg;
    }
    own.apply_panel_pair(from, to, on.is_some() && parse_fpn_coord(lhs).is_some());
    Some(own.route.panel_guidance)
}

pub(super) fn scrub(body: &[u8], route: ParsedFpnRoute) -> ParsedFpnRoute {
    let text = core::str::from_utf8(body)
        .unwrap_or_default()
        .trim_matches(['\0', '\r', '\n', ' ']);
    if text.contains(":ON:")
        && text.contains("..")
        && !matches!(
            pair(text, &route.waypoints, None),
            Some(PanelGuidance::DirectTo { .. })
        )
    {
        return ParsedFpnRoute::default();
    }
    route
}

/// Classify an active double-dot command against the live aircraft, returning
/// the fix and selected course only for OBS.
#[must_use]
pub fn decode_panel_pair(body: &[u8], own: &OwnshipState) -> Option<PanelGuidance> {
    let text = core::str::from_utf8(body)
        .ok()?
        .trim_matches(|c: char| c.is_whitespace() || c == '\0');
    if !text.contains("..") {
        return None;
    }
    let parsed = gfp::tokens(body, decode_fpn_token);
    pair(text, &parsed.waypoints, Some(own))
}
