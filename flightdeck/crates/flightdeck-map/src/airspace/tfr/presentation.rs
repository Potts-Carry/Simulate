//! A geographic band is painted once even when multiple facilities publish it.

use super::{Listing, TfrCatalog, schedule::Window, xml::Area};
use crate::airspace::{
    pmtiles::{CeilingSource, TerrainLimits},
    query::{
        InspectedAirspaceHit,
        geom::{format_alt_summary_exclusive, point_in_polygons},
    },
};
use flightbag_core::AirspacePolygon;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::OffsetDateTime;
use world_core::GeodeticPosition;

/// A time-resolved FAA layer, including coverage for the layer controls.
#[derive(Debug, Serialize)]
pub struct TfrOverlay {
    /// Chart features with UTC status and original vertical references.
    pub geojson: String,
    /// Number of notices in the index, including notices without any graphic.
    pub listed: usize,
    /// FDC identifiers represented by current or upcoming polygons.
    pub mapped_ids: Vec<String>,
    /// Fully timed graphics that can replace duplicate map features from a briefing.
    pub timed_ids: Vec<String>,
    /// Number of missing or invalid downloads.
    pub pending: usize,
    /// Earliest start or end requiring a redraw, in UTC seconds.
    pub next_change: Option<i64>,
    /// UTC seconds when the index was fetched, independent of replay time.
    pub checked_at: i64,
}

struct Occurrence<'a> {
    listing: &'a Listing,
    window: Option<Window>,
}

struct Band<'a> {
    area: &'a Area,
    times: Vec<Occurrence<'a>>,
}

impl TfrCatalog {
    /// Builds both the iPad and WASM rendering input. A stale feed cannot establish active status.
    #[must_use]
    pub fn overlay(&self, now: i64, stale: bool) -> TfrOverlay {
        let mut mapped = BTreeSet::new();
        let mut unknown = BTreeSet::new();
        let mut next_change = None;
        let mut features = Vec::new();
        for band in self.bands(now) {
            for time in &band.times {
                mapped.insert(time.listing.notam_id.clone());
                if let Some(w) = time.window {
                    let change = if w.active(now) { w.end } else { Some(w.start) };
                    next_change = next_change.into_iter().chain(change).min();
                } else {
                    unknown.insert(time.listing.notam_id.clone());
                }
            }
            if let Some(feature) = band.feature(now, stale) {
                features.push(feature);
                features.extend(band.label(now, stale));
            }
        }
        TfrOverlay {
            geojson: json!({"type":"FeatureCollection","features":features}).to_string(),
            listed: self.notices.len(),
            timed_ids: if stale {
                Vec::new()
            } else {
                mapped.difference(&unknown).cloned().collect()
            },
            mapped_ids: mapped.into_iter().collect(),
            pending: self.notices.iter().filter(|n| n.areas.is_none()).count(),
            next_change,
            checked_at: self.checked_at,
        }
    }

    /// Inspect the same footprints as the rendered layer without requiring an offline NASR pack.
    #[must_use]
    pub fn hits_at(&self, now: i64, stale: bool, lat: f64, lon: f64) -> Vec<InspectedAirspaceHit> {
        self.bands(now)
            .into_iter()
            .filter_map(|band| {
                let polys = [band.polygon()];
                if !point_in_polygons(&polys, lat, lon) {
                    return None;
                }
                let center = band.anchor()?;
                band.hit(now, stale, center)
            })
            .collect()
    }

    fn bands(&self, now: i64) -> Vec<Band<'_>> {
        let mut bands = Vec::<Band<'_>>::new();
        for n in &self.notices {
            for area in n.areas.iter().flatten() {
                let times: Vec<_> = match &area.schedules {
                    Some(schedules) => schedules
                        .iter()
                        .filter_map(|s| s.next(now))
                        .map(Some)
                        .collect(),
                    None => vec![None],
                };
                if times.is_empty() {
                    continue;
                }
                let times = times.into_iter().map(|window| Occurrence {
                    listing: &n.listing,
                    window,
                });
                if let Some(band) = bands.iter_mut().find(|b| {
                    b.area.lower == area.lower
                        && b.area.upper == area.upper
                        && b.area.ring == area.ring
                }) {
                    band.times.extend(times);
                } else {
                    bands.push(Band {
                        area,
                        times: times.collect(),
                    });
                }
            }
        }
        for band in &mut bands {
            band.times
                .sort_by_key(|t| t.window.map(|w| (w.start, w.end)));
        }
        bands
    }
}

