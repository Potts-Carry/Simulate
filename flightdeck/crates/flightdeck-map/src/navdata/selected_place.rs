//! What the map shows at the place that the pilot has selected, whatever the map draws of that place itself: the zoom
//! and the filters of the map may leave the place out.

use flightdeck_ownship::planet::PlanetaryReference;
use great_circle::LatLon;

use super::NavdataStore;
use super::builtin_airports::record_to_nav_point;
use super::geojson::{EMPTY_FEATURE_COLLECTION, build_selected_place_geojson};
use super::simwpt::{CATEGORY_BIT_ALL, NavPointRecord};
use super::sprites::render_aero_sprite_rgba;
use super::symbology::layout::circular_detail_symbol_id;
use super::symbology::{
    AeroChartStyle, ClassifiedNavFeature, classify_record, is_legacy_vot_record, lookup_airport,
    planetary_sites,
};

/// How far a symbol may lie from the place under its name. The databases differ by less for the same airport, and two
/// places of one name are farther apart.
const SAME_PLACE_M: f64 = 2_000.0;

/// The size of the sign on the map. It is the same at every zoom.
pub(super) const SIGN_SCALE: f64 = 1.05;
/// The size of the name below the sign, in points.
pub(super) const NAME_SIZE: f64 = 12.5;
/// The room between the sign and the name, in points.
const NAME_GAP: f64 = 1.0;

/// The sign of the selected place, with the distance from its middle to the name.
pub(super) struct Sign {
    /// The name of the picture, without the prefix of the host.
    pub(super) icon: String,
    /// From the middle of the sign down to the name, in sizes of the name.
    pub(super) name_offset: f64,
}

impl Sign {
    fn of(symbol: &str) -> Option<Self> {
        let icon = format!("selected:{symbol}");
        let picture = render_aero_sprite_rgba(&icon, 1.0)?;
        let middle = f64::from(picture.height) / 2.0;
        let width = usize::try_from(picture.width).ok()?.checked_mul(4)?;
        let below = picture
            .rgba
            .chunks_exact(width)
            .rposition(|row| row.iter().skip(3).step_by(4).any(|opacity| *opacity > 127))?;
        let reach = below as f64 + 1.0 - middle;
        Some(Self {
            icon,
            name_offset: reach.mul_add(SIGN_SCALE, NAME_GAP) / NAME_SIZE,
        })
    }
}

/// A selected place as the map shows it.
pub(super) struct SelectedPlace {
    /// Where it is. This is the place of its symbol, which can differ a little from what the pilot has selected.
    pub(super) position: LatLon,
    /// The name below the sign, or nothing for a spot of the map.
    pub(super) name: String,
    pub(super) sign: Sign,
    /// The sign for a map that is so close that it shows the runways of an airport.
    pub(super) close_sign: Sign,
    pub(super) feature: Option<ClassifiedNavFeature>,
}

impl SelectedPlace {
    fn new(position: LatLon, ident: &str, feature: Option<ClassifiedNavFeature>) -> Option<Self> {
        let Some(feature) = feature else {
            return Some(Self {
                position,
                name: ident.to_owned(),
                sign: Sign::of("spot")?,
                close_sign: Sign::of("spot")?,
                feature: None,
            });
        };
        let close_symbol = if feature.map_aligned {
            circular_detail_symbol_id(&feature)
        } else {
            feature.symbol_id.clone()
        };
        Some(Self {
            position: feature.position(),
            name: feature.tag_label.clone(),
            sign: Sign::of(&feature.symbol_id)?,
            close_sign: Sign::of(&close_symbol)?,
            feature: Some(feature),
        })
    }
}

impl NavdataStore {
    /// The GeoJSON `FeatureCollection` of the place that the pilot has selected. `ident` is what the place is called,
    /// and is empty for a spot of the map.
    #[must_use]
    pub fn selected_place_geojson(
        &self,
        planet: &PlanetaryReference,
        (lat_deg, lon_deg): (f64, f64),
        ident: &str,
        now_utc_s: f64,
    ) -> String {
        let position = LatLon::new(lat_deg, lon_deg);
        let ident = ident.trim();
        let feature = (!ident.is_empty())
            .then(|| self.feature_named(planet, position, ident, now_utc_s))
            .flatten();
        SelectedPlace::new(position, ident, feature).map_or_else(
            || EMPTY_FEATURE_COLLECTION.to_owned(),
            |place| build_selected_place_geojson(&place),
        )
    }

    /// The airport, navaid, fix or site of this name at `position`.
    fn feature_named(
        &self,
        planet: &PlanetaryReference,
        position: LatLon,
        ident: &str,
        now_utc_s: f64,
    ) -> Option<ClassifiedNavFeature> {
        let away = |feature: &ClassifiedNavFeature| {
            planet.sphere().distance_m(position, feature.position())
        };
        let same = |feature: &ClassifiedNavFeature| {
            feature.ident.eq_ignore_ascii_case(ident) && away(feature) <= SAME_PLACE_M
        };
        if !planet.is_earth_wgs84() {
            return planetary_sites(planet).into_iter().find(same);
        }
        let airports = flightbag_airports::builtin();
        let classify =
            |record: &NavPointRecord| classify_record(record, airports, AeroChartStyle::Base);
        self.records_around(planet, position, now_utc_s)
            .into_iter()
            .map(classify)
            .filter(same)
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .or_else(|| {
                let airport = lookup_airport(airports, ident)?;
                Some(classify(&record_to_nav_point(airport))).filter(same)
            })
    }

    /// The records near `position`, or none when no valid cycle is loaded.
    fn records_around(
        &self,
        planet: &PlanetaryReference,
        position: LatLon,
        now_utc_s: f64,
    ) -> Vec<&NavPointRecord> {
        let Some(index) = self.index.as_ref().filter(|_| self.is_valid_at(now_utc_s)) else {
            return Vec::new();
        };
        let around = planet.sphere().bounds(position, SAME_PLACE_M);
        let (west_deg, east_deg) = around.wrapped_sides_deg();
        let mut records = index.query_bbox(
            around.south_deg,
            west_deg,
            around.north_deg,
            east_deg,
            CATEGORY_BIT_ALL,
        );
        records.retain(|record| !is_legacy_vot_record(record));
        records
    }
}

#[cfg(test)]
mod tests;
