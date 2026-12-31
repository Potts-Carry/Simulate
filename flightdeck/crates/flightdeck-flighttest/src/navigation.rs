use crate::{
    catalog::Book,
    position::{Fix, distance},
    routes::{Routes, same_fix},
};
use flightdeck_link::connext::plan::decode_fpn_waypoints;
use flightdeck_ownship::telemetry::RouteWaypoint;
use flightdeck_ownship::{OwnshipState, guidance::PanelGuidance};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Navigation {
    own: OwnshipState,
    variation: Option<(u64, f64)>,
    last_obs: Option<u64>,
    pass: Pass,
    hold: Option<String>,
    holds: BTreeMap<&'static str, (bool, String)>,
    pub routes: Routes,
    active: Option<RouteWaypoint>,
    latest: Option<Fix>,
    prior: Option<Fix>,
    messages: Vec<(u64, String)>,
    events: BTreeMap<&'static str, u64>,
    loaded: Option<String>,
    approach: bool,
    descending: bool,
    pub destination: Option<String>,
}
#[derive(Default)]
struct Pass {
    before: bool,
    from: bool,
    changes: u64,
    near: bool,
}
fn difference(a: f64, b: f64) -> f64 {
    ((a - b + 180.).rem_euclid(360.) - 180.).abs()
}

