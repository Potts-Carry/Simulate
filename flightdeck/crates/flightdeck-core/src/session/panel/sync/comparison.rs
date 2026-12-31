//! A read-only query on the current link. Its result cannot consume an edit.
use super::{FlightDeckSession, Input, incoming};
use crate::panel_merge::difference;
use serde_json::{Value, json};

impl FlightDeckSession {
    pub(super) fn compare_panel(&self, input: &Input) -> Value {
        let Some((_, route)) = self.connext.last_panel_route() else {
            return json!({"action":"keep"});
        };
        let Some(version) = self.connext.route_version() else {
            return json!({"action":"keep"});
        };
        if input.route_version.is_some_and(|v| v != version) {
            return json!({"action":"retry"});
        }
        if self.panel_sync.pending.is_some() {
            return json!({"action":"keep"});
        }
        let (panel, _) = incoming(&route.waypoints, &input.resolved, &self.panel_sync.base);
        let line = difference(&input.local, &panel);
        json!({"action":"keep","same":line.is_none(),"difference":line})
    }
}
