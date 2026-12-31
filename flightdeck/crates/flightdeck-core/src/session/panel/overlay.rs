//! Status for independent panel guidance and connected boxes.
use flightdeck_link::connext::inventory::ConnectedBox;
use flightdeck_ownship::telemetry::{OwnshipState, PanelGuidance, RouteWaypoint};
use serde_json::{Value, json};

pub(super) fn inventory(boxes: &[ConnectedBox]) -> Value {
    Value::Array(boxes.iter().map(|b| json!({
        "device_type": b.device_type, "flags": b.flags, "model": b.model, "software": b.software
    })).collect())
}

fn point(wp: &RouteWaypoint) -> Value {
    json!({"ident":wp.ident,"lat":wp.latitude_deg,"lon":wp.longitude_deg,"has_coords":wp.has_coords})
}

fn distance(nm: f64) -> String {
    if nm < 10. {
        format!("{nm:.1} NM")
    } else {
        format!("{nm:.0} NM")
    }
}

mod display;
mod geometry;
mod reference;
mod sequencing;
#[cfg(test)]
mod tests;
use crate::{FlightDeckSession, TelemetrySourceMode};
use geometry::{Course, Entry, Point};

type TrackKey = (Point, f64, u8, f64);

#[derive(Clone, Copy)]
struct Sight {
    key: (Point, f64, f64, f64, bool),
    from: bool,
    nm: f64,
    extent: f64,
}

#[derive(Default)]
pub(in crate::session) struct Cache {
    now: u64,
    sight: Option<Sight>,
    target_match: Option<((Point, Point), bool)>,
    #[cfg(test)]
    projections: u32,
    obs: Option<((Point, f64, f64), Course)>,
    hold: Option<(TrackKey, Vec<Point>)>,
    entry: Entry,
    #[cfg(test)]
    builds: (u32, u32),
}

impl FlightDeckSession {
    pub(in crate::session) fn terrain_ownship<'a>(
        &self,
        own: &'a OwnshipState,
    ) -> std::borrow::Cow<'a, OwnshipState> {
        let mut surface = std::borrow::Cow::Borrowed(own);
        if self.obs_selected() && own.route.approach_tag.is_some() {
            surface.to_mut().route.approach_tag = None;
        }
        surface
    }

    pub(super) fn panel_display(&self, now: u64) -> Value {
        if self.source_mode == TelemetrySourceMode::KmlReplay || !self.planet.is_earth_wgs84() {
            return json!({"kind":"none","paused":false,"stale":false});
        }
        let mut cache = self.guidance_cache.borrow_mut();
        cache.now = cache.now.max(now);
        let own = &self.panel_state;
        let (active, held) = self.connext.guidance_times();
        let age = age_label(cache.now, active);
        let mut value = cache.command(own, &age);
        let hold = self.connext.panel_hold().map(|h| {
            let age = age_label(cache.now, held);
            cache.pattern(own, h, &age)
        });
        if hold.is_none() {
            cache.hold = None;
            cache.entry = Entry::default();
        }
        if let Value::Object(ref mut map) = value {
            map.insert("paused".into(), json!(cache.pause(self, now, None)));
            map.insert("stale".into(), json!(!age.is_empty()));
            map.insert("hold".into(), json!(hold));
        }
        value
    }
}

fn age_label(now: u64, last: Option<u64>) -> String {
    let secs = last.map_or(0, |t| now.saturating_sub(t) / 1000);
    if secs >= 15 {
        format!(" · {secs} s ago")
    } else {
        String::new()
    }
}
