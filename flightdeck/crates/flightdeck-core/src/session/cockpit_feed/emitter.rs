//! Zero-allocation `CockpitFeed` state emitter (strict Aircraft Body frame isolation)
//! and throttled `TrafficBatch` encoder.

use super::{
    MAX_BODY_RATE_RPS, MAX_RATE_DT_S, MIN_RATE_DT_S, PANEL_AHRS_FRESH_MS, PANEL_GNSS_FRESH_MS,
    TRAFFIC_TX_INTERVAL_US,
};
use crate::fusion::math::{Quat64, Vec3};
use crate::session::FlightDeckSession;
use flightdeck_link::cockpit_feed::{
    COCKPIT_FEED_VERSION, CockpitFrameHeader, CockpitMsgType, CockpitStatePayload,
    FLAG_HAS_AIRDATA, FLAG_HAS_ATTITUDE, FLAG_HAS_POSITION, FLAG_HAS_RATES, FLAG_MOUNT_CAGED,
    MAX_TRAFFIC_BATCH_TARGETS, PRIO_CAGED_DEVICE_IMU_GNSS, PRIO_CONNEXT_AHRS_GNSS,
    PRIO_CONNEXT_AHRS_ONLY, PRIO_CONNEXT_GNSS_ONLY, PRIO_GDL90_AHRS_GNSS, PRIO_GDL90_AHRS_ONLY,
    PRIO_GDL90_GNSS_ONLY, SRC_CAGED_DEVICE_IMU, SRC_CONNEXT_AHRS, SRC_CONNEXT_GNSS,
    SRC_DEVICE_GNSS, SRC_GDL90_AHRS, SRC_GDL90_GNSS, STATE_FRAME_LEN, TrafficBatchEntry,
    TrafficBatchPayload, encode_state_frame, encode_traffic_batch_frame,
};
use flightdeck_link::traffic::{SOURCE_MASK_PANEL, TrafficDisplayTarget};
use flightdeck_ownship::telemetry::{FEET_TO_METRES, OwnshipState, TelemetryGroup};
use std::collections::BTreeMap;

fn is_fresh(stamp: Option<u64>, now_ms: u64, window_ms: u64) -> bool {
    stamp.is_some_and(|t| now_ms.saturating_sub(t) <= window_ms)
}

fn fill_position_fields(
    out: &mut CockpitStatePayload,
    flags: &mut u8,
    src: &OwnshipState,
    now_ms: u64,
) {
    if let (Some(lat), Some(lon)) = (src.latitude_deg, src.longitude_deg)
        && src.gnss_valid
        && lat.is_finite()
        && lon.is_finite()
    {
        out.lat_deg = lat;
        out.lon_deg = lon;
        if let Some(alt_m) = src.gnss_altitude_m.filter(|v| v.is_finite()) {
            out.alt_msl_m = alt_m as f32;
        }
        if let Some(gs) = src.ground_speed_kt.filter(|v| v.is_finite()) {
            out.gs_kt = gs as f32;
        }
        if let Some(trk) = src.ground_track_true_deg.filter(|v| v.is_finite()) {
            out.track_true_deg = trk as f32;
        }
        *flags |= FLAG_HAS_POSITION;
    }
    let pa_fresh = src
        .clock
        .age_ms(TelemetryGroup::PressureAltitude, now_ms)
        .is_some_and(|a| a <= PANEL_GNSS_FRESH_MS as f64);
    if pa_fresh && let Some(pa) = src.pressure_altitude_ft.filter(|v| v.is_finite()) {
        out.baro_alt_ft = pa as f32;
        *flags |= FLAG_HAS_AIRDATA;
    }
    if let Some(ias) = src.indicated_airspeed_kt.filter(|v| v.is_finite()) {
        out.ias_kt = ias as f32;
        *flags |= FLAG_HAS_AIRDATA;
    }
    if let Some(vsi) = src.vertical_speed_fpm.filter(|v| v.is_finite()) {
        out.vsi_fpm = vsi as f32;
        *flags |= FLAG_HAS_AIRDATA;
    }
    if let Some(mh) = src.magnetic_heading_deg.filter(|v| v.is_finite()) {
        out.heading_mag_deg = mh as f32;
    }
}

