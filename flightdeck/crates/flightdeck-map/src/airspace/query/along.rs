//! Airspace crossed by a planned route.

use serde::{Deserialize, Serialize};

use super::{AirspacePmTilesIndex, AirspacePoint, DecodedAirspaceFeature, InspectedAirspaceHit};

/// Samples taken along a route, whatever its length.
const MAX_SAMPLES: usize = 400;

/// A stretch of the route inside one airspace, at any altitude.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirspaceCrossing {
    /// Stable airspace key.
    pub airspace_key: String,
    /// Display name.
    pub name: String,
    /// Single-token class such as `B`, `D`, `R` or `MOA`.
    pub class_code: String,
    /// Subtype, or for a temporary restriction whether it is in effect.
    pub local_type: String,
    /// Times of use, when published.
    pub hours: String,
    /// Published vertical limits as text.
    pub altitude_summary: String,
    /// Floor in feet; zero for the surface.
    pub floor_ft: i32,
    /// Ceiling in feet.
    pub ceiling_ft: i32,
    /// True when the floor is a height above the ground.
    pub floor_is_agl: bool,
    /// Controlling agency, when published.
    pub agency: String,
    /// Distance from departure at entry in nautical miles.
    pub start_nm: f64,
    /// Distance from departure at exit in nautical miles.
    pub end_nm: f64,
}

/// One position of the route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteSample {
    /// Distance from departure in nautical miles.
    pub distance_nm: f64,
    /// Latitude in degrees.
    pub lat_deg: f64,
    /// Longitude in degrees.
    pub lon_deg: f64,
}

/// Traces controlled and special-use airspace over or under the route, in order of entry.
///
/// `hits_at` answers with every airspace containing a sample. Class E and the en-route blankets
/// are left out: they cover nearly every route and change nothing a pilot does. Entry and exit are
/// as precise as the spacing of `route`.
pub fn trace_crossings(
    route: &[RouteSample],
    mut hits_at: impl FnMut(&RouteSample) -> Vec<InspectedAirspaceHit>,
) -> Vec<AirspaceCrossing> {
    let stride = route.len().div_ceil(MAX_SAMPLES).max(1);
    let last = route
        .last()
        .filter(|_| !(route.len() - 1).is_multiple_of(stride));
    let mut crossings: Vec<AirspaceCrossing> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for sample in route.iter().step_by(stride).chain(last) {
        let hits = hits_at(sample);
        let mut still_open = Vec::with_capacity(hits.len());
        for hit in hits.iter().filter(|hit| matters(hit)) {
            let known = open
                .iter()
                .copied()
                .find(|&index| crossings.get(index).is_some_and(|c| c.is_same(hit)));
            let index = known.unwrap_or(crossings.len());
            match crossings.get_mut(index) {
                Some(crossing) => crossing.end_nm = sample.distance_nm,
                None => crossings.push(AirspaceCrossing::entered(hit, sample.distance_nm)),
            }
            still_open.push(index);
        }
        open = still_open;
    }
    crossings
}

/// Reads charted airspace for consecutive route samples, decoding each covering tile once.
#[derive(Debug)]
pub struct RouteAirspaceReader<'a> {
    index: &'a mut AirspacePmTilesIndex,
    tile: Option<((u8, u32, u32), Vec<DecodedAirspaceFeature>)>,
}

impl<'a> RouteAirspaceReader<'a> {
    /// Reads from `index`.
    #[must_use]
    pub const fn new(index: &'a mut AirspacePmTilesIndex) -> Self {
        Self { index, tile: None }
    }

    /// Charted airspace containing the sample.
    pub fn hits_at(&mut self, sample: &RouteSample) -> Vec<InspectedAirspaceHit> {
        let Some(point) = AirspacePoint::new(sample.lat_deg, sample.lon_deg) else {
            return Vec::new();
        };
        self.load_covering_tile(point);
        self.tile
            .as_ref()
            .map(|(_, features)| point.nasr_hits(features))
            .unwrap_or_default()
    }

    fn load_covering_tile(&mut self, point: AirspacePoint) {
        let (min_zoom, max_zoom) = (self.index.header.min_zoom, self.index.header.max_zoom);
        for key @ (z, x, y) in point.tiles(min_zoom, max_zoom) {
            if self.tile.as_ref().is_some_and(|(held, _)| *held == key) {
                return;
            }
            if let Ok(features) = self.index.read_tile(z, x, y)
                && !features.is_empty()
            {
                self.tile = Some((key, features));
                return;
            }
        }
        self.tile = None;
    }
}

