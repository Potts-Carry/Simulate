//! Send warnings, single-use authorization and the immutable send-time baseline.
use super::{FlightDeckSession, Input, PanelSyncGate, ParsedFpnRoute};
use flightdeck_link::connext::plan::decode_fpn_route;
use flightdeck_ownship::FlightDeckError;
use serde_json::{Value, json};

#[derive(Clone)]
pub(super) struct Pending {
    pub(super) before: Option<ParsedFpnRoute>,
    pub(super) sent: ParsedFpnRoute,
    pub(super) start: u64,
    pub(super) offered: bool,
}

impl FlightDeckSession {
    fn warning(&self, now: u64) -> Option<String> {
        if self.connext.route_problem().is_some() {
            return Some("Replaces a panel route this app can't read.".into());
        }
        let (time, route) = self.connext.last_panel_route()?;
        let mut losses = Vec::new();
        if let Some(h) = self.connext.panel_hold() {
            losses.push(if h.fix.ident.is_empty() {
                "a hold".to_owned()
            } else {
                format!("HOLD at {}", h.fix.ident)
            });
        }
        if let Some(name) = &route.approach_tag {
            losses.push(format!("approach {name}"));
        }
        if losses.is_empty() {
            return None;
        }
        let mut words = format!(
            "Replaces the panel route, including {}. Panel altitudes may be lost.",
            losses.join(" and ")
        );
        if now.saturating_sub(time) > 15000 {
            words.push_str(" Last panel route is over 15 s old.");
        }
        Some(words)
    }

    pub(super) fn send_check(&mut self, input: &Input) -> Value {
        let now = input.now_ms.unwrap_or(self.last_render_ms);
        self.panel_sync.approval = None;
        if let Some(warning) = self.warning(now)
            && input.approved.as_ref() != Some(&warning)
        {
            return json!({"action":"keep","warning":warning});
        }
        self.panel_sync.approval = Some((now, self.guidance_revision()));
        json!({"action":"keep"})
    }

    pub(in crate::session::panel) fn authorize_write(&mut self) -> Result<u64, FlightDeckError> {
        if let Some((now, rev)) = self.panel_sync.approval.take()
            && rev == self.guidance_revision()
        {
            return Ok(now);
        }
        if let Some(reason) = self.warning(self.last_render_ms) {
            return Err(FlightDeckError::ConnextRecord { reason });
        }
        Ok(self
            .connext
            .last_panel_route()
            .map_or(self.last_render_ms, |(t, _)| t.max(self.last_render_ms)))
    }
}

impl PanelSyncGate {
    pub(in crate::session::panel) fn sent(
        &mut self,
        before: Option<ParsedFpnRoute>,
        body: &[u8],
        start: u64,
    ) {
        let sent = decode_fpn_route(body);
        self.pending = Some(Pending {
            offered: false,
            before,
            sent,
            start,
        });
    }
}

/// A presentation request is distinct from offline packet encoding. Checking
/// delivery must never authorize a write or acknowledge a pending loss.
#[derive(serde::Deserialize)]
pub(super) struct Delivery {
    connected: bool,
    accepted: bool,
    has_route: bool,
}

impl Delivery {
    pub(super) fn check(&self) -> Value {
        let failure = if !self.connected {
            Some("disconnected")
        } else if !self.accepted {
            Some("unaccepted")
        } else if !self.has_route {
            Some("invalid")
        } else {
            None
        };
        json!({"action":"keep","failure":failure})
    }
}
