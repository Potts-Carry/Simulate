//! Evaluation passes for radar detection, ESM intercepts, and GNSS impairments.

use std::collections::{BTreeMap, BTreeSet};

use sim_oms::{
    AnalyticalLinkEmulator, ApertureGrant, ElementId, LinkChannelRequest, LinkChannelResponse,
    LinkEmulatorPort,
};
use sim_spacetime::SimInstant;

use crate::propagation::{
    bearing_deg_true, dbm_to_mw, detection_probability_from_sinr, free_space_path_loss_db,
    mw_to_dbm, path_loss_db, radar_echo_rx_power_dbm, slant_range_m, thermal_noise_dbm,
};
use crate::{
    EmitterKind, EmitterSpec, EmsoError, EsmInterceptEvent, GnssImpairmentHook,
    RadarTrackObservation, ReceiverSpec,
};

const NOMINAL_GNSS_RX_POWER_DBM: f64 = -130.0;
const GNSS_OUTAGE_JS_DB: f64 = 18.0;
const ESM_MIN_DETECT_POWER_DBM: f64 = -110.0;
const DETECTION_PROB_THRESHOLD: f64 = 0.5;

pub(crate) fn summarize_grants(
    grants: &[ApertureGrant],
) -> (BTreeSet<String>, BTreeSet<String>, u64, u64) {
    let mut blanked = BTreeSet::new();
    let mut inhibited = BTreeSet::new();
    let mut blanking_pulses = 0_u64;
    let mut inhibit_signals = 0_u64;
    for grant in grants {
        if grant.blanking_required {
            blanked.insert(grant.request.requester.0.clone());
            blanking_pulses = blanking_pulses.wrapping_add(1);
        }
        for target in &grant.transmit_inhibit_targets {
            inhibited.insert(target.0.clone());
            inhibit_signals = inhibit_signals.wrapping_add(1);
        }
    }
    (blanked, inhibited, blanking_pulses, inhibit_signals)
}

pub(crate) fn evaluate_radars(
    emitters: &BTreeMap<String, EmitterSpec>,
    receivers: &BTreeMap<String, ReceiverSpec>,
    at: SimInstant,
    blanked: &BTreeSet<String>,
    inhibited: &BTreeSet<String>,
    emulator: &mut AnalyticalLinkEmulator,
) -> Result<(Vec<RadarTrackObservation>, Vec<LinkChannelResponse>), EmsoError> {
    let mut observations = Vec::new();
    let mut links = Vec::new();
    for radar in emitters.values() {
        if !radar.active || radar.kind != EmitterKind::Radar {
            continue;
        }
        let tx_inhibited = inhibited.contains(&radar.id.0);
        let blanking_applied = blanked.contains(&radar.id.0);
        let jammer_mw = in_band_jammer_mw_at_radar(emitters, radar)?;
        let jammer_dbm = (jammer_mw > 0.0).then(|| mw_to_dbm(jammer_mw));
        for target in receivers.values() {
            if !radar.faction.is_hostile_to(target.faction) {
                continue;
            }
            let (obs, link) = score_single_radar_target(
                at,
                radar,
                target,
                jammer_mw,
                jammer_dbm,
                blanking_applied,
                tx_inhibited,
                emulator,
            )?;
            links.push(link);
            observations.push(obs);
        }
    }
    Ok((observations, links))
}

