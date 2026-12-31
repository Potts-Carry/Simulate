//! Separate route changes from guidance updates and explicit pilot requests.
use super::FlightDeckSession;
use core::mem::{Discriminant, discriminant};
use flightdeck_link::connext::plan::{ParsedFpnRoute, decode_fpn_route, format_user_coord_ident};
use flightdeck_ownship::telemetry::{PanelGuidance, RouteWaypoint};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default)]
pub(in crate::session) struct PanelSyncGate {
    last: Option<ParsedFpnRoute>,
    pending: Option<(Option<ParsedFpnRoute>, ParsedFpnRoute)>,
    command: Option<(Discriminant<PanelGuidance>, RouteWaypoint)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Decision {
    Wait,
    Confirm,
    Import,
    Clear,
    EmptyAirborne,
    Empty,
    Keep,
}

impl PanelSyncGate {
    pub(super) fn reset_connection(&mut self) {
        self.last = None;
        self.command = None;
    }

    pub(super) fn sent(&mut self, before: Option<ParsedFpnRoute>, body: &[u8]) {
        let mut sent = decode_fpn_route(body);
        // A hold-only change never replaces the waypoint list.
        sent.hold = None;
        self.pending = Some((before, sent));
    }

    fn decide(
        &mut self,
        route: Option<ParsedFpnRoute>,
        manual: bool,
        automatic: bool,
        airborne: bool,
        overlay: bool,
    ) -> Decision {
        if manual {
            self.pending = None;
        } else if let Some((before, sent)) = &mut self.pending {
            // A restart can briefly report an empty plan before replaying the old route.
            let Some(current) = route.as_ref().filter(|r| !r.waypoints.is_empty()) else {
                return Decision::Wait;
            };
            if current == sent {
                self.pending = None;
                self.last = route;
                return Decision::Confirm;
            }
            // A send before the first route report has no safe baseline yet.
            if before.get_or_insert_with(|| current.clone()) == current {
                return Decision::Wait;
            }
            if !automatic {
                return Decision::Wait;
            }
            self.last = before.take();
            self.pending = None;
        }
        if !manual && !automatic {
            return Decision::Keep;
        }
        let Some(current) = route else {
            return Decision::Keep;
        };
        if !manual && self.last.as_ref() == Some(&current) {
            return Decision::Keep;
        }
        let empty = current.waypoints.is_empty();
        let was_loaded = self
            .last
            .replace(current)
            .is_some_and(|r| !r.waypoints.is_empty());
        if !empty {
            Decision::Import
        } else if airborne {
            Decision::EmptyAirborne
        } else if manual {
            Decision::Empty
        } else if was_loaded && !overlay {
            Decision::Clear
        } else {
            Decision::Keep
        }
    }
}

#[derive(Deserialize)]
struct Input {
    local: Vec<Point>,
    history: Vec<Point>,
    manual: bool,
    automatic: bool,
    lookup: Option<Point>,
    hold_row: Option<Point>,
    sequence_at: Option<Point>,
    now_ms: Option<u64>,
}

#[derive(Deserialize)]
struct Point {
    ident: String,
    lat: f64,
    lon: f64,
    #[serde(default)]
    coordinate: bool,
}

impl Point {
    fn as_waypoint(&self) -> RouteWaypoint {
        RouteWaypoint {
            ident: self.ident.clone(),
            latitude_deg: self.lat,
            longitude_deg: self.lon,
            has_coords: true,
            altitude_constraint: None,
        }
    }

    fn matches(&self, incoming: &RouteWaypoint) -> bool {
        let same_ident = self
            .ident
            .trim()
            .eq_ignore_ascii_case(incoming.ident.trim());
        let coordinate = self.coordinate
            || incoming.ident
                == format_user_coord_ident(incoming.latitude_deg, incoming.longitude_deg);
        (same_ident || coordinate)
            && incoming
                .distance_nm(self.lat, self.lon)
                .is_some_and(|nm| nm <= 0.15)
    }
}

// Current points supersede their own previous entries. Retain unmatched points in
// route order so an intervening deletion does not discard their metadata.
fn ordered_history(input: &Input) -> Vec<usize> {
    let mut order = Vec::new();
    let mut history = input.history.iter().enumerate();
    for (idx, point) in input.local.iter().enumerate() {
        let waypoint = point.as_waypoint();
        if let Some((prev, _)) = history.clone().find(|(_, old)| old.matches(&waypoint)) {
            for (slot, _) in history.by_ref() {
                if slot == prev {
                    break;
                }
                order.push(input.local.len() + slot);
            }
        }
        order.push(idx);
    }
    order.extend(history.map(|(slot, _)| input.local.len() + slot));
    order
}

fn metadata(input: &Input, incoming: &[RouteWaypoint]) -> (Vec<usize>, Vec<Option<usize>>) {
    let order = ordered_history(input);
    let sources: Vec<_> = input.local.iter().chain(&input.history).collect();
    let mut available = order.iter().copied();
    let matches = incoming
        .iter()
        .map(|wp| {
            let mut candidate = available.clone();
            let found = candidate.find(|i| sources.get(*i).is_some_and(|point| point.matches(wp)));
            if found.is_some() {
                available = candidate;
            }
            found
        })
        .collect();
    (order, matches)
}

impl FlightDeckSession {
    pub(super) fn received_route(&self) -> Option<ParsedFpnRoute> {
        let route = &self.panel_state.route;
        let stats = self.connext.stats();
        if stats.route_rx_count == 0
            || (route.waypoints.is_empty() && stats.last_fpn_raw != "FPN/RP")
        {
            return None;
        }
        Some(ParsedFpnRoute {
            hold: None,
            waypoints: route.waypoints.clone(),
            departure_tag: route.departure_tag.clone(),
            arrival_tag: route.arrival_tag.clone(),
            approach_tag: route.approach_tag.clone(),
        })
    }

