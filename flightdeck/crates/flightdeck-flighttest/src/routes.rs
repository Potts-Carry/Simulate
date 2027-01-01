//! Route transactions bounded by guided steps. A poll is not an acknowledgement.
use crate::catalog::Book;
use flightdeck_link::connext::plan::{decode_fpn_waypoints, format_user_coord_ident};
use flightdeck_ownship::telemetry::RouteWaypoint;

type Route = Vec<RouteWaypoint>;
pub(crate) fn same_fix(a: &RouteWaypoint, b: &RouteWaypoint) -> bool {
    let generated = |p: &RouteWaypoint| {
        p.has_coords && p.ident == format_user_coord_ident(p.latitude_deg, p.longitude_deg)
    };
    if !(a.ident.eq_ignore_ascii_case(&b.ident) || generated(a) && generated(b)) {
        return false;
    }
    if !a.has_coords || !b.has_coords {
        return !a.has_coords && !b.has_coords;
    }
    // Wire coordinates resolve tenths of a minute on each axis.
    (a.latitude_deg - b.latitude_deg).abs() <= 1. / 600. + 1e-9
        && ((a.longitude_deg - b.longitude_deg + 180.).rem_euclid(360.) - 180.).abs()
            <= 1. / 600. + 1e-9
}
fn same(a: &Route, b: &Route) -> bool {
    !a.is_empty() && a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_fix(x, y))
}
struct Restart {
    baseline: Route,
    poll: u64,
    detected: bool,
    empty: Option<u64>,
}
struct Send {
    start: u64,
    route: Route,
    last_difference: Option<u64>,
}
#[derive(Default)]
pub(crate) struct Routes {
    current: Route,
    restart: Option<Restart>,
    sent: Option<Send>,
    echo: bool,
    guided: bool,
    constraint: bool,
}
impl Routes {
    pub fn start(&mut self, key: &str, ms: u64, book: &mut Book) {
        match key {
            "restart" if self.current.is_empty() => {
                book.retry(
                    "fpl-gtn-restart",
                    "Load a route before starting the check.".into(),
                );
            }
            "restart" => {
                book.answer(
                    "fpl-gtn-restart",
                    "Waiting for the route after restart.".into(),
                );
                self.restart = Some(Restart {
                    baseline: self.current.clone(),
                    poll: ms,
                    detected: false,
                    empty: None,
                });
                book.stat("fpl-gtn-restart").pending =
                    Some("restart followed by a route reply".into());
            }
            "send-wait" | "constraint" => {
                self.guided = true;
                self.constraint = key == "constraint";
                if self.constraint {
                    book.answer(
                        "fpl-constraints-survive",
                        "Waiting for a matching route.".into(),
                    );
                }
                if !self.constraint {
                    book.answer("fpl-send-latency", "Waiting for the route send.".into());
                }
                self.echo = false;
                self.sent = None;
            }
            _ => {}
        }
    }
    pub fn connected(&mut self) {
        if let Some(r) = &mut self.restart {
            r.detected = true;
        }
    }
    pub fn send(&mut self, ms: u64, body: &[u8], book: &mut Book) {
        let route = decode_fpn_waypoints(body);
        self.echo = false;
        self.sent = (!route.is_empty()).then_some(Send {
            start: ms,
            route,
            last_difference: None,
        });
        if self.sent.is_some() {
            if self.guided && !self.constraint {
                book.answer(
                    "fpl-send-latency",
                    "Route sent. Waiting for the reply.".into(),
                );
            }
            book.stat("fpl-send-latency");
        }
    }
    pub fn reply(&mut self, ms: u64, msg: &str, book: &mut Book) {
        let route = decode_fpn_waypoints(msg.as_bytes());
        let empty = matches!(msg, "FPN/RP" | "FPN/RP:");
        if !empty && route.is_empty() {
            return;
        }
        if let Some(r) = &mut self.restart {
            r.detected |= ms.saturating_sub(r.poll) > 10000 || empty;
            r.poll = ms;
            if empty {
                r.empty.get_or_insert(ms);
            } else if r.detected {
                let ok = same(&r.baseline, &route);
                let state = if ok {
                    "route restored"
                } else {
                    "route changed"
                };
                let detail = r.empty.map_or_else(
                    || state.to_owned(),
                    |t| format!("{state}, empty for {} ms", ms.saturating_sub(t)),
                );
                book.add(
                    "fpl-gtn-restart",
                    1,
                    ok,
                    detail,
                    "first nonempty reply after restart",
                );
                book.answer("fpl-gtn-restart", "Route received after restart.".into());
                self.restart = None;
            }
        }
        if let Some(s) = &mut self.sent {
            let dt = ms.saturating_sub(s.start);
            if same(&s.route, &route) {
                book.add(
                    "fpl-send-latency",
                    1,
                    true,
                    format!("matched in {dt} ms"),
                    "first matching reply",
                );
                if self.guided && self.constraint {
                    book.answer("fpl-constraints-survive", "Matching route received.".into());
                }
                if self.guided && !self.constraint {
                    book.answer(
                        "fpl-send-latency",
                        format!("Matching route received in {dt} ms."),
                    );
                }
                self.echo = true;
                self.sent = None;
            } else if !empty && !same(&route, &self.current) {
                // During a guided wait the pilot may still have the previous plan selected.
                s.last_difference = Some(dt);
                if !self.guided {
                    self.close_send(book);
                }
            }
        }
        self.current = route;
    }
    fn close_send(&mut self, book: &mut Book) {
        if let Some(s) = self.sent.take() {
            let detail = s.last_difference.map_or_else(
                || "route did not return during check".into(),
                |t| format!("different route after {t} ms"),
            );
            if self.guided && !self.constraint {
                book.answer("fpl-send-latency", "No matching route received.".into());
            }
            book.add("fpl-send-latency", 1, false, detail, "completed send check");
        }
        self.guided = false;
    }
    pub fn end(&mut self, key: &str, value: &str, ms: u64, book: &mut Book) {
        if key == "restart"
            && let Some(r) = self.restart.take()
        {
            let Some(t) = r.empty else {
                book.retry(
                    "fpl-gtn-restart",
                    "Need a confirmed restart and a route reply. Try again.".into(),
                );
                return;
            };
            book.answer("fpl-gtn-restart", "The route is still empty.".into());
            book.add(
                "fpl-gtn-restart",
                1,
                false,
                format!("still empty after {} ms", ms.saturating_sub(t)),
                "end of check",
            );
        }
        if matches!(key, "send-wait" | "constraint") && self.guided {
            if key == "send-wait" && !self.echo && self.sent.is_none() {
                book.retry(
                    "fpl-send-latency",
                    "No route send recorded. Try again.".into(),
                );
            }
            self.close_send(book);
            if key == "constraint" && !self.echo {
                book.retry(
                    "fpl-constraints-survive",
                    "No matching route received. Try again.".into(),
                );
            }
            if key == "constraint"
                && self.echo
                && let Some((a, b)) = value.split_once("->")
                && !a.trim().is_empty()
                && !b.trim().is_empty()
            {
                let ok = a.trim() == b.trim();
                book.add(
                    "fpl-constraints-survive",
                    1,
                    ok,
                    if ok {
                        "constraint retained"
                    } else {
                        "constraint changed"
                    }
                    .into(),
                    "panel readback",
                );
            }
            self.echo = false;
        }
    }
}
