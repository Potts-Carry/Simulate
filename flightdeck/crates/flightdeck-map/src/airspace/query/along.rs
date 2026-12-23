//! Airspace crossed by a planned route.

use serde::{Deserialize, Serialize};

use super::{AirspacePmTilesIndex, AirspacePoint, DecodedAirspaceFeature, InspectedAirspaceHit};

/// Longest distance between two looks at the chart, so that a small area is not stepped over.
const STEP_NM: f64 = 0.25;

/// Looks taken along a route at most. Beyond 500 NM the steps grow instead.
const MAX_STEPS: f64 = 2_000.0;

/// Halvings of a step to find where an airspace begins or ends, to within about 50 ft.
const BOUNDARY_HALVINGS: usize = 5;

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
/// `hits_at` answers with every airspace containing a position. Class E and the en-route blankets
/// are left out: they cover nearly every route and change nothing a pilot does. Neighbouring
/// sectors meet without a gap, because each boundary is searched for between two looks.
pub fn trace_crossings(
    route: &[RouteSample],
    mut hits_at: impl FnMut(&RouteSample) -> Vec<InspectedAirspaceHit>,
) -> Vec<AirspaceCrossing> {
    let (Some(first), Some(last)) = (route.first(), route.last()) else {
        return Vec::new();
    };
    let length_nm = last.distance_nm - first.distance_nm;
    let steps = (length_nm / STEP_NM).ceil().clamp(1.0, MAX_STEPS) as usize;
    let mut crossings: Vec<AirspaceCrossing> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut previous: Option<RouteSample> = None;
    for step in 0..=steps {
        let distance_nm = first.distance_nm + length_nm * step as f64 / steps as f64;
        let Some(sample) = position_at(route, distance_nm) else {
            continue;
        };
        let hits: Vec<_> = hits_at(&sample).into_iter().filter(matters).collect();
        let mut still_open = Vec::with_capacity(hits.len());
        for hit in &hits {
            let known = open
                .iter()
                .copied()
                .find(|&index| crossings.get(index).is_some_and(|c| c.is_same(hit)));
            let index = known.unwrap_or(crossings.len());
            match crossings.get_mut(index) {
                Some(crossing) => crossing.end_nm = sample.distance_nm,
                None => {
                    let mut crossing = AirspaceCrossing::entered(hit, sample.distance_nm);
                    if let Some(outside) = previous {
                        crossing.start_nm =
                            boundary_nm(route, &sample, &outside, |s| crossing.holds(&hits_at(s)));
                    }
                    crossings.push(crossing);
                }
            }
            still_open.push(index);
        }
        for index in open.iter().filter(|index| !still_open.contains(index)) {
            if let (Some(crossing), Some(inside)) = (crossings.get_mut(*index), previous) {
                crossing.end_nm =
                    boundary_nm(route, &inside, &sample, |s| crossing.holds(&hits_at(s)));
            }
        }
        open = still_open;
        previous = Some(sample);
    }
    crossings
}

/// Position on the route, straight in latitude and longitude between its points.
fn position_at(route: &[RouteSample], distance_nm: f64) -> Option<RouteSample> {
    let after = route.partition_point(|point| point.distance_nm < distance_nm);
    let Some(next) = route.get(after) else {
        return route.last().copied();
    };
    let Some(before) = after.checked_sub(1).and_then(|index| route.get(index)) else {
        return Some(*next);
    };
    let part = (distance_nm - before.distance_nm) / (next.distance_nm - before.distance_nm);
    // The short way round, also across the antimeridian.
    let turn = (next.lon_deg - before.lon_deg + 540.0).rem_euclid(360.0) - 180.0;
    Some(RouteSample {
        distance_nm,
        lat_deg: before.lat_deg + (next.lat_deg - before.lat_deg) * part,
        lon_deg: (before.lon_deg + turn * part + 540.0).rem_euclid(360.0) - 180.0,
    })
}

/// Distance of the boundary between a position inside an airspace and one outside of it.
///
/// Answers with the outside of the last interval, so that a crossing is never drawn too short.
fn boundary_nm(
    route: &[RouteSample],
    inside: &RouteSample,
    outside: &RouteSample,
    mut is_inside: impl FnMut(&RouteSample) -> bool,
) -> f64 {
    let (mut inside_nm, mut outside_nm) = (inside.distance_nm, outside.distance_nm);
    for _ in 0..BOUNDARY_HALVINGS {
        let middle_nm = f64::midpoint(inside_nm, outside_nm);
        if position_at(route, middle_nm).is_some_and(|sample| is_inside(&sample)) {
            inside_nm = middle_nm;
        } else {
            outside_nm = middle_nm;
        }
    }
    outside_nm
}

