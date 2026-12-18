//! Join the buffered Flightbag fragments that a pick or catalog result spans.
//! Only the initial tile decides membership and vertical limits.

use std::collections::BTreeSet;

use flightbag_core::AirspacePolygon;
use i_overlay::{core::fill_rule::FillRule, float::simplify::SimplifyShape};
use world_core::GeodeticPosition;

use super::super::pmtiles::{DecodedAirspaceFeature, mercator_position};
use super::geom::mercator;

type Tile = (u8, u32, u32);

// A damaged or continental feature must not trigger an archive-wide range scan.
const MAX_OUTLINE_TILES: usize = 32;

// Flightbag clips to [-64, 4160] in a 4096-unit tile before scaling the extent.
// A complete feature ending inside that buffer needs no adjacent fetch.
const TILE_BUFFER: f64 = 64.0 / 4096.0;

/// Adjacent tile requests shared by the offline reader and the browser range reader.
pub struct AirspaceOutlineTiles {
    visited: BTreeSet<Tile>,
    sectors: Vec<Sector>,
}

struct Sector {
    feature: DecodedAirspaceFeature,
    covered: BTreeSet<Tile>,
    needed: BTreeSet<Tile>,
}

impl AirspaceOutlineTiles {
    pub(super) fn new(tile: Tile, features: Vec<DecodedAirspaceFeature>) -> Self {
        let sectors = features
            .into_iter()
            .map(|feature| Sector::new(tile, feature))
            .collect();
        Self {
            visited: BTreeSet::from([tile]),
            sectors,
        }
    }

    /// The next (zoom, x, y) to load, if any seam is still open.
    #[must_use]
    pub fn next_tile(&self) -> Option<Tile> {
        if self.visited.len() >= MAX_OUTLINE_TILES {
            return None;
        }
        self.sectors
            .iter()
            .find_map(|s| s.needed.difference(&self.visited).next().copied())
    }

    /// Supplies the requested tile. Pass an empty vector when a range is unavailable.
    pub fn extend(&mut self, tile: Tile, features: Vec<DecodedAirspaceFeature>) {
        if !self.visited.insert(tile) {
            return;
        }
        for fragment in features {
            for sector in &mut self.sectors {
                if sector.needed.is_empty() || !same_primitive(&sector.feature, &fragment) {
                    continue;
                }
                sector.needed.extend(neighbors(tile, &fragment));
                sector.covered.insert(tile);
                sector
                    .feature
                    .volume
                    .polygons
                    .extend(fragment.volume.polygons);
                break;
            }
        }
    }

    /// Assembles each selected primitive independently. Missing fragments suppress
    /// its highlight so that no straight tile edge can be read as a boundary.
    #[must_use]
    pub fn finish(self) -> Vec<DecodedAirspaceFeature> {
        self.sectors.into_iter().map(Sector::finish).collect()
    }
}

impl Sector {
    fn new(tile: Tile, mut feature: DecodedAirspaceFeature) -> Self {
        let mut needed = neighbors(tile, &feature);
        if feature.is_enroute_blanket && !needed.is_empty() {
            // Continental zones can span thousands of tiles. A partial zone
            // would show a false boundary along every clipped edge.
            feature.volume.polygons.clear();
            needed.clear();
        }
        Self {
            feature,
            covered: BTreeSet::from([tile]),
            needed,
        }
    }

    fn finish(mut self) -> DecodedAirspaceFeature {
        let polygons = &mut self.feature.volume.polygons;
        if !self.needed.is_subset(&self.covered) {
            polygons.clear();
        } else if self.covered.len() > 1 {
            *polygons = union(polygons);
        }
        self.feature
    }
}

fn same_primitive(a: &DecodedAirspaceFeature, b: &DecodedAirspaceFeature) -> bool {
    a.feature_id == b.feature_id
        && a.raw_airspace_key == b.raw_airspace_key
        && a.part == b.part
        && a.volume.classification == b.volume.classification
        && a.volume.ident == b.volume.ident
        && a.volume.name == b.volume.name
        && a.volume.lower == b.volume.lower
        && a.volume.upper == b.volume.upper
        && a.sector_ceiling() == b.sector_ceiling()
        && a.ceiling_source == b.ceiling_source
        && a.terrain_limits == b.terrain_limits
}

fn neighbors((z, x, y): Tile, feature: &DecodedAirspaceFeature) -> BTreeSet<Tile> {
    let mut tiles = BTreeSet::new();
    let size = 1_u32 << z.min(20);
    for p in feature.volume.polygons.iter().flat_map(|p| &p.exterior) {
        let [u, v] = mercator(p.longitude_deg, p.latitude_deg).map(|a| a * f64::from(size));
        for (d, dx, dy) in [
            (f64::from(x) - u, -1, 0),
            (u - f64::from(x) - 1., 1, 0),
            (f64::from(y) - v, 0, -1),
            (v - f64::from(y) - 1., 0, 1),
        ] {
            if d >= TILE_BUFFER - 1e-8
                && let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                && nx < size
                && ny < size
            {
                tiles.insert((z, nx, ny));
            }
        }
    }
    tiles
}

fn project(ring: &[GeodeticPosition]) -> Vec<[f64; 2]> {
    ring.iter()
        .map(|p| mercator(p.longitude_deg, p.latitude_deg))
        .collect()
}

fn positions(ring: Vec<[f64; 2]>) -> Vec<GeodeticPosition> {
    ring.into_iter().map(mercator_position).collect()
}

fn union(polygons: &[AirspacePolygon]) -> Vec<AirspacePolygon> {
    // MVT exterior rings have consistent winding and holes have the opposite
    // winding. Nonzero fill keeps the overlapping buffer covered exactly once.
    let contours: Vec<_> = polygons
        .iter()
        .flat_map(|p| std::iter::once(&p.exterior).chain(&p.interiors))
        .map(|ring| project(ring))
        .collect();
    contours
        .simplify_shape(FillRule::NonZero)
        .into_iter()
        .filter_map(|shape| {
            let mut rings = shape.into_iter();
            Some(AirspacePolygon {
                exterior: positions(rings.next()?),
                interiors: rings.map(positions).collect(),
            })
        })
        .collect()
}
