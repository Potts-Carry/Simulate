//! Separate route changes from guidance updates and explicit pilot requests.
mod comparison;
mod send;
use super::FlightDeckSession;
use crate::panel_merge::{Plan, Point, active_index, incoming};
use flightdeck_link::connext::plan::ParsedFpnRoute;
use flightdeck_ownship::telemetry::PanelGuidance;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Default)]
pub(in crate::session) struct PanelSyncGate {
    last: Option<ParsedFpnRoute>,
    base: Vec<Point>,
    protected_empty: bool,
    pending: Option<send::Pending>,
    approval: Option<(u64, u64)>,
    command: Option<PanelGuidance>,
    pub(in crate::session) flight_end: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Decision {
    Wait,
    Choice,
    Kept,
    Confirm,
    Import,
    Clear,
    EmptyAirborne,
    Empty,
    Keep,
}

impl PanelSyncGate {
    pub(super) fn reset_connection(&mut self) {
        // Losing the transport says nothing about edits on either side.
        self.command = None;
        self.approval = None;
    }

    pub(in crate::session) fn landed(&mut self) {
        self.flight_end = self.flight_end.wrapping_add(1);
        self.end_plan();
    }

    fn end_plan(&mut self) {
        if let Some(p) = self.pending.take() {
            self.last = p.before;
        }
        self.base.clear();
        self.approval = None;
    }

    fn pending_decision(
        &mut self,
        input: &Input,
        route: Option<&ParsedFpnRoute>,
    ) -> Option<Decision> {
        let pending = self.pending.as_mut()?;
        pending.offered |= input
            .now_ms
            .is_some_and(|t| t.saturating_sub(pending.start) >= 120000);
        let due = pending.offered;
        let waiting = if due {
            Decision::Choice
        } else {
            Decision::Wait
        };
        if input.edited || (due && input.answer == Some(Answer::Mine)) {
            self.protected_empty = route.is_some_and(|r| r.waypoints.is_empty());
            self.last = route
                .filter(|r| !r.waypoints.is_empty())
                .cloned()
                .or_else(|| pending.before.take())
                .or_else(|| route.cloned());
            self.pending = None;
            self.base.clear();
            return Some(Decision::Kept);
        }
        if input.manual || (due && input.answer == Some(Answer::Panel) && route.is_some()) {
            self.pending = None;
            return None;
        }
        // A restarting navigator can briefly report an empty plan.
        let Some(current) = route.filter(|r| !r.waypoints.is_empty()) else {
            return Some(waiting);
        };
        if pending.before.as_ref() == Some(current) {
            return Some(waiting);
        }
        if current == &pending.sent {
            self.pending = None;
            self.protected_empty = false;
            self.last = Some(current.clone());
            self.base = current.waypoints.iter().map(Point::wire).collect();
            return Some(Decision::Confirm);
        }
        if pending.before.is_none() {
            pending.before = Some(current.clone());
            return Some(waiting);
        }
        if !input.automatic {
            return Some(waiting);
        }
        self.pending = None;
        None
    }

