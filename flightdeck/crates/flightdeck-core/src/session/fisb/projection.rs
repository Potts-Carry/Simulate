//! Receiver features stay independent of the internet cache and suppression lists.
use super::{FlightDeckSession, Report, comparison::Comparisons};
use flightdeck_map::airspace::{query::InspectedAirspaceHit, tfr::TfrOverlay};
use serde_json::{Value, json};

fn matching(ident: &str, matches: &Comparisons) -> Option<bool> {
    ident
        .split(',')
        .filter_map(|id| matches.get(id.trim().trim_start_matches("FDC ")))
        .copied()
        .max()
}

fn internet(differs: bool) -> &'static str {
    if differs {
        "Internet · Differs from FIS-B"
    } else {
        "Internet"
    }
}

impl FlightDeckSession {
    pub(in crate::session) fn fisb_overlay(&self, mut overlay: TfrOverlay, now: i64) -> TfrOverlay {
        if self.restrictions.reports.is_empty() {
            return overlay;
        }
        let Ok(mut collection) = serde_json::from_str::<Value>(&overlay.geojson) else {
            return overlay;
        };
        let Some(features) = collection.get_mut("features").and_then(Value::as_array_mut) else {
            return overlay;
        };
        let compare = self.comparisons(now);
        for feature in features.iter_mut() {
            let Some(props) = feature.get_mut("properties").and_then(Value::as_object_mut) else {
                continue;
            };
            props.insert("source".into(), json!("Internet"));
            if let Some(id) = props.get("ident").and_then(Value::as_str)
                && let Some(differs) = matching(id, &compare)
                && let Some(label) = props.get("tfr_label").and_then(Value::as_str)
            {
                let line = format!("{} · {label}", internet(differs));
                props.insert("tfr_label".into(), json!(line));
            }
        }
        for (key, report) in &self.restrictions.reports {
            if !report.live(now) {
                continue;
            }
            let fallback = key.id(8);
            let id = report.fdc().unwrap_or(&fallback);
            let notes = report.annotations(now, &compare);
            for (_, band) in report.visible(now) {
                overlay.next_change = overlay
                    .next_change
                    .into_iter()
                    .chain(band.start)
                    .chain(band.end)
                    .chain(report.silence_change(now))
                    .filter(|t| *t > now)
                    .min();
                features.extend(band.features(id, now, &notes));
            }
        }
        overlay.geojson = collection.to_string();
        overlay
    }

    pub(in crate::session) fn fisb_hits(
        &self,
        hits: &mut Vec<InspectedAirspaceHit>,
        now: i64,
        lat: f64,
        lon: f64,
    ) {
        if self.restrictions.reports.is_empty() {
            return;
        }
        let compare = self.comparisons(now);
        for hit in hits.iter_mut() {
            if let Some(differs) = matching(&hit.ident, &compare) {
                hit.remarks = format!("{}\n{}", internet(differs), hit.remarks);
            }
        }
        for (key, report) in &self.restrictions.reports {
            if !report.live(now) {
                continue;
            }
            let key = key.id(8);
            let id = report.fdc().unwrap_or(&key);
            for (n, band) in report.visible(now) {
                if let Some(mut hit) = band.hit(id, now, lat, lon) {
                    hit.airspace_key = format!("TFR:{key}:{n}");
                    hit.remarks = report.summary(&key, now, &compare);
                    hits.push(hit);
                }
            }
        }
    }
}

impl Report {
    fn annotations(&self, now: i64, compare: &Comparisons) -> String {
        let mut lines = String::new();
        if self.fdc().and_then(|id| compare.get(id)) == Some(&true) {
            lines.push_str("\nDiffers from internet · Check the full NOTAM");
        }
        if self.text.current().is_none() {
            lines.push_str("\nText not seen")
        }
        if self.changed {
            lines.push_str("\nText changed, shape may be older")
        }
        if self.silent(now)
            && let Some(age) = self.age(now)
        {
            lines.push_str(&format!("\nNot received for {} min", age / 60));
        }
        lines
    }

    pub(super) fn summary(&self, key: &str, now: i64, compare: &Comparisons) -> String {
        let id = self.fdc().unwrap_or(key);
        let mut title = format!("FIS-B · {id}");
        if !self.silent(now) {
            match self.age(now) {
                Some(age) => title.push_str(&format!(" · Received {} min ago", age / 60)),
                None => title.push_str(" · Reception time unknown"),
            }
        }
        title.push_str(&self.annotations(now, compare));
        let mut lines = vec![title];
        if self.bands.is_empty() {
            lines.push("Shape incomplete · Validity unknown".into());
        }
        for (_, band) in self.visible(now) {
            lines.push(band.description());
        }
        if let Some(text) = self.text.current() {
            lines.push(text.clone());
        }
        lines.join("\n")
    }
}
