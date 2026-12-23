//! Restrictions at the many positions of a planned flight.

use std::collections::BTreeMap;

use flightdeck_map::airspace::query::{GeoBounds, InspectedAirspaceHit};
use flightdeck_map::airspace::tfr::TfrCatalog;

use super::NotamCoordinator;
use crate::model::{ClientTombstone, FusedNotam};
use crate::project::{may_describe_hits_in, outline_rings, point_in_ring, project_hits_at};

/// Restrictions near a route, answering like [`NotamCoordinator::hits_at`].
#[derive(Debug)]
pub struct RouteRestrictions<'a> {
    catalog: TfrCatalog,
    fused: BTreeMap<String, FusedNotam>,
    tombstones: &'a BTreeMap<String, ClientTombstone>,
    stale: (bool, bool),
    outlines: Vec<(GeoBounds, Vec<[f64; 2]>)>,
    /// Answers by time and by the outlines around the position. Describing a restriction costs far
    /// more than finding it, and a corridor meets the same one thousands of times.
    answers: BTreeMap<(i64, Vec<usize>), Vec<InspectedAirspaceHit>>,
}

impl NotamCoordinator {
    /// Restrictions that reach into `route`. Freshness is judged once, at `now_utc_s`.
    #[must_use]
    pub fn route_restrictions(&self, now_utc_s: i64, route: &GeoBounds) -> RouteRestrictions<'_> {
        let catalog = self.tfr_catalog.near(route);
        let mut fused = self.fused_map(now_utc_s);
        fused.retain(|_, entry| may_describe_hits_in(entry, &catalog, route));
        let outlines = catalog
            .rings_lon_lat()
            .map(<[[f64; 2]]>::to_vec)
            .chain(fused.values().flat_map(outline_rings))
            .map(|ring| {
                (
                    GeoBounds::around(ring.iter().map(|&[lon, lat]| (lat, lon))),
                    ring,
                )
            })
            .collect();
        RouteRestrictions {
            catalog,
            fused,
            tombstones: &self.tombstones,
            stale: self.stale_tfr_sources(now_utc_s),
            outlines,
            answers: BTreeMap::new(),
        }
    }
}

impl RouteRestrictions<'_> {
    /// Restrictions in effect or upcoming at `at_utc_s`, without map outlines.
    pub fn hits_at(&mut self, at_utc_s: i64, lat: f64, lon: f64) -> Vec<InspectedAirspaceHit> {
        let around: Vec<usize> = self
            .outlines
            .iter()
            .enumerate()
            .filter(|(_, (bounds, ring))| {
                bounds.contains(lat, lon) && point_in_ring(ring, lat, lon)
            })
            .map(|(place, _)| place)
            .collect();
        if around.is_empty() {
            return Vec::new();
        }
        let asked = (at_utc_s, around);
        if let Some(hits) = self.answers.get(&asked) {
            return hits.clone();
        }
        let mut hits = project_hits_at(
            &self.catalog,
            &self.fused,
            self.tombstones,
            at_utc_s,
            self.stale,
            (lat, lon),
        );
        for hit in &mut hits {
            hit.outline_geojson = String::new();
        }
        self.answers.insert(asked, hits.clone());
        hits
    }
}
