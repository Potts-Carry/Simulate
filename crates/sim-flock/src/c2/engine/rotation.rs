//! Battery rotation: low agents go home to recharge, and charged reserves take their places.

use super::C2Engine;
use crate::c2::types::{
    BatteryRotationPolicy, C2Event, MAX_COHORTS, TransferCriteria, TransferFraction,
};
use crate::soa::AgentBuffers;

impl C2Engine {
    /// Runs automatic battery threshold RTB routing, recharge graduation, and reserve backfill.
    pub fn apply_battery_rotation(&mut self, buffers: &mut AgentBuffers, time_s: f32) {
        let Some(policy) = self.rotation_policy.clone() else {
            return;
        };
        if !policy.enabled {
            return;
        }
        self.rotate_low_battery_to_rtb(&policy, buffers, time_s);
        self.graduate_recharged_rtb(&policy, buffers, time_s);
        if policy.auto_backfill {
            self.backfill_from_reserve(&policy, buffers, time_s);
        }
    }

    /// Sends the lowest-battery share of a cohort home now, and backfills if the policy says so.
    pub(super) fn trigger_manual_rotation(
        &mut self,
        from_cohort: u8,
        fraction: f32,
        buffers: &mut AgentBuffers,
        time_s: f32,
    ) -> Vec<C2Event> {
        let Some(policy) = self.rotation_policy.clone() else {
            return Vec::new();
        };
        let moved = self.execute_transfer(
            TransferFraction {
                from_cohort,
                to_cohort: policy.rtb_cohort,
                fraction,
                criteria: TransferCriteria::LowestBattery,
            },
            buffers,
        );
        let mut out = Vec::new();
        if moved > 0 {
            if let Some(slot) = self.rotations_rtb.get_mut(usize::from(from_cohort)) {
                *slot = slot.saturating_add(moved as u64);
            }
            if let Some(def) = self.backfill_deficits.get_mut(usize::from(from_cohort)) {
                *def = def.saturating_add(moved);
            }
            let ev = C2Event::RotationRtb {
                time_s,
                from_cohort,
                rtb_cohort: policy.rtb_cohort,
                count: moved,
            };
            self.record_event(ev.clone());
            out.push(ev);
            if policy.auto_backfill {
                out.extend(self.backfill_from_reserve(&policy, buffers, time_s));
            }
        }
        out
    }

    fn rotate_low_battery_to_rtb(
        &mut self,
        policy: &BatteryRotationPolicy,
        buffers: &mut AgentBuffers,
        time_s: f32,
    ) {
        let mut counts = [0_usize; MAX_COHORTS];
        for (cid, &bat) in buffers.cohort_id.iter_mut().zip(buffers.battery_pct.iter()) {
            if policy.active_cohorts.contains(cid) && bat < policy.low_battery_threshold_pct {
                let src = usize::from(*cid);
                *cid = policy.rtb_cohort;
                if let Some(c) = counts.get_mut(src) {
                    *c = c.wrapping_add(1);
                }
            }
        }
        for (src, &count) in counts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            if let Some(slot) = self.rotations_rtb.get_mut(src) {
                *slot = slot.saturating_add(count as u64);
            }
            if let Some(def) = self.backfill_deficits.get_mut(src) {
                *def = def.saturating_add(count);
            }
            self.record_event(C2Event::RotationRtb {
                time_s,
                from_cohort: src as u8,
                rtb_cohort: policy.rtb_cohort,
                count,
            });
        }
    }

    fn graduate_recharged_rtb(
        &mut self,
        policy: &BatteryRotationPolicy,
        buffers: &mut AgentBuffers,
        time_s: f32,
    ) {
        let mut graduated = 0_usize;
        for (cid, &bat) in buffers.cohort_id.iter_mut().zip(buffers.battery_pct.iter()) {
            if *cid == policy.rtb_cohort && bat >= policy.ready_battery_pct {
                *cid = policy.reserve_cohort;
                graduated = graduated.wrapping_add(1);
            }
        }
        if graduated > 0 {
            self.record_event(C2Event::RechargedToReserve {
                time_s,
                count: graduated,
            });
        }
    }

    /// Promotes ready reserve agents into vacated slots and returns the events it recorded.
    fn backfill_from_reserve(
        &mut self,
        policy: &BatteryRotationPolicy,
        buffers: &mut AgentBuffers,
        time_s: f32,
    ) -> Vec<C2Event> {
        let mut recorded = Vec::new();
        if self.backfill_deficits.iter().all(|&need| need == 0) {
            return recorded;
        }
        let mut reserve_ready: Vec<(usize, f32)> = buffers
            .cohort_id
            .iter()
            .zip(buffers.battery_pct.iter())
            .enumerate()
            .filter_map(|(i, (&cid, &bat))| {
                (cid == policy.reserve_cohort && bat >= policy.ready_battery_pct)
                    .then_some((i, bat))
            })
            .collect();
        if reserve_ready.is_empty() {
            return recorded;
        }
        reserve_ready.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut cursor = 0_usize;
        for &target_cid in &policy.active_cohorts {
            let slot_idx = usize::from(target_cid);
            let need = self.backfill_deficits.get(slot_idx).copied().unwrap_or(0);
            if need == 0 || cursor >= reserve_ready.len() {
                continue;
            }
            let take = need.min(reserve_ready.len().saturating_sub(cursor));
            let mut promoted = 0_usize;
            for &(agent_idx, _) in reserve_ready.iter().skip(cursor).take(take) {
                if let Some(cid) = buffers.cohort_id.get_mut(agent_idx) {
                    *cid = target_cid;
                    promoted = promoted.wrapping_add(1);
                }
            }
            cursor = cursor.saturating_add(promoted);
            if let Some(def) = self.backfill_deficits.get_mut(slot_idx) {
                *def = def.saturating_sub(promoted);
            }
            if promoted > 0 {
                if let Some(bf) = self.rotations_backfill.get_mut(slot_idx) {
                    *bf = bf.saturating_add(promoted as u64);
                }
                let ev = C2Event::RotationBackfill {
                    time_s,
                    reserve_cohort: policy.reserve_cohort,
                    to_cohort: target_cid,
                    count: promoted,
                };
                self.record_event(ev.clone());
                recorded.push(ev);
            }
        }
        recorded
    }
}