impl Navigation {
    pub fn variation(&mut self, ms: u64, var: f64) {
        self.variation = Some((ms, var));
    }
    pub fn position(&mut self, fix: Fix, vertical: Option<f64>, book: &mut Book) {
        if self.latest.is_some_and(|f| fix.ms.abs_diff(f.ms) > 2000)
            || self
                .last_obs
                .is_some_and(|t| fix.ms.saturating_sub(t) >= 15000)
        {
            self.end_pass(book);
            self.own.route.obs_from = false;
        }
        // Multiple sentences and twins can describe a single GPS epoch.
        if let Some(last) = self.latest
            && fix.ms > last.ms
            && (fix.lat, fix.lon) != (last.lat, last.lon)
        {
            self.prior = Some(last);
        }
        self.latest = Some(fix);
        self.own.latitude_deg = Some(fix.lat);
        self.own.longitude_deg = Some(fix.lon);
        self.own.gnss_altitude_m = fix.ft.map(|ft| ft * 0.3048);
        self.own.gnss_valid = true;
        if self.approach {
            if vertical.is_some_and(|v| v < -300.) {
                self.descending = true;
            }
            if self.descending && vertical.is_some_and(|v| v > 300.) {
                book.stat("fpl-sequencing");
                self.events
                    .entry("possible missed approach")
                    .or_insert(fix.ms);
            }
        }
        if self
            .last_obs
            .is_some_and(|t| fix.ms.saturating_sub(t) < 15000)
            && let Some(d) = self.own.obs_deviation()
        {
            if d.along_nm < -0.05 && d.cross_nm.abs() < 0.3 {
                self.pass.before = true;
            }
            if self.pass.before {
                if self.pass.from != d.from {
                    self.pass.changes = self.pass.changes.wrapping_add(1);
                    self.pass.near = d.along_nm.hypot(d.cross_nm) <= 0.3;
                    self.pass.from = d.from;
                }
                if d.from && self.pass.near {
                    book.stat("fpl-sequencing");
                    self.events.entry("passage").or_insert(fix.ms);
                }
            }
            self.own.route.obs_from = d.from;
        }
    }
    fn end_pass(&mut self, book: &mut Book) {
        let p = std::mem::take(&mut self.pass);
        if p.before && p.changes > 0 {
            book.add(
                "obs-to-from",
                1,
                p.changes == 1 && p.near && p.from,
                format!("{} switches, near fix {}", p.changes, p.near),
                "0.3 NM",
            );
        }
    }
    pub fn marker(
        &mut self,
        ms: u64,
        utc: Option<i64>,
        label: &str,
        detail: &str,
        book: &mut Book,
    ) {
        if label == "STEP_START" {
            self.routes.start(detail, ms, book);
            match detail {
                "hold-left" | "hold-nm" | "hold-altitude" => {
                    self.hold = None;
                    self.holds.remove(detail);
                }
                "obs-vor" | "obs-fix" => self.last_obs = None,
                _ => {}
            }
        }
        if label != "STEP_END" {
            return;
        }
        let Some((key, value)) = detail.split_once(" value=") else {
            return;
        };
        self.routes.end(key, value, ms, book);
        match key {
            "obs-vor" | "obs-fix" => {
                self.obs(ms, utc, value, book);
            }
            "hold-left" | "hold-nm" | "hold-altitude" => {
                if let Ok(x) = value.trim().parse::<f64>()
                    && x.is_finite()
                {
                    self.compare_hold(ms, key, x, book);
                }
            }
            _ => {}
        }
    }
    fn obs(&self, ms: u64, utc: Option<i64>, value: &str, book: &mut Book) -> Option<()> {
        let id = "obs-variation";
        book.stat(id);
        self.last_obs.filter(|t| ms.saturating_sub(*t) < 180000)?;
        let dial = value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (0.0..=360.).contains(v))?;
        let PanelGuidance::Obs {
            fix,
            course_true_deg,
            ..
        } = &self.own.route.panel_guidance
        else {
            return None;
        };
        book.request(&fix.ident, utc);
        let (_, local) = self
            .variation
            .filter(|(t, _)| ms.saturating_sub(*t) <= 5000)?;
        let station = book
            .reference("variation.json", utc, |v| {
                v.get("station").and_then(|x| x.as_str()) == Some(&fix.ident)
            })?
            .get("east")?
            .as_f64()?;
        if difference(station, local) < 0.7 {
            return None;
        }
        let a = difference(*course_true_deg - local, dial);
        let b = difference(*course_true_deg - station, dial);
        if a.min(b) <= 0.3 && a.max(b) > 0.3 {
            book.add(
                id,
                1,
                a < b,
                format!("local error {a:.2}°, station {b:.2}°"),
                "0.3°",
            );
        }
        Some(())
    }
    fn compare_hold(&mut self, ms: u64, key: &str, value: f64, book: &mut Book) -> Option<()> {
        let id = "hold-fields";
        book.stat(id);
        let fields = self.hold.as_ref()?.split(',').collect::<Vec<_>>();
        let [_, a, height, b, side, c, angle, len, units] = fields.as_slice() else {
            return None;
        };
        if ![a, b, c].iter().all(|v| **v == "000") {
            return None;
        }
        let (name, ok, detail) = match key {
            "hold-left" if (0.0..=360.).contains(&value) && matches!(*side, "L" | "R") => {
                let (_, var) = self
                    .variation
                    .filter(|(t, v)| ms.abs_diff(*t) < 5000 && v.abs() >= 0.7)?;
                let course = angle.parse::<f64>().ok()?;
                let mag = difference(value, course) < 0.5;
                if mag == (difference(value + var, course) < 0.5) {
                    return None;
                }
                (
                    "turn",
                    *side == "L" && mag,
                    format!("left {}, magnetic {mag}, course {course}°", *side == "L"),
                )
            }
            "hold-nm" if value > 0. && matches!(*units, "0" | "1") => {
                let n = len.parse::<u32>().ok()?;
                (
                    "distance",
                    *units == "1" && (f64::from(n) - 10. * value).abs() < 0.1,
                    format!("{value} NM requested, length {n}, unit {units}"),
                )
            }
            "hold-altitude" if value > 0. => {
                let ft = height.strip_prefix("AA")?.parse::<u32>().ok()?;
                (
                    "height",
                    f64::from(ft) == value,
                    format!("{ft} ft, {value} requested"),
                )
            }
            _ => return None,
        };
        self.holds.insert(name, (ok, detail));
        if self.holds.len() == 3 {
            book.add(
                id,
                1,
                self.holds.values().all(|v| v.0),
                self.holds
                    .values()
                    .map(|v| v.1.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
                "0.5°, 0.1 NM",
            );
            self.holds.clear();
        }
        Some(())
    }
    pub fn change_source(&mut self, book: &mut Book) {
        self.end_pass(book);
        self.latest = None;
        self.prior = None;
        self.descending = false;
        self.own.route.obs_from = false;
    }
    fn leg(&mut self, ms: u64, body: &[u8], air: bool, book: &mut Book) {
        if let Some(obs @ PanelGuidance::Obs { .. }) =
            flightdeck_link::connext::plan::decode_panel_pair(body, &self.own)
        {
            if self.own.route.panel_guidance != obs
                || self.last_obs.is_none_or(|t| ms.saturating_sub(t) >= 15000)
            {
                self.end_pass(book);
            }
            self.active = None;
            self.last_obs = Some(ms);
            self.own.route.set_guidance(obs);
            return;
        }
        self.end_pass(book);
        self.last_obs = None;
        let points = decode_fpn_waypoints(body);
        let [origin, to] = points.as_slice() else {
            self.active = None;
            self.own.route.set_guidance(PanelGuidance::None);
            return;
        };
        if air && self.loaded.as_ref() == Some(&to.ident) {
            self.approach = true;
            self.events.entry("approach leg").or_insert(ms);
        }
        let bare = !body.windows(4).any(|v| v == b":OF:");
        let changed = self.active.as_ref().is_none_or(|old| !same_fix(old, to));
        if air
            && !bare
            && changed
            && let Some(old) = self.active.as_ref()
            && old.has_coords
            && same_fix(old, origin)
            && let Some(p) = self.latest.filter(|f| ms.abs_diff(f.ms) <= 2000)
            && let Some(q) = self.prior.filter(|f| p.ms.abs_diff(f.ms) <= 2000)
        {
            let range = |f: Fix| distance(f.lat, f.lon, old.latitude_deg, old.longitude_deg);
            if range(p) <= 1.5 && range(p) < range(q) {
                self.events.entry("passage").or_insert(ms);
            }
        }
        if changed {
            self.prior = None;
        }
        self.active = (!bare).then(|| to.clone());
        self.own.route.set_guidance(PanelGuidance::None);
    }
    pub fn wire(
        &mut self,
        ms: u64,
        src: u8,
        inbound: bool,
        body: &[u8],
        air: bool,
        book: &mut Book,
    ) {
        let Ok(raw) = std::str::from_utf8(body) else {
            return;
        };
        let msg = raw.trim_end_matches(['\0', '\r', '\n']);
        if !inbound {
            if src == 1 && msg.starts_with("FPN/RI:") {
                self.routes.send(ms, body, book);
            }
            return;
        }
        if !matches!(src, 2 | 16) || !msg.starts_with("FPN/RP") {
            return;
        }
        if air {
            book.stat("fpl-sequencing");
        }
        if air && self.messages.len() < 64 {
            let display = if src == 16 {
                msg.split_once("..").map_or(msg, |(_, target)| target)
            } else {
                msg
            };
            let line = format!(
                "{src:02x} {}",
                display.chars().take(256).collect::<String>()
            );
            if !self.messages.iter().any(|(_, prior)| *prior == line) {
                self.messages.push((ms, line));
            }
        }
        if src == 16 {
            self.leg(ms, body, air, book);
            return;
        }
        self.loaded = msg
            .split_once(":AA:")
            .and_then(|(_, tail)| tail.split_once(":AP:"))
            .filter(|(airport, tag)| !airport.is_empty() && !tag.is_empty())
            .map(|(airport, _)| airport.to_owned());
        self.routes.reply(ms, msg, book);
        self.hold = msg
            .split_once(":H:")
            .and_then(|(_, s)| s.split(':').next())
            .map(str::to_owned);
        self.destination = decode_fpn_waypoints(body).last().map(|w| w.ident.clone());
    }
    pub fn finish(mut self, book: &mut Book) {
        self.end_pass(book);
        if !self.messages.is_empty() {
            let clear = self.messages.iter().any(|(_, s)| s == "02 FPN/RP");
            let mut categories = 0;
            for (&event, &time) in &self.events {
                if self
                    .messages
                    .iter()
                    .any(|(ms, _)| ms.abs_diff(time) <= 30000)
                {
                    categories |= match event {
                        "passage" => 1,
                        "approach leg" => 2,
                        "possible missed approach" => 4,
                        _ => 0,
                    };
                }
            }
            book.flight_events.insert(categories);
            book.stats.entry("fpl-sequencing").or_default().record(
                0,
                !clear,
                format!(
                    "{:?} {}",
                    self.events,
                    self.messages
                        .into_iter()
                        .map(|(ms, msg)| format!("{ms} ms {msg}"))
                        .collect::<Vec<_>>()
                        .join(" · ")
                ),
                "review event timing by hand",
            );
        }
    }
}

#[cfg(test)]
mod tests;
