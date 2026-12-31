//! Shared typed weather ingress builders and provenance helpers for [`super::AirmassCoordinator`].

use airmass_core::{
    AbsenceEvidence, AbsenceReason, AbsentField, AdvisoryAltitude, AdvisoryAltitudeBand,
    AdvisoryAltitudeReference, AdvisoryGeometry, AdvisoryLine, AdvisoryPolygon, AdvisoryPosition,
    AdvisoryRing, AdvisoryValidity, DeliveryPath, DurationMillis, EvaluationTime, FieldState,
    FlightCategory, IngressTimeBasis, MonotonicTime, ProductProvenance, QualityEvidence,
    RawProductIdentity, SourceEpoch, SourceId, SourceProductRevision, SourceRef, SourceTime,
    SourceTimeKind, TextWeatherReport, TimeBasis, TimeEvidence, TimeQuality, TimeUncertainty,
    TimedField, UtcInterval, UtcTime, WeatherAdvisory, WeatherAdvisoryId, WeatherAdvisoryType,
    WeatherIngress, WeatherOrigin, WeatherPayload, WeatherProduct, WeatherProductId,
    WeatherReportTime, WeatherReportType, WeatherStationId, WeatherValue,
};

use super::AirmassCoordinator;

pub(super) struct TextProductInput<'a> {
    pub(super) source_id: &'a str,
    pub(super) origin: WeatherOrigin,
    pub(super) delivery_path: &'a str,
    pub(super) raw_id: &'a str,
    pub(super) report_type: WeatherReportType,
    pub(super) station: &'a str,
    pub(super) raw_text: String,
    pub(super) flight_category: Option<FlightCategory>,
    pub(super) report_time: Option<WeatherReportTime>,
    pub(super) source_obs_ms: Option<i64>,
    pub(super) eval: EvaluationTime,
    pub(super) max_age_ms: u64,
}

