//! Retention pruning (TTL, expired grace, LRU, briefing archive) and status badge synthesis.

use super::NotamCoordinator;
use crate::key::parse_canonical_key;
use crate::model::{BriefingItemBadgeEntry, BriefingItemStatusBadge, PruneReport};
use crate::source::{
    BRIEFING_RETENTION_LIMIT, BRIEFING_TTL_S, EXPIRED_GRACE_S, HARD_EVICT_STALE_S,
    MAX_CACHED_CONTRIBUTIONS, TOMBSTONE_TTL_S,
};
use crate::wire::{NmsKeyword, parse_rfc3339_unix_s};

impl NotamCoordinator {
    /// Prunes expired contributions (1h grace), stale unconfirmed items (24h), old tombstones,
    /// old briefing archives (>3 or >24h), and excess non-exempt LRU contributions.
    pub fn prune(&mut self, now_utc_s: i64) -> PruneReport {
        let mut report = PruneReport::default();
        self.prune_tombstones(now_utc_s, &mut report);
        self.prune_contributions(now_utc_s, &mut report);
        self.prune_tfr_catalog(now_utc_s, &mut report);
        self.prune_lru(&mut report);
        self.prune_briefings(now_utc_s, &mut report);
        report
    }

    fn prune_tfr_catalog(&mut self, now_utc_s: i64, report: &mut PruneReport) {
        let checked = self.tfr_catalog.checked_at();
        if checked != 0 && now_utc_s.saturating_sub(checked) > HARD_EVICT_STALE_S {
            let count = self.tfr_catalog.notice_ids().len();
            self.tfr_catalog = flightdeck_map::airspace::tfr::TfrCatalog::default();
            self.tfr_dirty = true;
            self.meta_dirty = true;
            report.stale_removed = report.stale_removed.saturating_add(count);
        }
    }

    /// Live comparison badges for retained briefing items against NMS & UTC expiry.
    #[must_use]
    pub fn briefing_status_badges(
        &self,
        briefing_id: &str,
        now_utc_s: i64,
    ) -> Vec<BriefingItemBadgeEntry> {
        let Some(entry) = self.briefings.iter().find(|b| b.briefing_id == briefing_id) else {
            return Vec::new();
        };
        let fused = self.fused_map(now_utc_s);
        let mut badges = Vec::with_capacity(entry.items.len());
        for item in &entry.items {
            let wire = parse_canonical_key(&item.id, Some(&item.code)).as_wire_key();
            if let Some(tomb) = self.tombstones.get(&wire) {
                badges.push(BriefingItemBadgeEntry {
                    item_id: item.id.clone(),
                    canonical_key: wire,
                    status: BriefingItemStatusBadge::CancelledByNms,
                    detail: tomb.reason.clone(),
                });
                continue;
            }
            if let Some(end) = item.effective.as_ref().and_then(|e| e.end)
                && (end as i64) < now_utc_s
            {
                badges.push(BriefingItemBadgeEntry {
                    item_id: item.id.clone(),
                    canonical_key: wire,
                    status: BriefingItemStatusBadge::Expired,
                    detail: "Expired".to_owned(),
                });
                continue;
            }
            if let Some(live) = fused.get(&wire)
                && live.last_updated_utc_s > entry.fetched_utc_s
            {
                badges.push(BriefingItemBadgeEntry {
                    item_id: item.id.clone(),
                    canonical_key: wire,
                    status: BriefingItemStatusBadge::UpdatedByNms,
                    detail: "Updated by NMS".to_owned(),
                });
                continue;
            }
            badges.push(BriefingItemBadgeEntry {
                item_id: item.id.clone(),
                canonical_key: wire,
                status: BriefingItemStatusBadge::Active,
                detail: String::new(),
            });
        }
        badges
    }

    fn prune_tombstones(&mut self, now_utc_s: i64, report: &mut PruneReport) {
        let expired: Vec<String> = self
            .tombstones
            .iter()
            .filter(|(_, t)| now_utc_s.saturating_sub(t.withdrawn_utc_s) > TOMBSTONE_TTL_S)
            .map(|(k, _)| k.clone())
            .collect();
        for key in expired {
            self.tombstones.remove(&key);
            self.stage_tombstone_delete(&key);
            report.tombstones_removed = report.tombstones_removed.wrapping_add(1);
        }
    }

    fn prune_contributions(&mut self, now_utc_s: i64, report: &mut PruneReport) {
        let mut to_remove = Vec::new();
        for (k, entry) in &self.contributions {
            if now_utc_s.saturating_sub(entry.confirmed_utc_s) > HARD_EVICT_STALE_S {
                to_remove.push((k.clone(), true));
                continue;
            }
            if let Some(end) = entry
                .item
                .effective_end_utc
                .as_deref()
                .and_then(parse_rfc3339_unix_s)
                && now_utc_s.saturating_sub(end) > EXPIRED_GRACE_S
            {
                to_remove.push((k.clone(), false));
            }
        }
        for ((src, wk), is_stale) in to_remove {
            self.contributions.remove(&(src.clone(), wk.clone()));
            self.stage_contribution_delete(&src, &wk);
            if is_stale {
                report.stale_removed = report.stale_removed.wrapping_add(1);
            } else {
                report.expired_removed = report.expired_removed.wrapping_add(1);
            }
        }
    }

    fn prune_lru(&mut self, report: &mut PruneReport) {
        if self.contributions.len() <= MAX_CACHED_CONTRIBUTIONS {
            return;
        }
        let excess = self
            .contributions
            .len()
            .saturating_sub(MAX_CACHED_CONTRIBUTIONS);
        let mut candidates: Vec<(i64, String, String)> = self
            .contributions
            .iter()
            .filter(|((_, _), entry)| entry.item.keyword != NmsKeyword::Tfr)
            .map(|((src, wk), entry)| (entry.confirmed_utc_s, src.clone(), wk.clone()))
            .collect();
        candidates.sort_by_key(|c| c.0);
        for (_, src, wk) in candidates.into_iter().take(excess) {
            self.contributions.remove(&(src.clone(), wk.clone()));
            self.stage_contribution_delete(&src, &wk);
            report.lru_removed = report.lru_removed.wrapping_add(1);
        }
    }

    fn prune_briefings(&mut self, now_utc_s: i64, report: &mut PruneReport) {
        let existing = std::mem::take(&mut self.briefings);
        let mut kept = Vec::with_capacity(existing.len());
        for b in existing {
            if now_utc_s.saturating_sub(b.fetched_utc_s) > BRIEFING_TTL_S {
                if let Some(p) = b.pdf_path {
                    report.removed_pdf_paths.push(p);
                }
                self.stage_briefing_delete(&b.briefing_id);
                report.briefings_removed = report.briefings_removed.wrapping_add(1);
            } else {
                kept.push(b);
            }
        }
        while kept.len() > BRIEFING_RETENTION_LIMIT {
            let evicted = kept.remove(0);
            if let Some(p) = evicted.pdf_path {
                report.removed_pdf_paths.push(p);
            }
            self.stage_briefing_delete(&evicted.briefing_id);
            report.briefings_removed = report.briefings_removed.wrapping_add(1);
        }
        self.briefings = kept;
    }
}