/// Reads charted airspace for consecutive route samples, decoding each covering tile once.
#[derive(Debug)]
pub struct RouteAirspaceReader<'a> {
    index: &'a mut AirspacePmTilesIndex,
    tile: Option<((u8, u32, u32), Vec<DecodedAirspaceFeature>)>,
    /// The last answer with the features it was made from. Most looks are inside the same
    /// airspace as the one before, and describing a hit costs far more than finding it.
    answered: Option<(Vec<usize>, Vec<InspectedAirspaceHit>)>,
}

impl<'a> RouteAirspaceReader<'a> {
    /// Reads from `index`.
    #[must_use]
    pub const fn new(index: &'a mut AirspacePmTilesIndex) -> Self {
        Self {
            index,
            tile: None,
            answered: None,
        }
    }

    /// Charted airspace containing the sample.
    pub fn hits_at(&mut self, sample: &RouteSample) -> Vec<InspectedAirspaceHit> {
        let Some(point) = AirspacePoint::new(sample.lat_deg, sample.lon_deg) else {
            return Vec::new();
        };
        self.load_covering_tile(point);
        let Some((_, features)) = &self.tile else {
            return Vec::new();
        };
        let containing = point.containing(features);
        if let Some((known, hits)) = &self.answered
            && *known == containing
        {
            return hits.clone();
        }
        let hits = point.nasr_hits(features);
        self.answered = Some((containing, hits.clone()));
        hits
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
                self.answered = None;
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

    fn holds(&self, hits: &[InspectedAirspaceHit]) -> bool {
        hits.iter().any(|hit| self.is_same(hit))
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

    fn tenths(distance_nm: f64) -> f64 {
        (distance_nm * 10.0).round() / 10.0
    }

    fn spans(crossings: &[AirspaceCrossing]) -> Vec<(&str, f64, f64)> {
        crossings
            .iter()
            .map(|c| (c.name.as_str(), tenths(c.start_nm), tenths(c.end_nm)))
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
            [("DELTA", 0.0, 3.0), ("DELTA", 6.0, 9.0)]
        );
    }

    #[test]
    fn neighbouring_sectors_meet() {
        let crossings = trace_crossings(&route(6), |s| {
            let name = if s.distance_nm < 2.6 {
                "INNER"
            } else {
                "OUTER"
            };
            vec![hit(name, "B", 0)]
        });
        assert_eq!(
            spans(&crossings),
            [("INNER", 0.0, 2.6), ("OUTER", 2.6, 5.0)]
        );
        assert!(crossings[0].end_nm >= crossings[1].start_nm);
        assert!(crossings[0].end_nm - crossings[1].start_nm < 0.02);
    }

    #[test]
    fn an_area_between_two_route_points_is_found() {
        let crossings = trace_crossings(&route(3), |s| {
            let inside = (1.3..1.6).contains(&s.distance_nm);
            inside.then(|| hit("SMALL", "P", 0)).into_iter().collect()
        });
        assert_eq!(spans(&crossings), [("SMALL", 1.3, 1.6)]);
    }

    #[test]
    fn positions_cross_the_antimeridian_the_short_way() {
        let ends = [(0.0, 179.5), (60.0, -179.5)].map(|(distance_nm, lon_deg)| RouteSample {
            distance_nm,
            lat_deg: 0.0,
            lon_deg,
        });
        let quarter = position_at(&ends, 15.0).map(|sample| sample.lon_deg);
        assert_eq!(quarter, Some(179.75));
        let beyond = position_at(&ends, 45.0).map(|sample| sample.lon_deg);
        assert_eq!(beyond, Some(-179.75));
    }

    #[test]
    fn class_e_and_blankets_are_not_reported() {
        let mut blanket = hit("ZNY", "A", 0);
        blanket.is_enroute_blanket = true;
        let crossings = trace_crossings(&route(3), |_| vec![hit("E5", "E", 700), blanket.clone()]);
        assert_eq!(crossings, []);
    }

    #[test]
    fn a_long_route_is_looked_at_a_limited_number_of_times() {
        let mut seen = 0_usize;
        let crossings = trace_crossings(&route(1_002), |_| {
            seen = seen.wrapping_add(1);
            vec![hit("WIDE", "R", 0)]
        });
        assert!(seen as f64 <= MAX_STEPS + 1.0, "{seen}");
        assert_eq!(spans(&crossings), [("WIDE", 0.0, 1_001.0)]);
        assert_eq!(trace_crossings(&[], |_| Vec::new()), []);
    }
}