fn panel_body_quat(own: &OwnshipState) -> Option<Quat64> {
    let (pitch, roll) = (own.pitch_deg?, own.roll_deg?);
    let hdg = own
        .true_heading_deg
        .or(own.magnetic_heading_deg)
        .or(own.ground_track_true_deg)?;
    if !pitch.is_finite() || !roll.is_finite() || !hdg.is_finite() {
        return None;
    }
    Some(Quat64::from_aviation_euler(hdg, pitch, roll))
}

fn estimate_panel_rates(
    prev: &mut Option<(Quat64, u64)>,
    ewma: &mut Vec3,
    curr: Quat64,
    now_mono_us: u64,
) -> (Vec3, bool) {
    let mut valid = false;
    if let Some((q_prev, t_prev)) = *prev {
        let dt_s = (now_mono_us.saturating_sub(t_prev) as f64) * 1e-6;
        if (MIN_RATE_DT_S..=MAX_RATE_DT_S).contains(&dt_s) {
            let inst = Quat64::body_rate_between(q_prev, curr, dt_s, MAX_BODY_RATE_RPS);
            *ewma = ewma.scale(0.35).add(inst.scale(0.65));
            valid = true;
        } else if dt_s > MAX_RATE_DT_S {
            *ewma = Vec3::default();
        }
    }
    *prev = Some((curr, now_mono_us));
    (*ewma, valid)
}

pub(super) fn encode_state(
    sess: &mut FlightDeckSession,
    now_mono_us: u64,
    out_buf: &mut [u8; STATE_FRAME_LEN],
) -> Option<usize> {
    if !sess.cockpit_feed.enabled {
        return None;
    }
    let key = *sess.cockpit_feed.active_key()?;
    let now_ms = sess.cockpit_feed.last_panel_rx_ms.max(sess.last_render_ms);
    let mut payload = CockpitStatePayload {
        tx_mono_us: now_mono_us,
        rx_to_tx_us: sess.cockpit_feed.last_panel_rx_mono_us.map_or(0, |rx| {
            now_mono_us.saturating_sub(rx).min(u32::MAX as u64) as u32
        }),
        ..CockpitStatePayload::default()
    };
    let (prio, flags) = populate_state_payload(sess, &mut payload, now_mono_us, now_ms)?;
    let next_seq = sess.cockpit_feed.seq.wrapping_add(1);
    sess.cockpit_feed.seq = next_seq;
    let hdr = CockpitFrameHeader {
        version: COCKPIT_FEED_VERSION,
        msg_type: CockpitMsgType::AttitudeNavState,
        source_priority: prio,
        flags,
        sender_id: sess.cockpit_feed.sender_id,
        seq: next_seq,
        nonce_epoch: sess.cockpit_feed.nonce_epoch,
    };
    let len = encode_state_frame(&key, &hdr, &payload, out_buf).ok()?;
    sess.cockpit_feed.tx_packets = sess.cockpit_feed.tx_packets.wrapping_add(1);
    Some(len)
}