impl AirmassCoordinator {
    pub(super) fn submit_text_product(&mut self, inp: TextProductInput<'_>) -> bool {
        let rev = self.next_source_rev(inp.source_id);
        let prov = make_provenance(
            inp.source_id,
            inp.origin,
            inp.delivery_path,
            Some(("wx", inp.raw_id)),
        );
        let tev = make_time_evidence(
            inp.eval.monotonic,
            inp.source_obs_ms,
            SourceTimeKind::Observation,
        );
        let pid = match inp.report_type {
            WeatherReportType::Metar | WeatherReportType::Speci => {
                WeatherProductId::new(format!("awc:metar:{}", inp.station))
            }
            WeatherReportType::Taf | WeatherReportType::AmendedTaf => {
                WeatherProductId::new(format!("awc:taf:{}", inp.station))
            }
            WeatherReportType::Pirep => {
                WeatherProductId::new(format!("fisb:pirep:{}", inp.station))
            }
            _ => WeatherProductId::new(format!("wx:other:{}", inp.station)),
        };
        let rtime_field = inp
            .report_time
            .map_or_else(absent_unknown, |t| present_field(t, tev, &prov));
        let fcat_field = inp
            .flight_category
            .map_or_else(absent_unknown, |fc| present_field(fc, tev, &prov));
        let report = TextWeatherReport::new(
            present_field(inp.report_type, tev, &prov),
            present_field(WeatherStationId::new(inp.station), tev, &prov),
            rtime_field,
            TimedField::new(
                inp.raw_text.clone(),
                tev,
                QualityEvidence::Unavailable,
                prov.clone(),
            ),
            fcat_field,
        );
        let payload = TimedField::new(
            WeatherPayload::new("text/plain", inp.raw_text.into_bytes()),
            tev,
            QualityEvidence::Unavailable,
            prov.clone(),
        );
        let valid_interval_field = inp.source_obs_ms.map_or_else(absent_unknown, |obs_ms| {
            let valid_end = obs_ms.saturating_add(inp.max_age_ms as i64);
            present_field(
                UtcInterval::new(
                    UtcTime::from_unix_millis(obs_ms),
                    UtcTime::from_unix_millis(valid_end.max(obs_ms.saturating_add(1_000))),
                ),
                tev,
                &prov,
            )
        });
        let issue_field = inp.source_obs_ms.map_or_else(absent_unknown, |ms| {
            present_field(UtcTime::from_unix_millis(ms), tev, &prov)
        });
        let product = WeatherProduct::new(
            payload,
            present_field(WeatherValue::TextReports(vec![report]), tev, &prov),
            issue_field,
            absent_unknown(),
            valid_interval_field,
            present_field(DurationMillis::new(inp.max_age_ms), tev, &prov),
        );
        self.store.as_mut().is_some_and(|store| {
            store
                .accept(
                    WeatherIngress::product(pid, SourceProductRevision::new(rev), product),
                    inp.eval,
                )
                .is_ok()
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn submit_advisory_product(
        &mut self,
        pid: WeatherProductId,
        rev: u64,
        adv_id: &str,
        adv_type: WeatherAdvisoryType,
        coords: &[(f64, f64)],
        is_polygon: bool,
        band: Option<(u32, u32, AdvisoryAltitudeReference)>,
        valid_ms: Option<(i64, i64)>,
        prov: ProductProvenance,
        tev: TimeEvidence,
        eval: EvaluationTime,
    ) -> bool {
        let Some(geometry) = build_advisory_geometry(coords, is_polygon) else {
            return false;
        };
        let issue_field = match tev.source {
            SourceTime::Known { value, .. } => present_field(value, tev, &prov),
            _ => absent_unknown(),
        };
        let (validity_field, valid_interval_field) = match valid_ms {
            Some((start_ms, end_ms)) => {
                let start = UtcTime::from_unix_millis(start_ms);
                let end = UtcTime::from_unix_millis(end_ms.max(start_ms.saturating_add(1_000)));
                let interval = UtcInterval::new(start, end);
                (
                    present_field(AdvisoryValidity::Period(interval), tev, &prov),
                    present_field(interval, tev, &prov),
                )
            }
            None => (absent_unknown(), absent_unknown()),
        };
        let band_field = band
            .and_then(|(b, t, r)| {
                AdvisoryAltitudeBand::new(AdvisoryAltitude::new(b, r), AdvisoryAltitude::new(t, r))
                    .ok()
            })
            .map_or_else(absent_unknown, |ab| present_field(ab, tev, &prov));
        let advisory = WeatherAdvisory::new(
            present_field(WeatherAdvisoryId::new(adv_id), tev, &prov),
            present_field(adv_type, tev, &prov),
            validity_field,
            present_field(geometry, tev, &prov),
            absent_unknown(),
            band_field,
        );
        let payload = TimedField::new(
            WeatherPayload::new(
                "application/vnd.airmass+advisory",
                adv_id.as_bytes().to_vec(),
            ),
            tev,
            QualityEvidence::Unavailable,
            prov.clone(),
        );
        let product = WeatherProduct::new(
            payload,
            present_field(WeatherValue::Advisories(vec![advisory]), tev, &prov),
            issue_field,
            absent_unknown(),
            valid_interval_field,
            absent_unknown(),
        );
        self.store.as_mut().is_some_and(|store| {
            store
                .accept(
                    WeatherIngress::product(pid, SourceProductRevision::new(rev), product),
                    eval,
                )
                .is_ok()
        })
    }
}

pub(super) fn present_field<T>(
    val: T,
    tev: TimeEvidence,
    prov: &ProductProvenance,
) -> FieldState<T> {
    FieldState::present(TimedField::new(
        val,
        tev,
        QualityEvidence::Unavailable,
        prov.clone(),
    ))
}

pub(super) fn absent_unknown<T>() -> FieldState<T> {
    FieldState::absent(AbsentField::new(
        AbsenceReason::NotObserved,
        AbsenceEvidence::Unknown,
    ))
}

pub(super) fn make_provenance(
    source_id: &str,
    origin: WeatherOrigin,
    delivery_path: &str,
    raw: Option<(&str, &str)>,
) -> ProductProvenance {
    ProductProvenance::new(
        SourceRef::new(SourceId::new(source_id), SourceEpoch::new(1)),
        origin,
        DeliveryPath::new(delivery_path),
        raw.map(|(ns, val)| RawProductIdentity::new(ns, val)),
    )
}

pub(super) fn make_time_evidence(
    ingress_monotonic: MonotonicTime,
    source_utc_ms: Option<i64>,
    kind: SourceTimeKind,
) -> TimeEvidence {
    let source = match source_utc_ms.filter(|&ms| ms > 0) {
        Some(ms) => SourceTime::Known {
            value: UtcTime::from_unix_millis(ms),
            kind,
            basis: TimeBasis::SourceUtc,
            quality: TimeQuality::Exact,
            uncertainty: TimeUncertainty::Unknown,
        },
        None => SourceTime::Unknown,
    };
    TimeEvidence::with_ingress_evidence(
        ingress_monotonic,
        IngressTimeBasis::LocalIngress,
        TimeUncertainty::Unknown,
        source,
    )
}

fn build_advisory_geometry(coords: &[(f64, f64)], is_polygon: bool) -> Option<AdvisoryGeometry> {
    let mut pts: Vec<AdvisoryPosition> = coords
        .iter()
        .filter_map(|&(lat, lon)| {
            let lat_e6 = (lat * 1_000_000.0).round() as i32;
            let lon_e6 = (lon * 1_000_000.0).round() as i32;
            AdvisoryPosition::new(lat_e6, lon_e6).ok()
        })
        .collect();
    if is_polygon {
        if pts.len() < 3 {
            return None;
        }
        if pts.first() != pts.last()
            && let Some(first) = pts.first().copied()
        {
            pts.push(first);
        }
        let ring = AdvisoryRing::new(pts).ok()?;
        let poly = AdvisoryPolygon::new(vec![ring]).ok()?;
        Some(AdvisoryGeometry::Polygon(poly))
    } else {
        let line = AdvisoryLine::new(pts).ok()?;
        Some(AdvisoryGeometry::Polyline(line))
    }
}