impl Band<'_> {
    // Tile clipping can turn a single polygon into a separate label in each tile.
    // Use one point in the widest interior span across the middle latitude. A
    // vertex average can fall outside an indented boundary or hug a dense arc.
    fn anchor(&self) -> Option<(f64, f64)> {
        let ring = &self.area.ring;
        let mut latitudes = ring.iter().map(|[_, y]| *y);
        let first = latitudes.next()?;
        let (lo, hi) = latitudes.fold((first, first), |(lo, hi), y| (lo.min(y), hi.max(y)));
        let lat = (lo + hi) * 0.5;
        let mut crossings = Vec::new();
        for [[x1, y1], [x2, y2]] in ring.as_slice().array_windows::<2>() {
            if (*y1 > lat) != (*y2 > lat) {
                crossings.push(x1 + (lat - y1) * (x2 - x1) / (y2 - y1));
            }
        }
        crossings.sort_by(f64::total_cmp);
        let [left, right] = crossings
            .as_chunks::<2>()
            .0
            .iter()
            .max_by(|[a, b], [c, d]| (b - a).total_cmp(&(d - c)))?;
        Some((lat, (left + right) * 0.5))
    }

    fn polygon(&self) -> AirspacePolygon {
        AirspacePolygon {
            exterior: self
                .area
                .ring
                .iter()
                .map(|&[lon, lat]| GeodeticPosition::wgs84(lat, lon, 0.0))
                .collect(),
            interiors: Vec::new(),
        }
    }

    fn summary(&self) -> String {
        format_alt_summary_exclusive(
            self.area.lower,
            self.area.upper,
            TerrainLimits::default(),
            CeilingSource::Defined,
        )
    }

    fn status(&self, now: i64, stale: bool) -> &'static str {
        if stale {
            "STALE"
        } else if self
            .times
            .iter()
            .any(|t| t.window.is_some_and(|w| w.active(now)))
        {
            "ACTIVE"
        } else if self.times.iter().any(|t| t.window.is_none()) {
            "CHECK NOTAM"
        } else {
            "SCHEDULED"
        }
    }

    fn primary(&self, now: i64) -> Option<&Occurrence<'_>> {
        self.times
            .iter()
            .find(|t| t.window.is_some_and(|w| w.active(now)))
            .or_else(|| self.times.first())
    }

    fn properties(&self, primary: &Occurrence<'_>, status: &str) -> Value {
        let lower = self.area.lower;
        let upper = self.area.upper;
        json!({
            "class":"TFR", "tfr_status":status,
            "ident":primary.listing.notam_id, "name":self.area.location,
            "lower_ft":lower.value_ft, "lower_datum":lower.datum.tag(),
            "upper_ft":upper.value_ft, "upper_datum":upper.datum.tag(),
            "lower_exclusive":lower.exclusive, "upper_exclusive":upper.exclusive,
        })
    }

    fn feature(&self, now: i64, stale: bool) -> Option<Value> {
        let properties = self.properties(self.primary(now)?, self.status(now, stale));
        Some(json!({
            "type":"Feature",
            "properties":properties,
            "geometry":{"type":"Polygon","coordinates":[self.area.ring]}
        }))
    }

    fn label(&self, now: i64, stale: bool) -> Option<Value> {
        let (lat, lon) = self.anchor()?;
        let first = self.primary(now)?;
        let status = self.status(now, stale);
        let label = format!(
            "TFR · {status}\n{}\n{}",
            self.summary(),
            window_text(first.window)
        );
        let mut properties = self.properties(first, status);
        properties
            .as_object_mut()?
            .insert("tfr_label".into(), json!(label));
        Some(json!({
            "type":"Feature",
            "properties":properties,
            "geometry":{"type":"Point","coordinates":[lon,lat]}
        }))
    }

    fn hit(&self, now: i64, stale: bool, center: (f64, f64)) -> Option<InspectedAirspaceHit> {
        let first = self.primary(now)?;
        let a = self.area;
        let status = self.status(now, stale);
        let primary = self.times.iter().filter(|t| t.window == first.window);
        let ids = primary
            .clone()
            .map(|t| t.listing.notam_id.as_str())
            .collect::<Vec<_>>();
        let agencies = primary
            .map(|t| t.listing.facility.as_str())
            .collect::<Vec<_>>();
        let notices = self
            .times
            .iter()
            .map(|t| {
                format!(
                    "FDC {} · {} · {}",
                    t.listing.notam_id,
                    t.listing.facility,
                    window_text(t.window)
                )
            })
            .collect::<Vec<_>>();
        let feature = self.feature(now, stale)?;
        Some(InspectedAirspaceHit {
            airspace_key: format!("TFR:{}:{}", first.listing.notam_id, a.label),
            ident: format!("FDC {}", ids.join(", ")),
            name: format!("{} · {}", a.location, first.listing.category),
            class_code: "TFR".to_owned(),
            local_type: status.to_owned(),
            lower_ft: a.lower.value_ft,
            upper_ft: a.upper.value_ft,
            lower_datum: a.lower.datum.tag().to_owned(),
            upper_datum: a.upper.datum.tag().to_owned(),
            lower_exclusive: a.lower.exclusive,
            upper_exclusive: a.upper.exclusive,
            lower_min_agl_ft: None,
            upper_min_agl_ft: None,
            altitude_summary: self.summary(),
            agency: agencies.join(" / "),
            hours: window_text(first.window),
            is_enroute_blanket: false,
            center_lat: center.0,
            center_lon: center.1,
            frequencies: Vec::new(),
            remarks: format!(
                "{}\n\nFAA graphic. Check the full NOTAM for conditions and exceptions.",
                notices.join("\n")
            ),
            cruise_table: None,
            outline_geojson: json!({"type":"FeatureCollection","features":[feature]}).to_string(),
        })
    }
}

fn window_text(window: Option<Window>) -> String {
    let Some(window) = window else {
        return "Check NOTAM".to_owned();
    };
    let Ok(start) = OffsetDateTime::from_unix_timestamp(window.start) else {
        return "Check NOTAM".to_owned();
    };
    let begin = date_time(start);
    match window
        .end
        .and_then(|t| OffsetDateTime::from_unix_timestamp(t).ok())
    {
        Some(end) if end.date() == start.date() => {
            format!("{begin}–{:02}:{:02}Z", end.hour(), end.minute())
        }
        Some(end) => format!("{begin}Z – {}Z", date_time(end)),
        None => format!("{begin}Z – UFN"),
    }
}

fn date_time(value: OffsetDateTime) -> String {
    let month = value.month().to_string();
    format!(
        "{} {} {:02}:{:02}",
        value.day(),
        month.get(..3).unwrap_or(&month).to_ascii_uppercase(),
        value.hour(),
        value.minute()
    )
}