#[allow(clippy::too_many_arguments)]
fn score_single_radar_target(
    at: SimInstant,
    radar: &EmitterSpec,
    target: &ReceiverSpec,
    jammer_mw: f64,
    jammer_dbm: Option<f64>,
    blanking_applied: bool,
    tx_inhibited: bool,
    emulator: &mut AnalyticalLinkEmulator,
) -> Result<(RadarTrackObservation, LinkChannelResponse), EmsoError> {
    let range_m = slant_range_m(&radar.position, &target.position).max(1.0);
    let bearing_deg = bearing_deg_true(&radar.position, &target.position);
    let total_loss_db = path_loss_db(&radar.position, &target.position, radar.center_freq_hz)?;
    let fspl_db = free_space_path_loss_db(range_m, radar.center_freq_hz)?;
    let excess_db = (total_loss_db - fspl_db).max(0.0);
    let link = emulator.evaluate_channel(&LinkChannelRequest {
        link_id: format!("radar:{}:{}", radar.id.0, target.id.0),
        carrier_freq_hz: radar.center_freq_hz,
        range_m,
        tx_power_dbm: radar.tx_power_dbm,
        tx_gain_dbi: radar.tx_gain_dbi,
        rx_gain_dbi: target.rx_gain_dbi,
        noise_figure_db: target.noise_figure_db,
        bandwidth_hz: radar.bandwidth_hz,
        jammer_power_dbm: jammer_dbm,
        at,
    })?;
    let echo_dbm = radar_echo_rx_power_dbm(
        radar.tx_power_dbm,
        radar.tx_gain_dbi,
        radar.center_freq_hz,
        target.rcs_m2,
        range_m,
        excess_db,
    )?;
    let noise_mw = dbm_to_mw(thermal_noise_dbm(radar.bandwidth_hz, 4.0));
    let eff_jam_mw = if blanking_applied {
        jammer_mw * 0.25
    } else {
        jammer_mw
    };
    let snr_db = echo_dbm - mw_to_dbm(noise_mw + eff_jam_mw);
    let js_ratio_db = (eff_jam_mw > 0.0).then(|| mw_to_dbm(eff_jam_mw) - echo_dbm);
    let pd = if tx_inhibited {
        0.0
    } else {
        detection_probability_from_sinr(snr_db, target.min_snr_db)
    };
    Ok((
        RadarTrackObservation {
            radar_id: radar.id.clone(),
            target_id: target.id.clone(),
            range_m,
            bearing_deg,
            signal_loss_db: total_loss_db,
            js_ratio_db,
            snr_db,
            detection_probability: pd,
            detected: pd >= DETECTION_PROB_THRESHOLD,
            blanking_applied,
            transmit_inhibited: tx_inhibited,
        },
        link,
    ))
}

fn in_band_jammer_mw_at_radar(
    emitters: &BTreeMap<String, EmitterSpec>,
    radar: &EmitterSpec,
) -> Result<f64, EmsoError> {
    let mut total_mw = 0.0;
    for jammer in emitters.values() {
        if !jammer.active
            || jammer.kind != EmitterKind::Jammer
            || !radar.faction.is_hostile_to(jammer.faction)
            || !radar.band.overlaps(jammer.band)
        {
            continue;
        }
        let loss_db = path_loss_db(&jammer.position, &radar.position, jammer.center_freq_hz)?;
        let rx_dbm = jammer.tx_power_dbm + jammer.tx_gain_dbi + radar.tx_gain_dbi - loss_db;
        total_mw += dbm_to_mw(rx_dbm);
    }
    Ok(total_mw)
}