fn populate_state_payload(
    sess: &mut FlightDeckSession,
    payload: &mut CockpitStatePayload,
    now_mono_us: u64,
    now_ms: u64,
) -> Option<(u8, u8)> {
    let cf = &sess.cockpit_feed;
    let connext_ahrs = is_fresh(cf.last_connext_ahrs_ms, now_ms, PANEL_AHRS_FRESH_MS);
    let gdl_ahrs = is_fresh(cf.last_gdl90_ahrs_ms, now_ms, PANEL_AHRS_FRESH_MS);
    let connext_gnss = is_fresh(cf.last_connext_gnss_ms, now_ms, PANEL_GNSS_FRESH_MS);
    let gdl_gnss = is_fresh(cf.last_gdl90_gnss_ms, now_ms, PANEL_GNSS_FRESH_MS);
    let caged_quat = sess.fusion.caged_imu_body_quat(now_ms);
    let mut flags = 0_u8;

    if connext_ahrs || gdl_ahrs {
        // Strict Aircraft Body rule: NEVER mix uncaged host device IMU when panel AHRS is live.
        let q = panel_body_quat(&sess.ownship)?;
        payload.att_quat_body_to_enu = [q.w as f32, q.x as f32, q.y as f32, q.z as f32];
        flags |= FLAG_HAS_ATTITUDE;
        let (rates, has_rates) = estimate_panel_rates(
            &mut sess.cockpit_feed.prev_panel_quat,
            &mut sess.cockpit_feed.ewma_body_rates,
            q,
            now_mono_us,
        );
        if has_rates {
            payload.body_rates_rps = [rates.x as f32, rates.y as f32, rates.z as f32];
            flags |= FLAG_HAS_RATES;
        }
        payload.source_mask |= if connext_ahrs {
            SRC_CONNEXT_AHRS
        } else {
            SRC_GDL90_AHRS
        };
        if connext_gnss || gdl_gnss {
            fill_position_fields(payload, &mut flags, &sess.ownship, now_ms);
            payload.source_mask |= if connext_gnss {
                SRC_CONNEXT_GNSS
            } else {
                SRC_GDL90_GNSS
            };
        }
        let has_pos = (flags & FLAG_HAS_POSITION) != 0;
        let prio = match (connext_ahrs, has_pos) {
            (true, true) => PRIO_CONNEXT_AHRS_GNSS,
            (true, false) => PRIO_CONNEXT_AHRS_ONLY,
            (false, true) => PRIO_GDL90_AHRS_GNSS,
            (false, false) => PRIO_GDL90_AHRS_ONLY,
        };
        return Some((prio, flags));
    }
    if connext_gnss || gdl_gnss {
        fill_position_fields(payload, &mut flags, &sess.ownship, now_ms);
        payload.source_mask |= if connext_gnss {
            SRC_CONNEXT_GNSS
        } else {
            SRC_GDL90_GNSS
        };
        if let Some(q) = caged_quat {
            attach_caged_imu(payload, &mut flags, q, sess.fusion.last_body_gyro_rps());
        }
        let prio = if connext_gnss {
            PRIO_CONNEXT_GNSS_ONLY
        } else {
            PRIO_GDL90_GNSS_ONLY
        };
        return Some((prio, flags));
    }
    let q = caged_quat?;
    attach_caged_imu(payload, &mut flags, q, sess.fusion.last_body_gyro_rps());
    if let Some(dg) = sess.fusion.device_gnss_snapshot(now_ms) {
        fill_position_fields(payload, &mut flags, dg, now_ms);
        payload.source_mask |= SRC_DEVICE_GNSS;
    }
    Some((PRIO_CAGED_DEVICE_IMU_GNSS, flags))
}

fn attach_caged_imu(
    payload: &mut CockpitStatePayload,
    flags: &mut u8,
    q: Quat64,
    gyro: Option<Vec3>,
) {
    payload.att_quat_body_to_enu = [q.w as f32, q.x as f32, q.y as f32, q.z as f32];
    *flags |= FLAG_HAS_ATTITUDE | FLAG_MOUNT_CAGED;
    payload.source_mask |= SRC_CAGED_DEVICE_IMU;
    if let Some(g) = gyro {
        payload.body_rates_rps = [g.x as f32, g.y as f32, g.z as f32];
        *flags |= FLAG_HAS_RATES;
    }
}

pub(super) fn encode_traffic(sess: &mut FlightDeckSession, now_mono_us: u64) -> Option<Vec<u8>> {
    if !sess.cockpit_feed.enabled || !sess.planet.is_earth_wgs84() {
        return None;
    }
    if let Some(last_tx) = sess.cockpit_feed.last_traffic_tx_mono_us
        && now_mono_us.saturating_sub(last_tx) < TRAFFIC_TX_INTERVAL_US
    {
        return None;
    }
    let key = *sess.cockpit_feed.active_key()?;
    let now_ms = sess.cockpit_feed.last_panel_rx_ms.max(sess.last_render_ms);
    let now_us = now_ms.saturating_mul(1_000);
    let ownship_icao24 = sess
        .panel_ownship
        .as_ref()
        .or(sess.gdl90_ownship.as_ref())
        .map_or(0, |id| id.mode_s_code & 0x00FF_FFFF);
    let targets = collect_traffic_batch_entries(sess, now_ms, now_us);
    if targets.is_empty() {
        return None;
    }
    let next_seq = sess.cockpit_feed.seq.wrapping_add(1);
    sess.cockpit_feed.seq = next_seq;
    let hdr = CockpitFrameHeader {
        version: COCKPIT_FEED_VERSION,
        msg_type: CockpitMsgType::TrafficBatch,
        source_priority: PRIO_CONNEXT_AHRS_GNSS,
        flags: 0,
        sender_id: sess.cockpit_feed.sender_id,
        seq: next_seq,
        nonce_epoch: sess.cockpit_feed.nonce_epoch,
    };
    let batch = TrafficBatchPayload {
        tx_mono_us: now_mono_us,
        ownship_icao24,
        targets,
    };
    let bytes = encode_traffic_batch_frame(&key, &hdr, &batch).ok()?;
    sess.cockpit_feed.last_traffic_tx_mono_us = Some(now_mono_us);
    sess.cockpit_feed.tx_packets = sess.cockpit_feed.tx_packets.wrapping_add(1);
    Some(bytes)
}

