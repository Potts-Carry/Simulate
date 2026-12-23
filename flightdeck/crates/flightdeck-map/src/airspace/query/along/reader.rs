//! Airspace at many positions of one route, read from the installed archive.

use std::collections::BTreeMap;

use flightbag_core::CommIndex;

use super::super::{AirspacePmTilesIndex, AirspacePoint, DecodedAirspaceFeature, GeoBounds};
use super::{InspectedAirspaceHit, RouteSample, is_acted_on, is_restriction};

type Tile = (u8, u32, u32);

/// Reads charted airspace for the positions of a route, decoding each covering tile once.
///
/// It answers through the same rules as an inspection of a single point, so the profile and the
/// airspace sheet cannot give different limits for one place.
#[derive(Debug)]
pub struct RouteAirspaceReader<'a> {
    index: &'a mut AirspacePmTilesIndex,
    comms: Option<&'a CommIndex>,
    /// Tiles looked at, `None` for those the archive has nothing in.
    tiles: BTreeMap<Tile, Option<HeldTile>>,
}

#[derive(Debug)]
struct HeldTile {
    features: Vec<BoundedFeature>,
    /// Answers by the features they were made from. Describing a hit costs far more than finding
    /// it, and the same sectors are met again on every line of a corridor.
    answers: BTreeMap<Vec<usize>, Vec<InspectedAirspaceHit>>,
}

#[derive(Debug)]
struct BoundedFeature {
    feature: DecodedAirspaceFeature,
    bounds: GeoBounds,
}

impl BoundedFeature {
    fn new(feature: DecodedAirspaceFeature) -> Self {
        let corners = feature
            .volume
            .polygons
            .iter()
            .flat_map(|polygon| &polygon.exterior)
            .map(|corner| (corner.latitude_deg, corner.longitude_deg));
        Self {
            bounds: GeoBounds::around(corners),
            feature,
        }
    }

    fn may_contain(&self, sample: &RouteSample) -> bool {
        self.bounds.contains(sample.lat_deg, sample.lon_deg)
    }
}

impl<'a> RouteAirspaceReader<'a> {
    /// Reads from `index`, with operating hours from `comms` where the chart leaves them out.
    #[must_use]
    pub const fn new(index: &'a mut AirspacePmTilesIndex, comms: Option<&'a CommIndex>) -> Self {
        Self {
            index,
            comms,
            tiles: BTreeMap::new(),
        }
    }

    /// Charted airspace containing the sample, without the kinds a route is not checked for and
    /// without map outlines.
    pub fn hits_at(&mut self, sample: &RouteSample) -> Vec<InspectedAirspaceHit> {
        self.look(sample, |_| true)
    }

    /// Prohibited areas containing the sample.
    pub fn restrictions_at(&mut self, sample: &RouteSample) -> Vec<InspectedAirspaceHit> {
        self.look(sample, is_restriction)
    }

    fn look(
        &mut self,
        sample: &RouteSample,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Vec<InspectedAirspaceHit> {
        let Some(point) = AirspacePoint::new(sample.lat_deg, sample.lon_deg) else {
            return Vec::new();
        };
        let comms = self.comms;
        let Some(tile) = self.covering_tile(point) else {
            return Vec::new();
        };
        let Some(Some(held)) = self.tiles.get_mut(&tile) else {
            return Vec::new();
        };
        let containing: Vec<usize> = held
            .features
            .iter()
            .enumerate()
            .filter(|(_, held)| {
                held.may_contain(sample)
                    && is_wanted(held.feature.volume.classification.class_code())
                    && point.is_inside(&held.feature)
            })
            .map(|(place, _)| place)
            .collect();
        if containing.is_empty() {
            return Vec::new();
        }
        if let Some(hits) = held.answers.get(&containing) {
            return hits.clone();
        }
        let found = containing
            .iter()
            .filter_map(|&place| held.features.get(place))
            .map(|held| &held.feature);
        let mut hits = point.merged_hits(found, comms, Vec::new());
        for hit in &mut hits {
            // Long, different at every position, and of no use beside a map.
            hit.outline_geojson = String::new();
        }
        held.answers.insert(containing, hits.clone());
        hits
    }

    /// The most detailed tile with airspace over the point, as an inspection of the point uses it.
    fn covering_tile(&mut self, point: AirspacePoint) -> Option<Tile> {
        let (min_zoom, max_zoom) = (self.index.header.min_zoom, self.index.header.max_zoom);
        point
            .tiles(min_zoom, max_zoom)
            .find(|&tile| self.holds_airspace(tile))
    }

    fn holds_airspace(&mut self, tile @ (z, x, y): Tile) -> bool {
        if let Some(held) = self.tiles.get(&tile) {
            return held.is_some();
        }
        let features = self.index.read_tile(z, x, y).unwrap_or_default();
        let held = (!features.is_empty()).then(|| HeldTile {
            features: features
                .into_iter()
                .filter(|feature| {
                    !feature.is_enroute_blanket
                        && is_acted_on(feature.volume.classification.class_code())
                })
                .map(BoundedFeature::new)
                .collect(),
            answers: BTreeMap::new(),
        });
        let holds = held.is_some();
        self.tiles.insert(tile, held);
        holds
    }
}
