//! NMS / multi-source envelope ingestion, cancellation tombstones, and field-level fusion.

use super::{NotamCoordinator, StoredContribution, format_err_label};
use crate::env_gate;
use crate::error::NotamError;
use crate::key::{CanonicalKey, parse_canonical_key};
use crate::model::{ClientTombstone, FusedNotam, NoticeDeltaSummary, merge_briefing_severity};
use crate::source::{FAA_GRAPHIC_TFR, LEIDOS_NGB, SourceHealth, SourcePriority};
use crate::textgeo;
use crate::wire::{
    NmsClassification, NmsEnvelope, NmsGeometry, NmsNotamItem, NmsTombstone, parse_rfc3339_unix_s,
};
use std::collections::{BTreeMap, BTreeSet};

impl NotamCoordinator {
    /// Ingests an `nms-relay` (or regional relay) JSON envelope into `(source_id, canonical_key)`.
    ///
    /// # Errors
    ///
    /// Returns [`NotamError::Json`] if `envelope_json` cannot be decoded.
    pub fn ingest_nms_json(
        &mut self,
        source_id: &str,
        scope_key: &str,
        envelope_json: &str,
        etag: Option<String>,
        now_utc_s: i64,
    ) -> Result<NoticeDeltaSummary, NotamError> {
        let env: NmsEnvelope = serde_json::from_str(envelope_json)?;
        let as_of_s = parse_rfc3339_unix_s(&env.as_of_utc).unwrap_or(now_utc_s);
        self.record_nms_envelope_health(source_id, scope_key, &env, etag, as_of_s, now_utc_s);

        let mut summary = NoticeDeltaSummary::default();
        for tomb in &env.tombstones {
            self.apply_wire_tombstone(source_id, tomb, now_utc_s, &mut summary);
        }
        for item in &env.items {
            self.apply_wire_item(source_id, item, now_utc_s, &mut summary);
        }
        let prune = self.prune(now_utc_s);
        summary.pruned = prune
            .expired_removed
            .saturating_add(prune.stale_removed)
            .saturating_add(prune.lru_removed)
            .saturating_add(prune.tombstones_removed);
        summary.removed_pdf_paths = prune.removed_pdf_paths;
        summary.next_change_utc_s = self.next_change_utc(now_utc_s);
        Ok(summary)
    }

    /// Confirms cached NOTAMs after an HTTP `304 Not Modified` without wiping resident state.
    pub fn ingest_nms_not_modified(
        &mut self,
        source_id: &str,
        scope_key: &str,
        etag: Option<String>,
        cursor_utc: Option<String>,
        now_utc_s: i64,
    ) -> NoticeDeltaSummary {
        self.planner
            .mark_scope_success(scope_key, now_utc_s, cursor_utc.clone(), etag.clone());
        self.health
            .entry(source_id.to_owned())
            .or_insert_with(|| SourceHealth::new(source_id))
            .record_success(now_utc_s, cursor_utc, etag, "complete", "ok");
        for ((src, _), entry) in &mut self.contributions {
            if src == source_id {
                entry.confirmed_utc_s = now_utc_s;
            }
        }
        self.meta_dirty = true;
        NoticeDeltaSummary {
            next_change_utc_s: self.next_change_utc(now_utc_s),
            ..NoticeDeltaSummary::default()
        }
    }

    /// Records a `429`/`503`/offline NMS error while preserving all cached NOTAMs as `STALE`.
    pub fn ingest_nms_error(
        &mut self,
        source_id: &str,
        _scope_key: &str,
        status_code: u16,
        retry_after_s: Option<i64>,
        reason: &str,
        now_utc_s: i64,
    ) {
        let label = format_err_label(status_code, reason);
        self.health
            .entry(source_id.to_owned())
            .or_insert_with(|| SourceHealth::new(source_id))
            .record_failure(now_utc_s, &label, retry_after_s);
        self.meta_dirty = true;
    }

    /// Fuses active multi-source contributions + Graphic TFR + latest briefing annotations.
    #[must_use]
    pub fn fused_map(&self, now_utc_s: i64) -> BTreeMap<String, FusedNotam> {
        let _ = now_utc_s;
        let mut by_key: BTreeMap<String, Vec<(&str, &StoredContribution)>> = BTreeMap::new();
        for ((src, wire_key), contrib) in &self.contributions {
            if self.tombstones.contains_key(wire_key) || contrib.item.cancelled {
                continue;
            }
            by_key
                .entry(wire_key.clone())
                .or_default()
                .push((src.as_str(), contrib));
        }

        let mut briefing_hints = BTreeMap::new();
        if let Some(latest) = self.briefings.last() {
            for item in &latest.items {
                let wire = parse_canonical_key(&item.id, Some(&item.code)).as_wire_key();
                briefing_hints.insert(wire, item);
            }
        }

        let mut out = BTreeMap::new();
        for (wire_key, contribs) in by_key {
            let hint = briefing_hints.get(&wire_key).copied();
            if let Some(entry) = self.build_fused_entry(wire_key.clone(), contribs, hint) {
                out.insert(wire_key, entry);
            }
        }
        out
    }

