//! FIS-B 978 UAT uplink and Leidos preflight weather ingress into [`super::AirmassCoordinator`].

use airmass_core::{
    AdvisoryAltitudeReference, Cancellation, CancellationReason, FlightCategory, QualityEvidence,
    SourceProductRevision, SourceTimeKind, TimedField, WeatherAdvisoryType, WeatherIngress,
    WeatherOrigin, WeatherProductId, WeatherReportTime, WeatherReportType,
};
use serde_json::Value;

use super::ingress::{TextProductInput, absent_unknown, make_provenance, make_time_evidence};
use super::{AirmassCoordinator, SOURCE_BRIEFING_ID, SOURCE_FISB_ID, eval_time};
use crate::fisb::FisBDecodedEvent;
use crate::fisb::dlac::FisBTextReport;
use crate::fisb::twgo::{FisBAltitudeDatum, FisBGraphicalAdvisory, TwgoDecodedItem};

const METAR_MAX_AGE_MS: u64 = 90 * 60 * 1_000;
const TAF_MAX_AGE_MS: u64 = 12 * 60 * 60 * 1_000;
const DEFAULT_ADV_VALID_MS: i64 = 4 * 60 * 60 * 1_000;

impl AirmassCoordinator {
    /// Advisory graphics rejected because the store requires a validity period.
    #[must_use]
    pub const fn fisb_unknown_time_drops(&self) -> u64 {
        self.unknown_time_drops
    }

    /// Ingests decoded FIS-B events from GDL-90 `0x07` UAT uplinks into Airmass.
    pub fn ingest_fisb_events(
        &mut self,
        events: &[FisBDecodedEvent],
        now_utc_s: i64,
        now_ms: u64,
    ) -> u32 {
        let mut accepted = 0_u32;
        for ev in events {
            match ev {
                FisBDecodedEvent::TextReports {
                    product_id,
                    station_pos,
                    reports,
                    ..
                } => {
                    for rep in reports {
                        if self.accept_fisb_text_report(
                            *product_id,
                            *station_pos,
                            rep,
                            now_utc_s,
                            now_ms,
                        ) {
                            accepted = accepted.wrapping_add(1);
                            self.has_fisb = true;
                        }
                    }
                }
                FisBDecodedEvent::Twgo {
                    product_id,
                    items,
                    time,
                    ..
                } => {
                    for item in items {
                        if let TwgoDecodedItem::Graphical(gfx) = item
                            && self.accept_fisb_graphical(
                                *product_id,
                                gfx,
                                *time,
                                now_utc_s,
                                now_ms,
                            )
                        {
                            accepted = accepted.wrapping_add(1);
                            self.has_fisb = true;
                        }
                    }
                }
                FisBDecodedEvent::RadarBlock { .. } => {}
            }
        }
        if accepted > 0 && now_utc_s > 0 {
            self.last_updated_utc_s = self.last_updated_utc_s.max(now_utc_s);
        }
        accepted
    }

    /// Seeds Airmass with preflight Leidos NGB weather (`{"metars":[...],"advisories":[...]}`)
    /// at lower priority than live FIS-B / AWC. Unknown `obsMs` stays `SourceTime::Unknown`
    /// so map consumers fail closed to stale rather than treating undated items as fresh.
    pub fn ingest_leidos_weather_json(
        &mut self,
        json_str: &str,
        now_utc_s: i64,
        now_ms: u64,
    ) -> u32 {
        let Ok(root) = serde_json::from_str::<Value>(json_str) else {
            return 0;
        };
        let mut accepted = 0_u32;
        if let Some(metars) = root.get("metars").and_then(Value::as_array) {
            for item in metars {
                if self.accept_leidos_metar_entry(item, now_utc_s, now_ms) {
                    accepted = accepted.wrapping_add(1);
                    self.has_briefing = true;
                }
            }
        }
        if let Some(advs) = root.get("advisories").and_then(Value::as_array) {
            for item in advs {
                if self.accept_leidos_advisory_entry(item, now_utc_s, now_ms) {
                    accepted = accepted.wrapping_add(1);
                    self.has_briefing = true;
                }
            }
        }
        if accepted > 0 && now_utc_s > 0 {
            self.last_updated_utc_s = self.last_updated_utc_s.max(now_utc_s);
        }
        accepted
    }

