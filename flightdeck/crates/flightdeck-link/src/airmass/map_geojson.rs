//! Map-ready fail-closed station (`METAR`/`PIREP`) and altitude-filtered advisory GeoJSON serializers.

use std::collections::BTreeSet;

use airmass_core::{
    AdvisoryAltitudeReference, AdvisoryGeometry, FlightCategory, SourceTime, TextWeatherReport,
    WeatherAdvisory, WeatherAdvisoryType, WeatherProductSnapshot, WeatherReportType,
};
use serde_json::{Value, json};

use super::AirmassCoordinator;

const METAR_STALE_SECONDS: i64 = 5_400;

/// Altitude & stage rendering filters passed into [`AirmassCoordinator::map_advisories_geojson`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapAdvisoryRenderParams {
    /// Ownship MSL altitude in feet when known.
    pub ownship_msl_ft: Option<f64>,
    /// Ownship pressure altitude in feet when known.
    pub ownship_pressure_ft: Option<f64>,
    /// Ownship AGL height in feet when known.
    pub ownship_agl_ft: Option<f64>,
    /// Current evaluation civil UTC timestamp in Unix seconds.
    pub now_utc_s: i64,
    /// Current map zoom level.
    pub zoom: f64,
    /// Whether a georeferenced approach plate or airport diagram is pinned over the map.
    pub has_pinned_plate: bool,
    /// Show advisories at all altitudes even when outside ownship band.
    pub all_altitudes: bool,
    /// Vertical buffer around ownship altitude (`4_000 ft` default).
    pub altitude_buffer_ft: f64,
    /// Whether airborne enroute/terminal filtering should hide high-altitude G-AIRMETs out of band.
    pub airborne_stage: bool,
}

impl Default for MapAdvisoryRenderParams {
    fn default() -> Self {
        Self {
            ownship_msl_ft: None,
            ownship_pressure_ft: None,
            ownship_agl_ft: None,
            now_utc_s: 0,
            zoom: 6.0,
            has_pinned_plate: false,
            all_altitudes: false,
            altitude_buffer_ft: 4_000.0,
            airborne_stage: false,
        }
    }
}

impl AirmassCoordinator {
    /// Encodes active station weather (`METAR` / `SPECI` rings and `PIREP` markers) as MapLibre GeoJSON.
    ///
    /// Fails closed on indeterminate flight category (`"UNKNOWN"` + `"{station} UNK"` label, never `"VFR"`)
    /// and unknown observation timestamps (`"stale": true`, `"age_s": null`).
    #[must_use]
    pub fn map_stations_geojson(&self, now_utc_s: i64) -> String {
        let Some(handle) = self.snapshot() else {
            return "{\"type\":\"FeatureCollection\",\"features\":[]}".to_owned();
        };
        let products = handle.envelope().snapshot().products();
        let mut features: Vec<Value> = Vec::new();
        let mut seen = BTreeSet::new();
        for prod in products {
            let Some(reports) = extract_text_reports(prod) else {
                continue;
            };
            let source_id = prod.selection().selected_source.id.as_str();
            for rep in reports {
                if let Some(feat) = self.station_feature(rep, source_id, now_utc_s, &mut seen) {
                    features.push(feat);
                }
            }
        }
        json!({ "type": "FeatureCollection", "features": features }).to_string()
    }

    /// Encodes active `AIRMET` / `SIGMET` / `G-AIRMET` / `CWA` advisories as altitude-aware MapLibre GeoJSON.
    #[must_use]
    pub fn map_advisories_geojson(&self, params: MapAdvisoryRenderParams) -> String {
        let Some(handle) = self.snapshot() else {
            return "{\"type\":\"FeatureCollection\",\"features\":[]}".to_owned();
        };
        let products = handle.envelope().snapshot().products();
        let mut features: Vec<Value> = Vec::new();
        for prod in products {
            let Some(advs) = extract_advisories(prod) else {
                continue;
            };
            let source_id = prod.selection().selected_source.id.as_str();
            let source_time = prod
                .state()
                .available()
                .map(|p| p.payload().time.source);
            for adv in advs {
                if let Some(feat) = build_advisory_feature(adv, source_id, source_time, params) {
                    features.push(feat);
                }
            }
        }
        json!({ "type": "FeatureCollection", "features": features }).to_string()
    }