pub(crate) fn evaluate_esm(
    emitters: &BTreeMap<String, EmitterSpec>,
    receivers: &BTreeMap<String, ReceiverSpec>,
    at: SimInstant,
    emulator: &mut AnalyticalLinkEmulator,
) -> Result<(Vec<EsmInterceptEvent>, Vec<LinkChannelResponse>), EmsoError> {
    let mut intercepts = Vec::new();
    let mut links = Vec::new();
    for rx in receivers.values() {
        for em in emitters.values() {
            if !em.active || !rx.faction.is_hostile_to(em.faction) || !rx.band.overlaps(em.band) {
                continue;
            }
            let range_m = slant_range_m(&rx.position, &em.position).max(1.0);
            let loss_db = path_loss_db(&em.position, &rx.position, em.center_freq_hz)?;
            let rx_power_dbm = em.tx_power_dbm + em.tx_gain_dbi + rx.rx_gain_dbi - loss_db;
            if rx_power_dbm < ESM_MIN_DETECT_POWER_DBM {
                continue;
            }
            let link = emulator.evaluate_channel(&LinkChannelRequest {
                link_id: format!("esm:{}:{}", rx.id.0, em.id.0),
                carrier_freq_hz: em.center_freq_hz,
                range_m,
                tx_power_dbm: em.tx_power_dbm,
                tx_gain_dbi: em.tx_gain_dbi,
                rx_gain_dbi: rx.rx_gain_dbi,
                noise_figure_db: rx.noise_figure_db,
                bandwidth_hz: rx.bandwidth_hz,
                jammer_power_dbm: None,
                at,
            })?;
            links.push(link);
            intercepts.push(EsmInterceptEvent {
                receiver_id: rx.id.clone(),
                emitter_id: em.id.clone(),
                emitter_kind: em.kind,
                center_freq_hz: em.center_freq_hz,
                bandwidth_hz: em.bandwidth_hz,
                rx_power_dbm,
                bearing_deg: bearing_deg_true(&rx.position, &em.position),
                range_m,
                at,
            });
        }
    }
    Ok((intercepts, links))
}

pub(crate) fn evaluate_gnss(
    emitters: &BTreeMap<String, EmitterSpec>,
    receivers: &BTreeMap<String, ReceiverSpec>,
    at: SimInstant,
) -> Result<Vec<GnssImpairmentHook>, EmsoError> {
    let mut hooks = Vec::new();
    for rx in receivers.values() {
        hooks.push(evaluate_gnss_for_receiver(emitters, &rx.id, rx, at)?);
    }
    Ok(hooks)
}

fn evaluate_gnss_for_receiver(
    emitters: &BTreeMap<String, EmitterSpec>,
    target_id: &ElementId,
    rx: &ReceiverSpec,
    at: SimInstant,
) -> Result<GnssImpairmentHook, EmsoError> {
    let mut jam_mw = 0.0;
    let mut spoof_drag = None;
    let mut spoof_bearing = None;
    for em in emitters.values() {
        if !em.active || !rx.faction.is_hostile_to(em.faction) {
            continue;
        }
        match em.kind {
            EmitterKind::GnssJammer => {
                let loss_db = path_loss_db(&em.position, &rx.position, em.center_freq_hz)?;
                jam_mw += dbm_to_mw(em.tx_power_dbm + em.tx_gain_dbi - loss_db);
            }
            EmitterKind::GnssSpoofer => {
                let loss_db = path_loss_db(&em.position, &rx.position, em.center_freq_hz)?;
                let rx_dbm = em.tx_power_dbm + em.tx_gain_dbi - loss_db;
                if rx_dbm > NOMINAL_GNSS_RX_POWER_DBM + 6.0 {
                    spoof_drag = em.spoof_drag_mps.or(Some(5.0));
                    spoof_bearing = em.spoof_bearing_deg.or(Some(90.0));
                }
            }
            EmitterKind::Radar | EmitterKind::Jammer | EmitterKind::Datalink => {}
        }
    }
    let jam_to_signal_db = (jam_mw > 0.0).then(|| mw_to_dbm(jam_mw) - NOMINAL_GNSS_RX_POWER_DBM);
    let jamming_intensity = jam_to_signal_db.map_or(0.0, |js| ((js + 6.0) / 36.0).clamp(0.0, 1.0));
    let outage_recommended = jam_to_signal_db.is_some_and(|js| js >= GNSS_OUTAGE_JS_DB);
    Ok(GnssImpairmentHook {
        target_id: target_id.clone(),
        at,
        jamming_intensity,
        jam_to_signal_db,
        outage_recommended,
        spoof_recommended: spoof_drag.is_some(),
        spoof_drag_mps: spoof_drag,
        spoof_bearing_deg: spoof_bearing,
    })
}