impl AirspaceCrossing {
    fn entered(hit: &InspectedAirspaceHit, distance_nm: f64) -> Self {
        Self {
            airspace_key: hit.airspace_key.clone(),
            name: hit.name.clone(),
            class_code: hit.class_code.clone(),
            local_type: hit.local_type.clone(),
            hours: hit.hours.clone(),
            altitude_summary: hit.altitude_summary.clone(),
            floor_ft: hit.lower_ft,
            ceiling_ft: hit.upper_ft,
            floor_is_agl: hit.lower_datum == "agl" || hit.lower_datum == "sfc",
            agency: hit.agency.clone(),
            start_nm: distance_nm,
            end_nm: distance_nm,
        }
    }

    fn is_same(&self, hit: &InspectedAirspaceHit) -> bool {
        self.airspace_key == hit.airspace_key
            && self.name == hit.name
            && self.floor_ft == hit.lower_ft
            && self.ceiling_ft == hit.upper_ft
    }
}

fn matters(hit: &InspectedAirspaceHit) -> bool {
    !hit.is_enroute_blanket
        && !matches!(
            hit.class_code.as_str(),
            "E" | "G" | "ARTCC" | "FIR" | "UIR" | "ADIZ"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(name: &str, class_code: &str, lower_ft: i32) -> InspectedAirspaceHit {
        InspectedAirspaceHit {
            airspace_key: name.to_owned(),
            ident: name.to_owned(),
            name: name.to_owned(),
            class_code: class_code.to_owned(),
            local_type: String::new(),
            lower_ft,
            upper_ft: 7_000,
            lower_datum: if lower_ft == 0 { "sfc" } else { "msl" }.to_owned(),
            upper_datum: "msl".to_owned(),
            lower_exclusive: false,
            upper_exclusive: false,
            lower_min_agl_ft: None,
            upper_min_agl_ft: None,
            altitude_summary: String::new(),
            agency: String::new(),
            hours: String::new(),
            is_enroute_blanket: false,
            center_lat: 0.0,
            center_lon: 0.0,
            frequencies: Vec::new(),
            remarks: String::new(),
            cruise_table: None,
            outline_geojson: String::new(),
        }
    }

    fn route(points: usize) -> Vec<RouteSample> {
        (0..points)
            .map(|nm| RouteSample {
                distance_nm: nm as f64,
                lat_deg: 40.0,
                lon_deg: -74.0,
            })
            .collect()
    }

    fn spans(crossings: &[AirspaceCrossing]) -> Vec<(&str, f64, f64)> {
        crossings
            .iter()
            .map(|c| (c.name.as_str(), c.start_nm, c.end_nm))
            .collect()
    }

    #[test]
    fn overlapping_sectors_become_one_span_each() {
        let crossings = trace_crossings(&route(11), |s| {
            let mut hits = vec![hit("CORE", "B", 0)];
            hits.retain(|_| s.distance_nm <= 4.0);
            if (2.0..=8.0).contains(&s.distance_nm) {
                hits.push(hit("SHELF", "B", 3_000));
            }
            hits
        });
        assert_eq!(spans(&crossings), [("CORE", 0.0, 4.0), ("SHELF", 2.0, 8.0)]);
        assert!(crossings[0].floor_is_agl);
        assert!(!crossings[1].floor_is_agl);
    }

    #[test]
    fn leaving_and_re_entering_makes_two_spans() {
        let crossings = trace_crossings(&route(10), |s| {
            let inside = s.distance_nm < 3.0 || s.distance_nm > 6.0;
            inside.then(|| hit("DELTA", "D", 0)).into_iter().collect()
        });
        assert_eq!(
            spans(&crossings),
            [("DELTA", 0.0, 2.0), ("DELTA", 7.0, 9.0)]
        );
    }

    #[test]
    fn class_e_and_blankets_are_not_reported() {
        let mut blanket = hit("ZNY", "A", 0);
        blanket.is_enroute_blanket = true;
        let crossings = trace_crossings(&route(3), |_| vec![hit("E5", "E", 700), blanket.clone()]);
        assert_eq!(crossings, []);
    }

    #[test]
    fn a_long_route_still_reports_its_last_sample() {
        let mut seen = 0_usize;
        let crossings = trace_crossings(&route(1_002), |_| {
            seen = seen.wrapping_add(1);
            vec![hit("WIDE", "R", 0)]
        });
        assert!(seen <= MAX_SAMPLES + 1, "{seen}");
        assert_eq!(spans(&crossings), [("WIDE", 0.0, 1_001.0)]);
        assert_eq!(trace_crossings(&[], |_| Vec::new()), []);
    }
}