    fn station_feature(
        &self,
        rep: &TextWeatherReport,
        source_id: &str,
        now_utc_s: i64,
        seen: &mut BTreeSet<(String, &'static str)>,
    ) -> Option<Value> {
        let station = rep.station_id().as_present()?.value.as_str();
        let rtype = rep
            .report_type()
            .as_present()
            .map_or(WeatherReportType::Metar, |t| t.value);
        let kind = match rtype {
            WeatherReportType::Metar | WeatherReportType::Speci => "metar_ring",
            WeatherReportType::Pirep => "pirep_diamond",
            _ => return None,
        };
        if !seen.insert((station.to_ascii_uppercase(), kind)) {
            return None;
        }
        let pos = self
            .station_positions
            .get(&station.to_ascii_uppercase())
            .copied()?;
        let flt_cat = rep
            .flight_category()
            .as_present()
            .map_or("UNKNOWN", |fc| flight_cat_str(fc.value));
        let tag = if flt_cat == "UNKNOWN" { "UNK" } else { flt_cat };
        let age_s = age_seconds(rep.text().time.source, now_utc_s);
        let stale = age_s.is_none_or(|age| age > METAR_STALE_SECONDS);
        Some(json!({
            "type": "Feature",
            "geometry": { "type": "Point", "coordinates": [pos.longitude_deg(), pos.latitude_deg()] },
            "properties": {
                "id": format!("wx-stn-{station}-{kind}"),
                "station": station,
                "kind": kind,
                "flight_cat": flt_cat,
                "source_id": source_id,
                "age_s": age_s,
                "stale": stale,
                "label": format!("{station} {tag}"),
                "raw_text": rep.text().value.as_str(),
            }
        }))
    }
}

fn extract_text_reports(prod: &WeatherProductSnapshot) -> Option<&[TextWeatherReport]> {
    prod.state()
        .available()?
        .typed_value()
        .as_present()?
        .value
        .text_reports()
}

fn extract_advisories(prod: &WeatherProductSnapshot) -> Option<&[WeatherAdvisory]> {
    prod.state()
        .available()?
        .typed_value()
        .as_present()?
        .value
        .advisories()
}

fn build_advisory_feature(
    adv: &WeatherAdvisory,
    source_id: &str,
    source_time: Option<SourceTime>,
    params: MapAdvisoryRenderParams,
) -> Option<Value> {
    let geom_val = adv.geometry().as_present().map(|g| &g.value)?;
    let adv_type = adv
        .advisory_type()
        .as_present()
        .map_or(WeatherAdvisoryType::GAirmet, |t| t.value);
    let adv_id = adv
        .identity()
        .as_present()
        .map_or("adv", |id| id.value.as_str());
    let in_band = is_advisory_in_band(adv, params);
    if !in_band
        && !params.all_altitudes
        && params.airborne_stage
        && !matches!(
            adv_type,
            WeatherAdvisoryType::ConvectiveSigmet | WeatherAdvisoryType::Sigmet
        )
    {
        return None;
    }
    let outline_only = params.has_pinned_plate || !in_band || params.zoom >= 12.0;
    let fill_opacity = if outline_only {
        0.0
    } else if matches!(
        adv_type,
        WeatherAdvisoryType::ConvectiveSigmet | WeatherAdvisoryType::Sigmet
    ) {
        0.24
    } else {
        0.15
    };
    let severity = match adv_type {
        WeatherAdvisoryType::ConvectiveSigmet
        | WeatherAdvisoryType::Sigmet
        | WeatherAdvisoryType::AviationWeatherWarning => "warning",
        _ => "caution",
    };
    let geometry = encode_advisory_geometry(geom_val)?;
    let age_s = source_time.and_then(|st| age_seconds(st, params.now_utc_s));
    let (base_ft, top_ft, datum_str) = altitude_summary(adv);
    Some(json!({
        "type": "Feature",
        "geometry": geometry,
        "properties": {
            "id": adv_id,
            "kind": "weather_advisory",
            "advisory_type": advisory_type_slug(adv_type),
            "severity": severity,
            "label": format!("{} {}", advisory_short_label(adv_type), adv_id),
            "source_id": source_id,
            "age_s": age_s,
            "stale": age_s.is_none_or(|age| age > 21_600),
            "in_band": in_band,
            "outline_only": outline_only,
            "fill_opacity": fill_opacity,
            "base_ft": base_ft,
            "top_ft": top_ft,
            "datum": datum_str,
        }
    }))
}

fn encode_advisory_geometry(geom: &AdvisoryGeometry) -> Option<Value> {
    match geom {
        AdvisoryGeometry::Polygon(poly) => {
            let rings: Vec<Vec<[f64; 2]>> = poly
                .rings()
                .iter()
                .map(|ring| {
                    ring.positions()
                        .iter()
                        .map(|p| {
                            [
                                f64::from(p.longitude_e6()) / 1_000_000.0,
                                f64::from(p.latitude_e6()) / 1_000_000.0,
                            ]
                        })
                        .collect()
                })
                .collect();
            (!rings.is_empty()).then(|| json!({ "type": "Polygon", "coordinates": rings }))
        }
        AdvisoryGeometry::Polyline(line) => {
            let coords: Vec<[f64; 2]> = line
                .positions()
                .iter()
                .map(|p| {
                    [
                        f64::from(p.longitude_e6()) / 1_000_000.0,
                        f64::from(p.latitude_e6()) / 1_000_000.0,
                    ]
                })
                .collect();
            (coords.len() >= 2).then(|| json!({ "type": "LineString", "coordinates": coords }))
        }
        _ => None,
    }
}

fn is_advisory_in_band(adv: &WeatherAdvisory, params: MapAdvisoryRenderParams) -> bool {
    if params.all_altitudes {
        return true;
    }
    let Some(band) = adv.altitude_band().as_present().map(|b| b.value) else {
        return true;
    };
    let own_for_ref = |r: AdvisoryAltitudeReference| -> Option<f64> {
        match r {
            AdvisoryAltitudeReference::MeanSeaLevel => params.ownship_msl_ft,
            AdvisoryAltitudeReference::FlightLevel => {
                params.ownship_pressure_ft.or(params.ownship_msl_ft)
            }
            AdvisoryAltitudeReference::AboveGroundLevel | AdvisoryAltitudeReference::Surface => {
                params.ownship_agl_ft
            }
            _ => None,
        }
    };
    let buf = params.altitude_buffer_ft.max(0.0);
    let above_base = match band.base().reference() {
        AdvisoryAltitudeReference::Surface => true,
        r => own_for_ref(r).is_none_or(|alt| alt + buf >= f64::from(band.base().feet())),
    };
    let below_top = own_for_ref(band.top().reference())
        .is_none_or(|alt| alt - buf <= f64::from(band.top().feet()));
    above_base && below_top
}

fn altitude_summary(adv: &WeatherAdvisory) -> (Option<u32>, Option<u32>, &'static str) {
    if let Some(band) = adv.altitude_band().as_present().map(|b| b.value) {
        let datum = match band.top().reference() {
            AdvisoryAltitudeReference::AboveGroundLevel => "agl",
            AdvisoryAltitudeReference::FlightLevel => "fl",
            _ => "msl",
        };
        return (Some(band.base().feet()), Some(band.top().feet()), datum);
    }
    if let Some(alt) = adv.altitude().as_present().map(|a| a.value) {
        let datum = match alt.reference() {
            AdvisoryAltitudeReference::AboveGroundLevel => "agl",
            AdvisoryAltitudeReference::FlightLevel => "fl",
            _ => "msl",
        };
        return (Some(alt.feet()), Some(alt.feet()), datum);
    }
    (None, None, "msl")
}

fn age_seconds(source_time: SourceTime, now_utc_s: i64) -> Option<i64> {
    match source_time {
        SourceTime::Known { value, .. } if now_utc_s > 0 => {
            Some(now_utc_s.saturating_sub(value.as_unix_millis() / 1_000).max(0))
        }
        _ => None,
    }
}

const fn advisory_type_slug(t: WeatherAdvisoryType) -> &'static str {
    match t {
        WeatherAdvisoryType::ConvectiveSigmet => "convective_sigmet",
        WeatherAdvisoryType::Sigmet => "sigmet",
        WeatherAdvisoryType::Airmet => "airmet",
        WeatherAdvisoryType::GAirmet => "g_airmet",
        WeatherAdvisoryType::CenterWeatherAdvisory => "cwa",
        WeatherAdvisoryType::AviationWeatherWarning => "warning",
        _ => "advisory",
    }
}

const fn advisory_short_label(t: WeatherAdvisoryType) -> &'static str {
    match t {
        WeatherAdvisoryType::ConvectiveSigmet => "CONV SIGMET",
        WeatherAdvisoryType::Sigmet => "SIGMET",
        WeatherAdvisoryType::Airmet => "AIRMET",
        WeatherAdvisoryType::GAirmet => "G-AIRMET",
        WeatherAdvisoryType::CenterWeatherAdvisory => "CWA",
        WeatherAdvisoryType::AviationWeatherWarning => "WX WARN",
        _ => "WX ADV",
    }
}

const fn flight_cat_str(fc: FlightCategory) -> &'static str {
    match fc {
        FlightCategory::Vfr => "VFR",
        FlightCategory::Mvfr => "MVFR",
        FlightCategory::Ifr => "IFR",
        FlightCategory::Lifr => "LIFR",
        _ => "UNKNOWN",
    }
}
