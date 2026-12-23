//! Wind barbs as map geometry.
//!
//! The barbs are lines in geographic coordinates sized for the visible map, so they come from the
//! same forecast as the nav log and need no symbol images.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::aloft::{AloftSeries, SampleAltitude};

#[cfg(test)]
mod tests;

/// Barbs across the wider side of the visible map, at least.
const COLUMNS: f64 = 9.0;
/// Barbs drawn at most.
const MAX_BARBS: usize = 400;
/// Shaft length as a part of the wider side, so that a barb has one size on screen at every zoom.
const SHAFT: f64 = 0.025;

/// The visible map and what to show on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarbQuery {
    /// Western edge in degrees.
    pub west: f64,
    /// Southern edge in degrees.
    pub south: f64,
    /// Eastern edge in degrees.
    pub east: f64,
    /// Northern edge in degrees.
    pub north: f64,
    /// Altitude in feet.
    pub altitude_ft: f64,
    /// Time in Unix seconds.
    pub at_unix: i64,
}

/// GeoJSON of the barbs in view. Points outside the forecast are left out.
///
/// Features carry `part`: `line` for shafts and feathers, `pennant` for 50 kt triangles, `calm`
/// for winds under 3 kt and `label` for the speed and temperature.
#[must_use]
pub fn wind_barbs(query: &BarbQuery, winds: &AloftSeries) -> Value {
    let step = grid_step(query);
    let size_deg = wider_side(query) * SHAFT;
    let mut features = Vec::new();
    let mut drawn = 0_usize;
    if step.is_finite() && step > 0.0 {
        let altitude = SampleAltitude::as_flown(query.altitude_ft);
        for lat in multiples(query.south, query.north, step) {
            for lon in multiples(query.west, query.east, step) {
                let Some(air) = winds.sample(lat, lon, altitude, query.at_unix) else {
                    continue;
                };
                if drawn >= MAX_BARBS {
                    break;
                }
                drawn = drawn.wrapping_add(1);
                let barb = Barb {
                    lat,
                    lon,
                    from_rad: air.from_true_deg().to_radians(),
                    size_deg,
                };
                barb.draw(air.speed_kt(), &mut features);
                features.push(feature(
                    "label",
                    &json!({ "type": "Point", "coordinates": barb.label_position() }),
                    &format!("{:.0} kt  {:+.0}°", air.speed_kt(), air.temperature_c),
                ));
            }
        }
    }
    json!({ "type": "FeatureCollection", "features": features })
}

struct Barb {
    lat: f64,
    lon: f64,
    /// Direction the wind comes from; the shaft points there.
    from_rad: f64,
    size_deg: f64,
}

impl Barb {
    fn draw(&self, speed_kt: f64, features: &mut Vec<Value>) {
        let mut fives = (speed_kt / 5.0).round();
        if speed_kt < 3.0 {
            features.push(feature(
                "calm",
                &json!({ "type": "Point", "coordinates": [self.lon, self.lat] }),
                "",
            ));
            return;
        }
        let mut lines = vec![vec![self.at(0.0, 0.0), self.at(1.0, 0.0)]];
        // Feathers sit on the right of the shaft seen from the station, which is the northern
        // hemisphere's low-pressure side.
        let side = if self.lat < 0.0 { -1.0 } else { 1.0 };
        let mut along = 1.0;
        while fives >= 10.0 {
            let ring = vec![
                self.at(along, 0.0),
                self.at(along - 0.04, 0.36 * side),
                self.at(along - 0.18, 0.0),
                self.at(along, 0.0),
            ];
            features.push(feature(
                "pennant",
                &json!({ "type": "Polygon", "coordinates": [ring] }),
                "",
            ));
            along -= 0.22;
            fives -= 10.0;
        }
        while fives >= 2.0 {
            lines.push(vec![
                self.at(along, 0.0),
                self.at(along + 0.12, 0.36 * side),
            ]);
            along -= 0.14;
            fives -= 2.0;
        }
        if fives >= 1.0 {
            // A single short feather stands off the end so that it is not read as a long one.
            let along = along.min(0.86);
            lines.push(vec![
                self.at(along, 0.0),
                self.at(along + 0.06, 0.18 * side),
            ]);
        }
        features.push(feature(
            "line",
            &json!({ "type": "MultiLineString", "coordinates": lines }),
            "",
        ));
    }

    /// Middle of the label, on the far side of the station from the shaft. Text is wider than it
    /// is high, so it stands further off to the side than above or below.
    fn label_position(&self) -> [f64; 2] {
        let (sin, cos) = self.from_rad.sin_cos();
        self.on_screen(-1.1 * sin, -0.6 * cos)
    }

    /// Longitude and latitude of a point `along` the shaft and `right` of it, in shaft lengths.
    fn at(&self, along: f64, right: f64) -> [f64; 2] {
        let (sin, cos) = self.from_rad.sin_cos();
        let north = along * cos - right * sin;
        let east = along * sin + right * cos;
        self.on_screen(east, north)
    }

    /// Longitude and latitude of a point some shaft lengths east and north of the station.
    fn on_screen(&self, east: f64, north: f64) -> [f64; 2] {
        // Mercator stretches latitude like longitude, so equal screen lengths are shorter in
        // degrees of latitude.
        [
            self.lon + east * self.size_deg,
            self.lat + north * self.size_deg * self.lat.to_radians().cos(),
        ]
    }
}

fn wider_side(query: &BarbQuery) -> f64 {
    (query.east - query.west).max(query.north - query.south)
}

/// Spacing in degrees: at most the wider side over [`COLUMNS`], on a 1-2-5 scale so that barbs keep
/// their places while the map moves.
fn grid_step(query: &BarbQuery) -> f64 {
    let widest = wider_side(query) / COLUMNS;
    let decade = 10_f64.powf(widest.log10().floor());
    let scale = [5.0, 2.0]
        .into_iter()
        .find(|scale| scale * decade <= widest)
        .unwrap_or(1.0);
    scale * decade
}

fn multiples(from: f64, to: f64, step: f64) -> impl Iterator<Item = f64> {
    let first = (from / step).ceil() as i64;
    let last = (to / step).floor() as i64;
    (first..=last).map(move |index| index as f64 * step)
}

fn feature(part: &str, geometry: &Value, label: &str) -> Value {
    json!({
        "type": "Feature",
        "properties": { "part": part, "label": label },
        "geometry": geometry,
    })
}