    fn accept_fisb_text_report(
        &mut self,
        product_id: u16,
        station_pos: Option<(f64, f64)>,
        rep: &FisBTextReport,
        now_utc_s: i64,
        now_ms: u64,
    ) -> bool {
        let Some(station) = rep.location.as_deref() else {
            return false;
        };
        let station_upper = station.trim().to_ascii_uppercase();
        if station_upper.is_empty() {
            return false;
        }
        if let Some((lat, lon)) = station_pos
            && !self.station_positions.contains_key(&station_upper)
        {
            self.upsert_station_position(&station_upper, lat, lon);
        }
        let rtype = match rep.report_type.as_deref() {
            Some("METAR") => WeatherReportType::Metar,
            Some("SPECI") => WeatherReportType::Speci,
            Some("TAF") => WeatherReportType::Taf,
            Some("TAF AMD") => WeatherReportType::AmendedTaf,
            Some("PIREP") => WeatherReportType::Pirep,
            _ => return false,
        };
        let flt_cat = matches!(rtype, WeatherReportType::Metar | WeatherReportType::Speci)
            .then(|| FlightCategory::from_metar_text(&rep.text))
            .flatten();
        let rtime = rep.issue_time.as_deref().and_then(parse_ddhhmm_time);
        let max_age_ms = if matches!(
            rtype,
            WeatherReportType::Taf | WeatherReportType::AmendedTaf
        ) {
            TAF_MAX_AGE_MS
        } else {
            METAR_MAX_AGE_MS
        };
        let source_obs_ms = (now_utc_s > 0).then(|| now_utc_s.saturating_mul(1_000));
        self.submit_text_product(TextProductInput {
            source_id: SOURCE_FISB_ID,
            origin: WeatherOrigin::LocalReceiver,
            delivery_path: "gdl90-0x07",
            raw_id: &format!("fisb:{product_id}"),
            report_type: rtype,
            station: &station_upper,
            raw_text: rep.text.clone(),
            flight_category: flt_cat,
            report_time: rtime,
            source_obs_ms,
            eval: eval_time(now_utc_s, now_ms),
            max_age_ms,
        })
    }

    fn accept_fisb_graphical(
        &mut self,
        product_id: u16,
        gfx: &FisBGraphicalAdvisory,
        header: crate::fisb::FisBProductTime,
        now_utc_s: i64,
        now_ms: u64,
    ) -> bool {
        let eval = eval_time(now_utc_s, now_ms);
        let rev = self.next_source_rev(SOURCE_FISB_ID);
        let prov = make_provenance(
            SOURCE_FISB_ID,
            WeatherOrigin::LocalReceiver,
            "gdl90-0x07",
            Some(("fisb-twgo", &gfx.advisory_id)),
        );
        let timing = self.advisory_time(header, gfx, now_utc_s);
        let tev = make_time_evidence(eval.monotonic, timing.issue_ms, SourceTimeKind::Issue);
        let pid = WeatherProductId::new(format!("wx:adv:{}", gfx.advisory_id));
        if gfx.cancelled {
            let cancel = Cancellation::new(
                TimedField::new(
                    CancellationReason::Withdrawn,
                    tev,
                    QualityEvidence::Unavailable,
                    prov,
                ),
                absent_unknown(),
            );
            return self.store.as_mut().is_some_and(|store| {
                store
                    .accept(
                        WeatherIngress::cancellation(pid, SourceProductRevision::new(rev), cancel),
                        eval,
                    )
                    .is_ok()
            });
        }
        let adv_type = match product_id {
            11 => WeatherAdvisoryType::Airmet,
            12 => WeatherAdvisoryType::Sigmet,
            14 => WeatherAdvisoryType::GAirmet,
            15 => WeatherAdvisoryType::CenterWeatherAdvisory,
            _ => return false,
        };
        let alt_ref = match gfx.datum {
            FisBAltitudeDatum::MeanSeaLevel => AdvisoryAltitudeReference::MeanSeaLevel,
            FisBAltitudeDatum::AboveGroundLevel => AdvisoryAltitudeReference::AboveGroundLevel,
        };
        let Some(valid_ms) = timing.validity else {
            self.unknown_time_drops = self.unknown_time_drops.wrapping_add(1);
            return false;
        };
        self.submit_advisory_product(
            pid,
            rev,
            &gfx.advisory_id,
            adv_type,
            &gfx.positions,
            gfx.is_polygon,
            Some((gfx.base_ft, gfx.top_ft, alt_ref)),
            Some(valid_ms),
            prov,
            tev,
            eval,
        )
    }

    fn accept_leidos_metar_entry(&mut self, item: &Value, now_utc_s: i64, now_ms: u64) -> bool {
        let Some(station) = item
            .get("station")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        if let (Some(lat), Some(lon)) = (
            item.get("lat").and_then(Value::as_f64),
            item.get("lon").and_then(Value::as_f64),
        ) && lat.is_finite()
            && lon.is_finite()
        {
            self.upsert_station_position(&station, lat, lon);
        }
        let raw_text = item
            .get("rawText")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_owned();
        let text_cat = (!raw_text.is_empty())
            .then(|| FlightCategory::from_metar_text(&raw_text))
            .flatten();
        let flt_cat = if !raw_text.is_empty() && airmass_core::has_indeterminate_ceiling(&raw_text)
        {
            None
        } else {
            item.get("flightCategory")
                .and_then(Value::as_str)
                .and_then(parse_flight_category_str)
                .or(text_cat)
        };
        let obs_ms = item
            .get("obsMs")
            .and_then(Value::as_i64)
            .filter(|&ms| ms > 0);
        self.submit_text_product(TextProductInput {
            source_id: SOURCE_BRIEFING_ID,
            origin: WeatherOrigin::NetworkProvider,
            delivery_path: "leidos-ngb",
            raw_id: &format!("leidos:metar:{station}"),
            report_type: WeatherReportType::Metar,
            station: &station,
            raw_text,
            flight_category: flt_cat,
            report_time: None,
            source_obs_ms: obs_ms,
            eval: eval_time(now_utc_s, now_ms),
            max_age_ms: METAR_MAX_AGE_MS,
        })
    }

