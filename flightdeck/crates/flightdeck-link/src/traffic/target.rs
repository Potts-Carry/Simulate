//! Display target assembly and coordinator candidate collection.

use super::dedup::{ProjectedCandidate, SourceLedger};
use super::ownship_icao::{accumulate_counts, is_ownship_track};
use super::phase::{TrafficDisplayTier, TrafficFilterMode};
use super::projection::{
    ProjectedRelative, classify_threat, delivery_code, format_placard_and_trend, resolve_relative,
    snapshot_velocity_ned,
};
use super::{
    METRES_PER_NM, SurveillanceSourceCounts, TrafficCoordinator, TrafficDisplayTarget,
    TrafficThreat,
};
use flightdeck_ownship::telemetry::{FEET_TO_METRES, KNOTS_TO_MPS, OwnshipIdentity, OwnshipState};
use world::surveillance::TrackSnapshot;
use world::traffic::{Ownship, TrafficRefusal};

impl TrafficCoordinator {
    pub(super) fn prepare_ownship_sync(
        &mut self,
        ownship: &OwnshipState,
        extra_identities: &[OwnshipIdentity],
    ) -> Vec<OwnshipIdentity> {
        let mut all_ids: Vec<OwnshipIdentity> = extra_identities.to_vec();
        if let Some(own_id) = &ownship.identity {
            all_ids.push(own_id.clone());
        }
        self.sync_ownship_identities(if self.omit_ownship_adsb {
            &all_ids
        } else {
            &[]
        });
        all_ids
    }

    pub(super) fn collect_projected_candidates(
        &self,
        own_world: &Ownship,
        all_ids: &[OwnshipIdentity],
        has_live_own_gnss: bool,
        now_us: u64,
        counts: &mut SurveillanceSourceCounts,
    ) -> Vec<ProjectedCandidate> {
        let mut out = Vec::with_capacity(self.engine.track_count());
        for handle in self.engine.snapshots() {
            let track = handle.snapshot();
            let rel = match resolve_relative(own_world, track, now_us) {
                Ok(rel) => rel,
                Err(TrafficRefusal::OwnshipShadow { .. }) => {
                    accumulate_counts(counts, track, true);
                    continue;
                }
                Err(_) => continue,
            };
            let is_shadow = is_ownship_track(track, &rel, all_ids, has_live_own_gnss);
            accumulate_counts(counts, track, is_shadow && self.omit_ownship_adsb);
            if self.omit_ownship_adsb && is_shadow {
                continue;
            }
            let target =
                build_display_target_for(track, &rel, is_shadow, &self.source_ledger, now_us);
            out.push(ProjectedCandidate {
                has_explicit_callsign: track.callsign.is_some(),
                has_relative_altitude: rel.above_ownship_m.is_some(),
                has_altitude: track.pressure_altitude_ft.is_some()
                    || track.geometric_altitude_ft.is_some(),
                has_velocity: track
                    .velocity
                    .is_some_and(|v| v.value.ground_speed_kt.is_some()),
                snapshot: track.clone(),
                target,
            });
        }
        out
    }
}

fn build_display_target_for(
    track: &TrackSnapshot,
    rel: &ProjectedRelative,
    is_ownship_shadow: bool,
    ledger: &SourceLedger,
    now_us: u64,
) -> TrafficDisplayTarget {
    build_display_target(
        track,
        rel,
        is_ownship_shadow,
        ledger.active_mask(track, now_us),
        ledger.has_active_alert(track, now_us),
    )
}

pub(super) fn build_display_target(
    track: &TrackSnapshot,
    rel: &ProjectedRelative,
    is_ownship_shadow: bool,
    source_mask: u8,
    panel_ta_override: bool,
) -> TrafficDisplayTarget {
    let address_hex = format!("{:06X}", track.key.address & 0x00FF_FFFF);
    let callsign = track
        .callsign
        .as_ref()
        .map_or_else(|| address_hex.clone(), |cs| cs.value.text.clone());
    let delivery = track
        .position
        .as_ref()
        .map_or(world::surveillance::DeliveryPath::Unspecified, |p| {
            p.provenance.source.delivery
        });
    let alt_msl_m = rel
        .pressure_altitude_ft
        .or_else(|| track.geometric_altitude_ft.map(|a| a.value))
        .map_or(0.0, |ft| f64::from(ft) * FEET_TO_METRES);
    let up_m = rel.above_ownship_m.unwrap_or(0.0);
    let slant_range_nm = (libm::hypot(rel.horizontal_range_m, up_m) / METRES_PER_NM) as f32;
    let rel_alt_hundreds = ((up_m / FEET_TO_METRES) / 100.0).round() as i32;
    let vel_ned = snapshot_velocity_ned(track);
    let gs_kt = track
        .velocity
        .and_then(|v| v.value.ground_speed_kt)
        .unwrap_or_else(|| libm::hypot(vel_ned.north_m, vel_ned.east_m) / KNOTS_TO_MPS);
    let (vertical_trend, placard) =
        format_placard_and_trend(&callsign, rel_alt_hundreds, slant_range_nm, -vel_ned.down_m);
    let threat = resolve_target_threat(rel, is_ownship_shadow, panel_ta_override);
    let (time_to_cpa_s, cpa_horizontal_m) = rel.cpa.unwrap_or((0.0, rel.horizontal_range_m));
    TrafficDisplayTarget {
        track_id: track.id.get(),
        address_hex,
        callsign,
        placard,
        latitude_deg: rel.lat_deg,
        longitude_deg: rel.lon_deg,
        altitude_msl_m: alt_msl_m as f32,
        ground_speed_kt: gs_kt as f32,
        offset_enu_m: [rel.east_m as f32, rel.north_m as f32, up_m as f32],
        velocity_enu_mps: [
            vel_ned.east_m as f32,
            vel_ned.north_m as f32,
            (-vel_ned.down_m) as f32,
        ],
        track_true_deg: track_course_deg(track),
        slant_range_nm,
        rel_altitude_hundreds_ft: rel_alt_hundreds,
        vertical_trend,
        time_to_cpa_s: time_to_cpa_s as f32,
        cpa_horizontal_m: cpa_horizontal_m as f32,
        threat,
        on_ground: track.air_ground.and_then(|ag| ag.value.is_airborne()) == Some(false),
        active: rel.active,
        delivery_code: delivery_code(delivery),
        source_mask,
        ownship_shadow: is_ownship_shadow,
        display_tier: TrafficDisplayTier::BackgroundTraffic,
        visible_in_filter: true,
        altitude_tag: String::new(),
    }
}

fn resolve_target_threat(
    rel: &ProjectedRelative,
    is_ownship_shadow: bool,
    panel_ta_override: bool,
) -> TrafficThreat {
    let base = if is_ownship_shadow {
        TrafficThreat::Other
    } else {
        classify_threat(rel)
    };
    if !is_ownship_shadow && panel_ta_override {
        base.max(TrafficThreat::TrafficAdvisory)
    } else {
        base
    }
}

fn track_course_deg(track: &TrackSnapshot) -> Option<f32> {
    track
        .velocity
        .and_then(|v| v.value.track_angle_deg_true.or(v.value.heading_deg))
        .map(|deg| deg.rem_euclid(360.0) as f32)
}

#[allow(dead_code)]
const fn _filter_mode_anchor(_: TrafficFilterMode) {}
