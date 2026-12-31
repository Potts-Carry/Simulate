//! Receiver-only areas reuse the same anchors, schedule styling and inspection
//! footprints as the FAA layer. They are never catalog downloads or cache entries.
use super::{Area, Band, Listing, Occurrence, Window, window_text};
use crate::airspace::query::{InspectedAirspaceHit, geom::point_in_polygons};
use flightbag_core::VerticalLimit;
use serde_json::{Value, json};
/// A single received restriction volume with optional UTC limits.
#[derive(Clone, Debug)]
pub struct BroadcastArea {
    area: Area,
    /// Explicit start in UTC seconds when supplied.
    pub start: Option<i64>,
    /// Explicit end in UTC seconds when supplied.
    pub end: Option<i64>,
}

impl BroadcastArea {
    /// Construct a band from a validated closed ring and original altitude references.
    #[must_use]
    pub fn new(
        ring: Vec<[f64; 2]>,
        lower: VerticalLimit,
        upper: VerticalLimit,
        start: Option<i64>,
        end: Option<i64>,
    ) -> Self {
        Self {
            area: Area {
                ring,
                lower,
                upper,
                label: String::new(),
                location: "FIS-B".into(),
                schedules: None,
            },
            start,
            end,
        }
    }

    fn band<'a>(&'a self, listing: &'a Listing) -> Band<'a> {
        let window = self.start.zip(self.end).map(|(start, end)| Window {
            start,
            end: Some(end),
        });
        Band {
            area: &self.area,
            times: vec![Occurrence { listing, window }],
        }
    }

    /// Exact band and UTC window description for receiver rows and map hits.
    #[must_use]
    pub fn description(&self) -> String {
        let limits = super::limits_in_words(self.area.lower, self.area.upper);
        let validity = self.start.zip(self.end).map_or_else(
            || "Validity unknown".to_owned(),
            |(start, end)| {
                window_text(Some(Window {
                    start,
                    end: Some(end),
                }))
            },
        );
        format!("{limits} · {validity}")
    }

    /// Original lower and upper limits, including their reference datums.
    #[must_use]
    pub const fn limits(&self) -> (VerticalLimit, VerticalLimit) {
        (self.area.lower, self.area.upper)
    }

    /// Polygon and interior callout with broadcast provenance.
    #[must_use]
    pub fn features(&self, id: &str, now: i64, annotations: &str) -> Vec<Value> {
        let listing = listing(id);
        let band = self.band(&listing);
        let label = format!(
            "FIS-B · {}\n{}{annotations}",
            band.status(now, false),
            self.description()
        );
        let mut features = Vec::new();
        for (mut feature, point) in band
            .feature(now, false)
            .map(|v| (v, false))
            .into_iter()
            .chain(band.label(now, false).map(|v| (v, true)))
        {
            if let Some(properties) = feature.get_mut("properties").and_then(Value::as_object_mut) {
                properties.insert("source".into(), json!("FIS-B"));
                properties.insert("start_utc_s".into(), json!(self.start));
                properties.insert("end_utc_s".into(), json!(self.end));
                if point {
                    properties.insert("tfr_label".into(), json!(label));
                }
            }
            features.push(feature);
        }
        features
    }

    /// Inspect the same closed footprint without claiming FAA internet provenance.
    #[must_use]
    pub fn hit(&self, id: &str, now: i64, lat: f64, lon: f64) -> Option<InspectedAirspaceHit> {
        let listing = listing(id);
        let band = self.band(&listing);
        if !point_in_polygons(&[band.polygon()], lat, lon) {
            return None;
        }
        let mut hit = band.hit(now, false, band.anchor()?)?;
        hit.ident = id.to_owned();
        hit.name = "FIS-B · Flight restriction".into();
        hit.hours = self.description();
        hit.remarks = "FIS-B · Check the full NOTAM".into();
        Some(hit)
    }
}

fn listing(id: &str) -> Listing {
    Listing {
        notam_id: id.to_owned(),
        facility: "FIS-B".into(),
        category: "TFR".into(),
        mod_abs_time: String::new(),
    }
}