    /// Computes an atomic panel action and ordered metadata source indices for the host's
    /// current plan. The host owns the waypoint values and discards history at plan boundaries.
    pub fn panel_sync_json(&mut self, request: &str) -> String {
        let Ok(input) = serde_json::from_str::<Input>(request) else {
            return String::new();
        };
        if let Some(wp) = &input.sequence_at {
            let paused = self.pause_at(
                input.now_ms.unwrap_or(self.last_render_ms),
                &wp.as_waypoint(),
            );
            return json!({"action":"keep","paused":paused}).to_string();
        }
        if let Some(fix) = &input.hold_row {
            // Match the displayed snapshot, even if another panel message
            // arrived between drawing this row and requesting its index.
            let wp = fix.as_waypoint();
            let mut rows = input
                .local
                .iter()
                .enumerate()
                .filter(|(_, p)| p.ident.eq_ignore_ascii_case(&wp.ident) && p.matches(&wp));
            let index = rows
                .next()
                .map(|(i, _)| i)
                .filter(|_| rows.next().is_none());
            return json!({"action":"keep","index":index}).to_string();
        }
        if let Some(wp) = &input.lookup {
            let (_, matches) = metadata(&input, &[wp.as_waypoint()]);
            return json!({"action":"keep","matches":matches}).to_string();
        }
        self.panel_action(&input).to_string()
    }

    fn panel_action(&mut self, input: &Input) -> Value {
        let active = &self.panel_state.route.panel_guidance;
        let target = match active {
            PanelGuidance::Leg { to, .. } | PanelGuidance::DirectTo { to, .. } => Some(to),
            _ => None,
        };
        let overlay = self.connext.panel_hold().is_some()
            || matches!(
                active,
                PanelGuidance::Obs { .. } | PanelGuidance::DirectTo { .. }
            );
        let pending_motion = self.connext.pending_high_speed();
        let airborne = if input.manual {
            self.flight.airborne_or_fast() || pending_motion
        } else {
            !input.now_ms.is_some_and(|t| self.flight.can_clear_route(t)) || pending_motion
        };
        let route = self.received_route();
        let gate = &mut self.panel_sync;
        let decision = gate.decide(route, input.manual, input.automatic, airborne, overlay);
        if decision == Decision::Wait {
            return json!({"action":"waiting"});
        }
        // Leg and Direct-To are different commands even when they share a fix.
        let command = target.map(|to| (discriminant(active), to.clone()));
        let changed = gate.command != command;
        if input.manual || input.automatic {
            gate.command = command;
        }
        match decision {
            Decision::Confirm => return json!({"action":"confirmed"}),
            Decision::Clear => return json!({"action":"clear"}),
            Decision::EmptyAirborne => return json!({"action":"empty_airborne"}),
            Decision::Import => {
                let incoming = &self.panel_state.route.waypoints;
                let (history, matches) = metadata(input, incoming);
                let index =
                    target.and_then(|to| incoming.iter().position(|wp| same_target(wp, to)));
                return json!({"action":"import","history":history,"matches":matches,"index":index});
            }
            _ => {}
        }
        if (input.manual || (input.automatic && changed))
            && let Some(to) = target
        {
            if let Some(index) = input.local.iter().position(|p| p.matches(to)) {
                return json!({"action":"activate","index":index});
            }
            if input.local.is_empty() && overlay && to.has_coords {
                return json!({"action":"seed"});
            }
        }
        if decision == Decision::Empty {
            json!({"action":"empty"})
        } else {
            json!({"action":"keep"})
        }
    }
}

fn same_target(waypoint: &RouteWaypoint, target: &RouteWaypoint) -> bool {
    waypoint.has_coords
        && Point {
            ident: waypoint.ident.clone(),
            lat: waypoint.latitude_deg,
            lon: waypoint.longitude_deg,
            coordinate: waypoint.ident
                == format_user_coord_ident(waypoint.latitude_deg, waypoint.longitude_deg),
        }
        .matches(target)
}
