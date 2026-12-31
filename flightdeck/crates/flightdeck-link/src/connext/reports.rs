//! Only complete route reports may replace a plan. Active legs and annotation
//! polling can arrive independently or between fragments of the route.
use super::plan::{ParsedFpnRoute, gfp};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub(super) struct Reports {
    pub(super) start: Option<u64>,
    pub(super) last: Option<(u64, ParsedFpnRoute)>,
    latest: Option<u64>,
    version: u64,
    received: bool,
    unreadable: u64,
    reason: Option<String>,
    rejected: HashSet<[u8; 32]>,
    problem: bool,
}

impl Reports {
    pub(super) fn disconnected(&mut self) -> Self {
        Self {
            latest: self.last.as_ref().map(|(time, _)| *time),
            last: self.last.take(),
            version: self.version,
            ..Self::default()
        }
    }

    fn timestamp(&mut self, now: u64) -> Option<u64> {
        let stamp = self.start.take().unwrap_or(now);
        if self.latest.is_some_and(|t| t > stamp) {
            return None;
        }
        self.latest = Some(stamp);
        Some(stamp)
    }

    pub(super) fn invalid_text(&mut self, body: &[u8], now: u64) {
        if body.starts_with(b"FPN/RP") && self.timestamp(now).is_some() {
            self.reject(body, "Invalid route text".into());
        }
    }

    fn reject(&mut self, body: &[u8], reason: String) {
        self.unreadable = self.unreadable.wrapping_add(1);
        self.reason = Some(reason);
        // Keep only a fingerprint of each distinct reassembled report since
        // the last good route. The raw diagnostic preview may be truncated.
        if !self.problem && !self.rejected.insert(Sha256::digest(body).into()) {
            self.problem = true;
            self.rejected.clear();
        }
    }

    pub(super) fn accept(
        &mut self,
        text: &str,
        now: u64,
        parsed: &ParsedFpnRoute,
        kind: Result<Report, String>,
    ) -> bool {
        if matches!(kind, Ok(Report::Guidance)) {
            self.start = None;
            return false;
        }
        let Some(stamp) = self.timestamp(now) else {
            return false;
        };
        if let Err(reason) = kind {
            self.reject(text.as_bytes(), reason);
            return false;
        }
        let mut route = parsed.clone();
        route.hold = None;
        if !self.received
            || self
                .last
                .as_ref()
                .is_none_or(|(_, old)| !same_visits(old, &route))
        {
            self.version = self.version.wrapping_add(1);
        }
        self.received = true;
        self.last = Some((stamp, route));
        self.problem = false;
        self.rejected.clear();
        true
    }
}

fn same_visits(a: &ParsedFpnRoute, b: &ParsedFpnRoute) -> bool {
    a.waypoints.len() == b.waypoints.len()
        && a.waypoints.iter().zip(&b.waypoints).all(|(p, q)| {
            p.ident == q.ident
                && p.has_coords == q.has_coords
                && (!p.has_coords
                    || (p.latitude_deg == q.latitude_deg && p.longitude_deg == q.longitude_deg))
        })
}

impl super::ConnextIngestor {
    /// Changes only on a different ordered route or first route on this link.
    pub fn route_version(&self) -> Option<u64> {
        (self.stats.route_rx_count > 0).then_some(self.poll.reports.version)
    }

    /// Full route reports rejected by the decoder on this link.
    pub const fn unreadable_route_count(&self) -> u64 {
        self.poll.reports.unreadable
    }

    /// Diagnostic retained for the raw log after a subsequent successful poll.
    pub fn last_route_error(&self) -> Option<&str> {
        self.poll.reports.reason.as_deref()
    }

    /// Latched only after the same unreadable route is received twice.
    pub fn route_problem(&self) -> Option<&'static str> {
        self.poll
            .reports
            .problem
            .then_some("Panel route can't be read. Check the panel.")
    }
}

// A complete ON/OF reply can vote for a hold omission, but cannot replace
// the route. The permissive GFP decoder alone also accepts broken chains.
pub(super) enum Report {
    Route,
    Guidance,
}

pub(super) fn validate(text: &str) -> Result<Report, String> {
    if text == "FPN/RP" {
        return Ok(Report::Route);
    }
    let Some(rest) = text
        .strip_prefix("FPN/RP:")
        .or_else(|| text.strip_prefix("FPN/RI:"))
    else {
        return Err("Invalid route header".into());
    };
    let mut hold = false;
    let mut segments = rest.split(':');
    let (mut point, mut on, mut of) = (false, false, false);
    while let Some(tag) = segments.next() {
        if !gfp::is_known_tag(tag) {
            let label = tag
                .chars()
                .take(20)
                .filter(char::is_ascii_graphic)
                .collect::<String>();
            return Err(format!("Unknown route tag {label}"));
        }
        let Some(value) = segments.next().filter(|s| !s.is_empty()) else {
            return Err(format!("Missing value for {tag}"));
        };
        hold |= tag == "H";
        if matches!(tag, "F" | "DA" | "AA" | "ON" | "OF") {
            if !gfp::complete_point(tag, value) {
                return Err(format!("Invalid waypoint in {tag}"));
            }
            match tag {
                "ON" => on = true,
                "OF" => of = true,
                _ => point = true,
            }
        }
    }
    if point && !on && !of {
        Ok(Report::Route)
    } else if (on && of) || (hold && !point && !on && !of) {
        Ok(Report::Guidance)
    } else {
        Err("Incomplete route".into())
    }
}