    fn accept_leidos_advisory_entry(&mut self, item: &Value, now_utc_s: i64, now_ms: u64) -> bool {
        let adv_id = item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("leidos-adv")
            .to_owned();
        let adv_type = match item.get("kind").and_then(Value::as_str) {
            Some("convective_sigmet") => WeatherAdvisoryType::ConvectiveSigmet,
            Some("sigmet") => WeatherAdvisoryType::Sigmet,
            Some("airmet") => WeatherAdvisoryType::Airmet,
            Some("g_airmet") => WeatherAdvisoryType::GAirmet,
            Some("cwa") => WeatherAdvisoryType::CenterWeatherAdvisory,
            Some("warning") => WeatherAdvisoryType::AviationWeatherWarning,
            // An area under a wrong name misleads more than one that is missing: the briefing itself
            // still lists it.
            _ => return false,
        };
        let coords = extract_ring_lon_lat(item);
        if coords.len() < 3 {
            return false;
        }
        let low_ft = item.get("lowerFt").and_then(Value::as_u64).unwrap_or(0) as u32;
        let hi_ft = item
            .get("upperFt")
            .and_then(Value::as_u64)
            .unwrap_or(45_000) as u32;
        let datum = match item.get("datum").and_then(Value::as_str) {
            Some("agl") => AdvisoryAltitudeReference::AboveGroundLevel,
            _ => AdvisoryAltitudeReference::MeanSeaLevel,
        };
        let start_ms = item
            .get("startMs")
            .and_then(Value::as_i64)
            .filter(|&s| s > 0);
        let end_ms = item.get("endMs").and_then(Value::as_i64).filter(|&e| e > 0);
        let valid_ms = start_ms.map(|s| {
            let end = end_ms
                .unwrap_or_else(|| s.saturating_add(DEFAULT_ADV_VALID_MS))
                .max(s.saturating_add(60_000));
            (s, end)
        });
        let eval = eval_time(now_utc_s, now_ms);
        let rev = self.next_source_rev(SOURCE_BRIEFING_ID);
        let prov = make_provenance(
            SOURCE_BRIEFING_ID,
            WeatherOrigin::NetworkProvider,
            "leidos-ngb",
            Some(("leidos", &adv_id)),
        );
        let tev = make_time_evidence(eval.monotonic, start_ms, SourceTimeKind::Issue);
        let pid = WeatherProductId::new(format!("wx:adv:{adv_id}"));
        self.submit_advisory_product(
            pid,
            rev,
            &adv_id,
            adv_type,
            &coords,
            true,
            Some((low_ft.min(hi_ft), hi_ft.max(low_ft), datum)),
            valid_ms,
            prov,
            tev,
            eval,
        )
    }
}

fn parse_flight_category_str(raw: &str) -> Option<FlightCategory> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "VFR" => Some(FlightCategory::Vfr),
        "MVFR" => Some(FlightCategory::Mvfr),
        "IFR" => Some(FlightCategory::Ifr),
        "LIFR" => Some(FlightCategory::Lifr),
        _ => None,
    }
}

fn parse_ddhhmm_time(token: &str) -> Option<WeatherReportTime> {
    let clean = token.trim().trim_end_matches('Z');
    if clean.len() != 6 {
        return None;
    }
    let day = clean.get(0..2)?.parse::<u8>().ok()?;
    let hr = clean.get(2..4)?.parse::<u8>().ok()?;
    let min = clean.get(4..6)?.parse::<u8>().ok()?;
    WeatherReportTime::new(day, hr, min)
}

fn extract_ring_lon_lat(item: &Value) -> Vec<(f64, f64)> {
    item.get("ringLonLat")
        .and_then(Value::as_array)
        .map(|ring| {
            ring.iter()
                .filter_map(|pair| {
                    let arr = pair.as_array()?;
                    let lon = arr.first().and_then(Value::as_f64)?;
                    let lat = arr.get(1).and_then(Value::as_f64)?;
                    (lat.is_finite() && lon.is_finite()).then_some((lat, lon))
                })
                .collect()
        })
        .unwrap_or_default()
}