    fn decide(
        &mut self,
        route: Option<&ParsedFpnRoute>,
        input: &Input,
        airborne: bool,
        overlay: bool,
    ) -> Decision {
        if input.new_plan {
            self.end_plan();
            return Decision::Kept;
        }
        if self.pending.is_none() && input.answer.is_some() {
            return Decision::Keep;
        }
        if let Some(action) = self.pending_decision(input, route) {
            return action;
        }
        let explicit = input.manual || input.answer == Some(Answer::Panel);
        if !explicit && !input.automatic {
            return Decision::Keep;
        }
        let Some(current) = route else {
            return Decision::Keep;
        };
        // An in-flight reboot can repeat the empty report after landing, then
        // replay the old route. Neither is a new edit.
        if current.waypoints.is_empty() {
            if !explicit && self.protected_empty {
                return Decision::Keep;
            }
            if airborne {
                self.protected_empty = true;
                return Decision::EmptyAirborne;
            }
        } else {
            self.protected_empty = false;
        }
        if !explicit && self.last.as_ref() == Some(current) {
            return Decision::Keep;
        }
        let was_loaded = self
            .last
            .replace(current.clone())
            .is_some_and(|r| !r.waypoints.is_empty());
        if !current.waypoints.is_empty() {
            Decision::Import
        } else if input.manual {
            Decision::Empty
        } else if (was_loaded && !overlay) || explicit {
            Decision::Clear
        } else {
            Decision::Keep
        }
    }
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Answer {
    Mine,
    Panel,
}

#[derive(Deserialize)]
struct Input {
    local: Vec<Point>,
    history: Vec<Point>,
    gaps: Option<Vec<usize>>,
    #[serde(default)]
    resolved: Vec<Point>,
    manual: bool,
    automatic: bool,
    lookup: Option<Point>,
    hold_row: Option<Point>,
    sequence_at: Option<Point>,
    now_ms: Option<u64>,
    rx: Option<u64>,
    revision: Option<u64>,
    #[serde(default)]
    preview: bool,
    #[serde(default)]
    edited: bool,
    #[serde(default)]
    new_plan: bool,
    #[serde(default)]
    send_check: bool,
    delivery: Option<send::Delivery>,
    #[serde(default)]
    compare: bool,
    route_version: Option<u64>,
    approved: Option<String>,
    answer: Option<Answer>,
}

impl Input {
    fn plan(&self) -> Plan<'_> {
        Plan {
            local: &self.local,
            history: &self.history,
            gaps: self.gaps.as_deref(),
        }
    }
}

impl FlightDeckSession {
    /// Resolve an action against one immutable EFB snapshot. A preview never
    /// consumes a route. Reject a status superseded by background reception.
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
            let index = input.local.iter().position(|p| p.same(wp));
            return json!({"action":"keep","matches":[index]}).to_string();
        }
        if let Some(state) = input.delivery {
            return state.check().to_string();
        }
        if input.compare {
            return self.compare_panel(&input).to_string();
        }
        if input.send_check {
            return self.send_check(&input).to_string();
        }
        self.sync_route(input)
    }

    fn sync_route(&mut self, input: Input) -> String {
        let stats = self.connext.stats();
        if input
            .revision
            .is_some_and(|rev| rev != self.guidance_revision())
            || input.rx.is_some_and(|rx| {
                rx != stats.route_rx_count.wrapping_add(stats.active_leg_rx_count)
            })
        {
            return json!({"action":"retry"}).to_string();
        }
        let route = self
            .connext
            .last_panel_route()
            .filter(|_| stats.route_rx_count > 0 && self.connext.route_problem().is_none())
            .filter(|(stamp, r)| {
                input.manual
                    || input.answer.is_some()
                    || self
                        .panel_sync
                        .pending
                        .as_ref()
                        .is_none_or(|p| *stamp >= p.start || p.before.as_ref() == Some(*r))
            })
            .map(|(_, r)| r);
        let active = &self.panel_state.route.panel_guidance;
        let overlay = matches!(
            active,
            PanelGuidance::Obs { .. } | PanelGuidance::DirectTo { .. }
        );
        let airborne = !input.now_ms.is_some_and(|t| self.flight.can_clear_route(t))
            || self.connext.pending_high_speed();
        let mut snapshot;
        let gate = if input.preview {
            snapshot = self.panel_sync.clone();
            &mut snapshot
        } else {
            &mut self.panel_sync
        };
        if self.connext.route_problem().is_some()
            && !input.edited
            && !input.new_plan
            && (input.manual || gate.pending.is_none())
        {
            return json!({"action":"keep"}).to_string();
        }
        let decision = gate.decide(route, &input, airborne, overlay);
        gate.action(decision, &input, route, active, overlay)
            .to_string()
    }
}

impl PanelSyncGate {
    fn action(
        &mut self,
        decision: Decision,
        input: &Input,
        route: Option<&ParsedFpnRoute>,
        active: &PanelGuidance,
        overlay: bool,
    ) -> Value {
        let target = match active {
            PanelGuidance::Leg { to, .. } | PanelGuidance::DirectTo { to, .. } => Some(to),
            _ => None,
        };
        if decision == Decision::Wait {
            return json!({"action":"waiting"});
        }
        if decision == Decision::Choice {
            return json!({"action":"choice","available":route.is_some()});
        }
        // Leg origins distinguish repeated visits. A moving aircraft origin
        // on a Direct-To must not keep reactivating the same target.
        let command = match active {
            PanelGuidance::Leg { .. } => Some(active.clone()),
            PanelGuidance::DirectTo { to, .. } => Some(PanelGuidance::DirectTo {
                origin: None,
                to: to.clone(),
            }),
            _ => None,
        };
        let changed = self.command != command;
        if input.manual || input.automatic {
            self.command = command;
        }
        match decision {
            Decision::Kept => return json!({"action":"kept"}),
            Decision::Confirm => return json!({"action":"confirmed"}),
            Decision::Clear => {
                self.base.clear();
                return input.plan().merge(&[], &[], active);
            }
            Decision::EmptyAirborne => return json!({"action":"empty_airborne"}),
            Decision::Import => {
                let Some(r) = route else {
                    return json!({"action":"retry"});
                };
                let (points, labels) = incoming(&r.waypoints, &input.resolved, &self.base);
                let base: &[Point] = if input.manual || input.answer.is_some() {
                    &[]
                } else {
                    self.base.as_slice()
                };
                let mut result = input.plan().merge(base, &points, active);
                if let Some(obj) = result.as_object_mut() {
                    obj.insert("labels".into(), Value::Array(labels));
                }
                self.base = points;
                return result;
            }
            _ => {}
        }
        if (input.manual || (input.automatic && changed))
            && let Some(to) = target
        {
            if let Some(index) = active_index(input.local.iter(), active) {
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