    fn build_fused_entry(
        &self,
        wire_key: String,
        mut contribs: Vec<(&str, &StoredContribution)>,
        hint: Option<&flightdeck_briefing::BriefingAttentionItem>,
    ) -> Option<FusedNotam> {
        contribs.sort_by(|a, b| {
            SourcePriority::text_rank(b.0)
                .cmp(&SourcePriority::text_rank(a.0))
                .then_with(|| b.1.confirmed_utc_s.cmp(&a.1.confirmed_utc_s))
        });
        let (_, best) = contribs.first().copied()?;
        let canonical_key = CanonicalKey::from_wire_key(&wire_key);
        let best_geom_item = contribs
            .iter()
            .filter(|(_, c)| c.item.geometry.is_some())
            .max_by_key(|(src, _)| SourcePriority::geometry_rank(src))
            .map(|(_, c)| &c.item);

        let mut source_set: BTreeSet<String> = BTreeSet::new();
        for (src, c) in &contribs {
            source_set.insert((*src).to_owned());
            for s in &c.item.sources {
                source_set.insert(s.clone());
            }
        }
        let has_graphic_tfr = canonical_key
            .fdc_short_id()
            .is_some_and(|fdc| self.tfr_catalog.has_notice(fdc));
        if has_graphic_tfr {
            source_set.insert(FAA_GRAPHIC_TFR.to_owned());
        }
        if hint.is_some() {
            source_set.insert(LEIDOS_NGB.to_owned());
        }

        let start_s = parse_rfc3339_unix_s(&best.item.effective_start_utc).unwrap_or(0);
        let end_s = best
            .item
            .effective_end_utc
            .as_deref()
            .and_then(parse_rfc3339_unix_s);
        let updated_s =
            parse_rfc3339_unix_s(&best.item.last_updated_utc).unwrap_or(best.confirmed_utc_s);
        let severity = hint.map_or(best.item.severity, |h| {
            merge_briefing_severity(best.item.severity, h.severity)
        });

        Some(FusedNotam {
            canonical_key,
            wire_key,
            notam_id: best.item.notam_id.clone(),
            sources: source_set.into_iter().collect(),
            accountability: best.item.accountability.clone(),
            location: best.item.location.clone(),
            icao_location: best.item.icao_location.clone(),
            affected_airspace_key: best.item.affected_airspace_key.clone(),
            classification: best.item.classification,
            keyword: best.item.keyword,
            severity,
            effective_start_utc_s: start_s,
            effective_end_utc_s: end_s,
            schedule_text: best.item.schedule_text.clone(),
            text: best.item.text.clone(),
            raw_text: best.item.raw_text.clone(),
            plain_text: best.item.plain_text.clone(),
            lower_ft: best.item.lower_ft,
            lower_altitude_datum: best.item.lower_altitude_datum,
            upper_ft: best.item.upper_ft,
            altitude_datum: best.item.altitude_datum,
            geometry: best_geom_item.and_then(|i| i.geometry.clone()),
            world_notice: best.item.world_notice.clone(),
            last_updated_utc_s: updated_s,
            confirmed_utc_s: best.confirmed_utc_s,
            has_graphic_tfr,
            briefing_passing: hint.and_then(|h| h.passing.clone()),
            primary_item: best.item.clone(),
        })
    }

    fn record_nms_envelope_health(
        &mut self,
        source_id: &str,
        scope_key: &str,
        env: &NmsEnvelope,
        etag: Option<String>,
        as_of_s: i64,
        now_utc_s: i64,
    ) {
        self.planner
            .mark_scope_success(scope_key, now_utc_s, env.cursor_utc.clone(), etag.clone());
        let health = self
            .health
            .entry(source_id.to_owned())
            .or_insert_with(|| SourceHealth::new(source_id));
        health.record_success(
            as_of_s,
            env.cursor_utc.clone(),
            etag,
            &env.coverage,
            &env.upstream_status,
        );
        if env.stale || env.upstream_status != "ok" {
            health.last_error = Some(env.upstream_status.clone());
        }
        self.meta_dirty = true;
    }