fn collect_traffic_batch_entries(
    sess: &mut FlightDeckSession,
    now_ms: u64,
    now_us: u64,
) -> Vec<TrafficBatchEntry> {
    let extra_ids = sess.active_ownship_identities();
    let (mut list, _pic) = sess.traffic.snapshot(
        &sess.ownship,
        &extra_ids,
        sess.fallback_earth_anchor,
        &sess.planet,
        sess.designated_track_id,
        now_ms,
    );
    list.retain(|t| !t.ownship_shadow);
    sess.filter_xr_traffic(&mut list);
    list.sort_by(|a, b| {
        b.threat
            .cmp(&a.threat)
            .then_with(|| {
                ((b.source_mask & SOURCE_MASK_PANEL) != 0)
                    .cmp(&((a.source_mask & SOURCE_MASK_PANEL) != 0))
            })
            .then_with(|| a.slant_range_nm.total_cmp(&b.slant_range_nm))
            .then_with(|| a.track_id.cmp(&b.track_id))
    });
    let raw_positions: BTreeMap<u64, (u64, f64, f64)> = sess
        .traffic
        .engine()
        .snapshots()
        .filter_map(|h| {
            let snap = h.snapshot();
            let pos = snap.position.as_ref()?;
            Some((
                snap.id.get(),
                (
                    pos.time.observed_at_micros,
                    pos.value.latitude_deg,
                    pos.value.longitude_deg,
                ),
            ))
        })
        .collect();
    let mut targets = Vec::with_capacity(list.len().min(MAX_TRAFFIC_BATCH_TARGETS));
    for mut t in list.into_iter().take(MAX_TRAFFIC_BATCH_TARGETS) {
        // Pack the unextrapolated raw fix alongside its observation age so the receiver
        // extrapolates exactly once instead of double-extrapolating and snapping back.
        let obs_age_ms = if let Some(&(obs_us, raw_lat, raw_lon)) = raw_positions.get(&t.track_id) {
            t.latitude_deg = raw_lat;
            t.longitude_deg = raw_lon;
            (now_us.saturating_sub(obs_us) / 1_000).min(u16::MAX as u64) as u16
        } else {
            0
        };
        targets.push(pack_traffic_entry(&t, obs_age_ms));
    }
    targets
}

fn pack_traffic_entry(t: &TrafficDisplayTarget, obs_age_ms: u16) -> TrafficBatchEntry {
    let icao24 = u32::from_str_radix(&t.address_hex, 16).unwrap_or(0) & 0x00FF_FFFF;
    let mut callsign = [0_u8; 8];
    let bytes = t.callsign.as_bytes();
    let n = bytes.len().min(8);
    if let (Some(dst), Some(src)) = (callsign.get_mut(..n), bytes.get(..n)) {
        dst.copy_from_slice(src);
    }
    let vs_fpm = i32::from(t.vertical_trend) * 500;
    let mut flags = 0_u8;
    if !t.on_ground {
        flags |= 1;
    }
    if t.threat >= flightdeck_link::traffic::TrafficThreat::TrafficAdvisory {
        flags |= 2;
    }
    TrafficBatchEntry {
        icao24,
        lat_deg: t.latitude_deg,
        lon_deg: t.longitude_deg,
        alt_ft: (f64::from(t.altitude_msl_m) / FEET_TO_METRES) as f32,
        track_deg: t.track_true_deg.unwrap_or(f32::NAN),
        gs_kt: t.ground_speed_kt,
        vs_fpm,
        callsign,
        source_mask: t.source_mask,
        flags,
        obs_age_ms,
    }
}