    fn apply_wire_tombstone(
        &mut self,
        source_id: &str,
        tomb: &NmsTombstone,
        now_utc_s: i64,
        summary: &mut NoticeDeltaSummary,
    ) {
        let (wire_key, notam_id, withdrawn_s, reason) = match tomb {
            NmsTombstone::Server {
                notam,
                cancelled_at_utc,
                replaced_by,
            } => {
                let wire = if !notam.canonical_key.is_empty() {
                    CanonicalKey::from_wire_key(&notam.canonical_key).as_wire_key()
                } else {
                    parse_canonical_key(&notam.notam_id, Some(&notam.location)).as_wire_key()
                };
                let r = replaced_by.as_deref().map_or_else(
                    || "cancelled".to_owned(),
                    |rep| format!("replaced_by:{rep}"),
                );
                let ts = parse_rfc3339_unix_s(cancelled_at_utc).unwrap_or(now_utc_s);
                (wire, notam.notam_id.clone(), ts, r)
            }
            NmsTombstone::Compact {
                notam_id,
                canonical_key,
                withdrawn_utc,
                reason,
            } => {
                let wire = if !canonical_key.is_empty() {
                    CanonicalKey::from_wire_key(canonical_key).as_wire_key()
                } else {
                    parse_canonical_key(notam_id, None).as_wire_key()
                };
                let ts = parse_rfc3339_unix_s(withdrawn_utc).unwrap_or(now_utc_s);
                let r = if reason.is_empty() {
                    "cancelled".to_owned()
                } else {
                    reason.clone()
                };
                (wire, notam_id.clone(), ts, r)
            }
        };
        let entry = ClientTombstone {
            canonical_key: wire_key,
            notam_id,
            source_id: source_id.to_owned(),
            withdrawn_utc_s: withdrawn_s,
            reason,
        };
        self.retire_key(&entry, summary);
    }

    fn apply_wire_item(
        &mut self,
        source_id: &str,
        item: &NmsNotamItem,
        now_utc_s: i64,
        summary: &mut NoticeDeltaSummary,
    ) {
        let wire_key = if !item.canonical_key.is_empty() {
            CanonicalKey::from_wire_key(&item.canonical_key).as_wire_key()
        } else {
            parse_canonical_key(&item.notam_id, Some(&item.location)).as_wire_key()
        };
        let updated_s = parse_rfc3339_unix_s(&item.last_updated_utc).unwrap_or(now_utc_s);

        if item.cancelled {
            let tomb = ClientTombstone {
                canonical_key: wire_key,
                notam_id: item.notam_id.clone(),
                source_id: source_id.to_owned(),
                withdrawn_utc_s: updated_s,
                reason: "cancelled".to_owned(),
            };
            self.retire_key(&tomb, summary);
            return;
        }
        if let Some(existing_tomb) = self.tombstones.get(&wire_key)
            && updated_s <= existing_tomb.withdrawn_utc_s
        {
            summary.ignored_tombstoned = summary.ignored_tombstoned.wrapping_add(1);
            return;
        }
        if !self.allow_test_notams
            && env_gate::is_test_or_regression_notam(&item.notam_id, &item.text, &item.raw_text)
        {
            return;
        }
        let mut normalized_item = item.clone();
        normalized_item.canonical_key = wire_key.clone();
        Self::refine_item_geometry(&mut normalized_item);
        self.contributions.insert(
            (source_id.to_owned(), wire_key.clone()),
            StoredContribution {
                item: normalized_item,
                confirmed_utc_s: now_utc_s,
            },
        );
        self.stage_contribution_upsert(source_id, &wire_key);
        summary.ingested = summary.ingested.wrapping_add(1);
    }

    pub(super) fn refine_item_geometry(item: &mut NmsNotamItem) {
        let is_intl_or_mil = matches!(
            item.classification,
            NmsClassification::International
                | NmsClassification::Military
                | NmsClassification::LocalMilitary
        );
        let synthetic_centroid = match &item.geometry {
            Some(NmsGeometry::Polygon { coordinates }) if coordinates.len() == 1 => coordinates
                .first()
                .filter(|ring| textgeo::is_synthetic_q_circle(ring, &item.raw_text, is_intl_or_mil))
                .and_then(|ring| textgeo::ring_centroid_lon_lat(ring)),
            _ => None,
        };
        let is_corridor_text = item.text.to_ascii_uppercase().contains("EITHER SIDE")
            || item.raw_text.to_ascii_uppercase().contains("EITHER SIDE");
        let needs_refinement = synthetic_centroid.is_some()
            || is_corridor_text
            || matches!(item.geometry, None | Some(NmsGeometry::Point { .. }));
        if !needs_refinement {
            return;
        }
        if let Some(extracted) = textgeo::extract_text_geometry(&item.text)
            .or_else(|| textgeo::extract_text_geometry(&item.raw_text))
        {
            item.geometry = Some(extracted);
        } else if let Some(centroid) = synthetic_centroid {
            item.geometry = Some(NmsGeometry::Point {
                coordinates: centroid,
            });
        }
    }

    fn retire_key(&mut self, tomb: &ClientTombstone, summary: &mut NoticeDeltaSummary) {
        let keys_to_remove: Vec<(String, String)> = self
            .contributions
            .keys()
            .filter(|(_, wk)| wk == &tomb.canonical_key)
            .cloned()
            .collect();
        for (src, wk) in keys_to_remove {
            self.contributions.remove(&(src.clone(), wk.clone()));
            self.stage_contribution_delete(&src, &wk);
        }
        self.tombstones
            .insert(tomb.canonical_key.clone(), tomb.clone());
        self.stage_tombstone_upsert(tomb);
        summary.retired = summary.retired.wrapping_add(1);
    }
}
