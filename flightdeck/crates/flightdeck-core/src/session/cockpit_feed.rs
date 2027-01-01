//! Session-level `CockpitFeed` emitter, multi-sender receiver arbitration, forward prediction,
//! and automatic `SMK -> HKDF-SHA256` key derivation on [`super::FlightDeckSession`].

mod emitter;
mod receiver;

use super::{FlightDeckSession, TelemetrySourceMode};
use crate::fusion::math::{Quat64, Vec3};
#[cfg(not(target_arch = "wasm32"))]
use flightdeck_link::cockpit_feed::derive_cockpit_feed_key;
use flightdeck_link::cockpit_feed::{
    COCKPIT_FEED_KEY_LEN, ReplayTracker, STATE_FRAME_LEN, uid_hash_hex,
};
use flightdeck_ownship::telemetry::{OwnshipState, TelemetryGroup};
use zeroize::Zeroizing;

pub(super) const PANEL_AHRS_FRESH_MS: u64 = 2_500;
pub(super) const PANEL_GNSS_FRESH_MS: u64 = 5_000;
pub(super) const TRAFFIC_TX_INTERVAL_US: u64 = 500_000;
pub(super) const MAX_RATE_DT_S: f64 = 0.250;
pub(super) const MIN_RATE_DT_S: f64 = 0.005;
pub(super) const MAX_BODY_RATE_RPS: f64 = 6.0;
pub(super) const ACTIVE_SENDER_TIMEOUT_US: u64 = 300_000;
pub(super) const CHALLENGER_PROMOTE_FRAMES: u8 = 3;
pub(super) const MAX_PREDICT_LEAD_S: f64 = 0.080;
pub(super) const DEFAULT_TRANSPORT_LATENCY_US: f64 = 2_500.0;
pub(super) const MIN_TRANSPORT_LATENCY_US: f64 = 2_000.0;
pub(super) const MAX_TRANSPORT_LATENCY_US: f64 = 12_000.0;
pub(super) const MAX_SENDER_SLOTS: usize = 8;

/// Internal `CockpitFeed` state stored directly on [`FlightDeckSession`].
pub(super) struct CockpitFeedState {
    pub(super) enabled: bool,
    pub(super) sender_id: u64,
    pub(super) user_id: String,
    pub(super) nonce_epoch: u32,
    pub(super) seq: u32,
    pub(super) explicit_key: Option<Zeroizing<[u8; COCKPIT_FEED_KEY_LEN]>>,
    pub(super) derived_key: Option<Zeroizing<[u8; COCKPIT_FEED_KEY_LEN]>>,
    pub(super) last_connext_ahrs_ms: Option<u64>,
    pub(super) last_connext_gnss_ms: Option<u64>,
    pub(super) last_gdl90_ahrs_ms: Option<u64>,
    pub(super) last_gdl90_gnss_ms: Option<u64>,
    pub(super) last_panel_rx_mono_us: Option<u64>,
    pub(super) last_panel_rx_ms: u64,
    pub(super) last_render_mono_us: Option<u64>,
    pub(super) prev_panel_quat: Option<(Quat64, u64)>,
    pub(super) ewma_body_rates: Vec3,
    pub(super) last_traffic_tx_mono_us: Option<u64>,
    pub(super) tx_packets: u64,
    pub(super) rx_packets: u64,
    pub(super) auth_rejected: u64,
    pub(super) replay_rejected: u64,
    pub(super) replay: ReplayTracker,
    senders: [Option<receiver::SenderSlot>; MAX_SENDER_SLOTS],
    pub(super) active_sender_id: Option<u64>,
    pub(super) challenger_sender_id: Option<u64>,
    pub(super) challenger_streak: u8,
}

impl Default for CockpitFeedState {
    fn default() -> Self {
        Self::new()
    }
}

impl CockpitFeedState {
    pub(super) const fn new() -> Self {
        Self {
            enabled: false,
            sender_id: 1,
            user_id: String::new(),
            nonce_epoch: 1,
            seq: 0,
            explicit_key: None,
            derived_key: None,
            last_connext_ahrs_ms: None,
            last_connext_gnss_ms: None,
            last_gdl90_ahrs_ms: None,
            last_gdl90_gnss_ms: None,
            last_panel_rx_mono_us: None,
            last_panel_rx_ms: 0,
            last_render_mono_us: None,
            prev_panel_quat: None,
            ewma_body_rates: Vec3::new(0.0, 0.0, 0.0),
            last_traffic_tx_mono_us: None,
            tx_packets: 0,
            rx_packets: 0,
            auth_rejected: 0,
            replay_rejected: 0,
            replay: ReplayTracker::new(),
            senders: [const { None }; MAX_SENDER_SLOTS],
            active_sender_id: None,
            challenger_sender_id: None,
            challenger_streak: 0,
        }
    }

    pub(super) fn active_key(&self) -> Option<&[u8; COCKPIT_FEED_KEY_LEN]> {
        self.explicit_key.as_deref().or(self.derived_key.as_deref())
    }

    pub(super) fn note_connext_update(&mut self, own: &OwnshipState, now_ms: u64) {
        if own.clock.timestamp_ms(TelemetryGroup::Attitude) == Some(now_ms) {
            self.last_connext_ahrs_ms = Some(now_ms);
        }
        if own.gnss_valid && own.clock.timestamp_ms(TelemetryGroup::Position) == Some(now_ms) {
            self.last_connext_gnss_ms = Some(now_ms);
        }
        self.last_panel_rx_ms = now_ms;
    }

    pub(super) fn note_gdl90_update(&mut self, own: &OwnshipState, now_ms: u64) {
        if own.clock.timestamp_ms(TelemetryGroup::Attitude) == Some(now_ms) {
            self.last_gdl90_ahrs_ms = Some(now_ms);
        }
        if own.gnss_valid && own.clock.timestamp_ms(TelemetryGroup::Position) == Some(now_ms) {
            self.last_gdl90_gnss_ms = Some(now_ms);
        }
        self.last_panel_rx_ms = now_ms;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn derive_key_from_smk(&mut self, smk: &[u8; 32]) {
        if !self.user_id.is_empty() {
            self.derived_key = Some(Zeroizing::new(derive_cockpit_feed_key(smk, &self.user_id)));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clear_derived_key(&mut self) {
        self.derived_key = None;
        if self.explicit_key.is_none() {
            self.replay.reset();
        }
    }
}

impl FlightDeckSession {
    /// Configures `CockpitFeed` sender identity, account binding, and enable flag.
    /// When `doc_sync_key` is already loaded on native builds, automatically derives `cockpit_feed_key`.
    pub fn configure_cockpit_feed(&mut self, sender_id: u64, user_id: &str, enabled: bool) {
        let user_changed = self.cockpit_feed.user_id != user_id;
        self.cockpit_feed.sender_id = if sender_id == 0 { 1 } else { sender_id };
        self.cockpit_feed.enabled = enabled;
        if user_changed {
            self.cockpit_feed.user_id = user_id.to_owned();
            self.cockpit_feed.derived_key = None;
            self.cockpit_feed.replay.reset();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref key_mat) = self.doc_sync_key
            && !self.cockpit_feed.user_id.is_empty()
        {
            let uid = self.cockpit_feed.user_id.clone();
            let derived = key_mat.with_smk_bytes(|smk| derive_cockpit_feed_key(smk, &uid));
            self.cockpit_feed.derived_key = Some(Zeroizing::new(derived));
        }
    }

    /// Sets the per-launch random nonce epoch (prevents ChaCha20 nonce reuse after sender restart).
    pub fn set_cockpit_feed_nonce_epoch(&mut self, epoch: u32) {
        self.cockpit_feed.nonce_epoch = if epoch == 0 { 1 } else { epoch };
        self.cockpit_feed.seq = 0;
    }

    /// Installs an explicit 32-byte session feed key (used for offline borrowing or tests).
    pub fn set_cockpit_feed_key(&mut self, key: [u8; COCKPIT_FEED_KEY_LEN]) {
        self.cockpit_feed.explicit_key = Some(Zeroizing::new(key));
        self.cockpit_feed.replay.reset();
    }

    /// Clears any explicit 32-byte session feed key (falling back to SMK-derived key if present).
    pub fn clear_cockpit_feed_key(&mut self) {
        self.cockpit_feed.explicit_key = None;
        self.cockpit_feed.replay.reset();
    }

    /// Records the monotonic microsecond timestamp when the latest raw Connext/GDL-90 bytes arrived.
    pub fn note_cockpit_panel_rx_mono_us(&mut self, now_mono_us: u64) {
        self.cockpit_feed.last_panel_rx_mono_us = Some(now_mono_us);
    }

    /// Records the Vision Pro / receiver monotonic microsecond timestamp for the current render tick.
    pub fn set_cockpit_feed_render_mono_us(&mut self, now_mono_us: u64) {
        self.cockpit_feed.last_render_mono_us = Some(now_mono_us);
    }

    /// Encodes and encrypts one fixed 128-byte `AttitudeNavState` frame into `out_buf` (zero heap alloc).
    pub fn encode_cockpit_feed_state(
        &mut self,
        now_mono_us: u64,
        out_buf: &mut [u8; STATE_FRAME_LEN],
    ) -> Option<usize> {
        emitter::encode_state(self, now_mono_us, out_buf)
    }

    /// Enables or disables suppressing Internet ADS-B-only targets in conformal XR frames.
    pub fn set_suppress_internet_adsb_in_xr(&mut self, suppress: bool) {
        self.suppress_internet_adsb_in_conformal_xr = suppress;
    }

    /// Returns whether Internet ADS-B-only targets are suppressed in conformal XR frames.
    #[must_use]
    pub const fn suppress_internet_adsb_in_xr(&self) -> bool {
        self.suppress_internet_adsb_in_conformal_xr
    }

    pub(super) fn filter_xr_traffic(
        &self,
        list: &mut Vec<flightdeck_link::traffic::TrafficDisplayTarget>,
    ) {
        if self.suppress_internet_adsb_in_conformal_xr {
            list.retain(|t| {
                let hw_bits = flightdeck_link::traffic::SOURCE_MASK_PANEL
                    | flightdeck_link::traffic::SOURCE_MASK_GDL90
                    | flightdeck_link::traffic::SOURCE_MASK_REPLAY_SIM;
                t.delivery_code != 3 && (t.source_mask & hw_bits) != 0
            });
        }
    }

    pub(super) fn snapshot_frame_traffic(
        &mut self,
        fused_own: &OwnshipState,
        extra_ids: &[flightdeck_ownship::telemetry::OwnshipIdentity],
        agl_ft: Option<f64>,
        approach: Option<&flightdeck_map::terrain::runways::ApproachRunwaySelection>,
        now_ms: u64,
    ) -> (
        Vec<flightdeck_link::traffic::TrafficDisplayTarget>,
        indicate_instrument_hud::TargetPicture,
    ) {
        let traffic_ctx = self.build_traffic_context(approach);
        let (mut list, hud_targets) = self.traffic.snapshot_with_context(
            fused_own,
            extra_ids,
            self.fallback_earth_anchor,
            &self.planet,
            self.designated_track_id,
            agl_ft,
            &traffic_ctx,
            now_ms,
        );
        self.filter_xr_traffic(&mut list);
        (list, hud_targets)
    }

    /// Applies a JSON-encoded [`crate::ssi::SsiIntent`] to this session's `SSI` state.
    pub fn ssi_apply_intent_json(&mut self, intent_json_utf8: &str) -> bool {
        self.ssi.apply_intent_json(intent_json_utf8)
    }

    /// Advances the `FloatingGlobe <-> VrPlanning` animation smoothly by `dt_s` seconds.
    pub fn ssi_step(&mut self, dt_s: f32) {
        self.ssi.step(dt_s);
    }

    /// Builds the current [`crate::ssi::SsiRenderFrame`] anchored to this session's live state.
    #[must_use]
    pub fn ssi_render_frame(&mut self, now_ms: u64) -> crate::ssi::SsiRenderFrame {
        let fused_own = self.last_fused_ownship.clone().unwrap_or_else(|| {
            self.fusion.resolve_ownship(
                &self.ownship,
                self.source_mode,
                self.epoch,
                &self.planet,
                now_ms,
            )
        });
        if fused_own.gnss_valid
            && let (Some(lat), Some(lon)) = (fused_own.latitude_deg, fused_own.longitude_deg)
        {
            self.ssi
                .sync_ownship_center(lat, lon, fused_own.camera_height_m().unwrap_or(0.0));
        }
        let extra_ids = self.active_ownship_identities();
        let (traffic, _hud) =
            self.snapshot_frame_traffic(&fused_own, &extra_ids, None, None, now_ms);
        let ground_m = self.onboard_dem_datum_m.unwrap_or(0.0);
        let (airspaces, _alert) =
            self.airspace
                .snapshot(&fused_own, &self.planet, ground_m, self.epoch);
        let route_wps = if !self.panel_state.route.waypoints.is_empty() {
            &self.panel_state.route.waypoints
        } else {
            &self.ownship.route.waypoints
        };
        crate::ssi::build_ssi_frame(&crate::ssi::SsiFrameInput {
            state: &self.ssi,
            planet: &self.planet,
            ownship: &fused_own,
            route_waypoints: route_wps,
            traffic: &traffic,
            airspaces: &airspaces,
        })
    }

    /// Serializes [`Self::ssi_render_frame`] to UTF-8 JSON.
    #[must_use]
    pub fn ssi_frame_json(&mut self, now_ms: u64) -> String {
        let frame = self.ssi_render_frame(now_ms);
        serde_json::to_string(&frame).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Serializes centralized [`crate::HwdCockpitConfig`] defaults to UTF-8 JSON.
    #[must_use]
    pub fn hwd_config_json(&self) -> String {
        serde_json::to_string(&crate::HwdCockpitConfig::default())
            .unwrap_or_else(|_| "{}".to_owned())
    }

    /// Encodes and encrypts a throttled (`<= 2 Hz`) `TrafficBatch` UDP datagram (`<= 824 B`).
    #[must_use]
    pub fn encode_cockpit_feed_traffic(&mut self, now_mono_us: u64) -> Option<Vec<u8>> {
        emitter::encode_traffic(self, now_mono_us)
    }

    /// Authenticates, replay-checks, arbitrates, and ingests one incoming `CockpitFeed` UDP datagram.
    ///
    /// Returns `1` for accepted state frame, `2` for accepted traffic batch, or `0` if dropped/rejected.
    pub fn ingest_cockpit_feed_datagram(
        &mut self,
        raw: &[u8],
        now_mono_us: u64,
        now_ms: u64,
    ) -> u8 {
        receiver::ingest_datagram(self, raw, now_mono_us, now_ms)
    }

    /// Resolves forward-predicted ownship state from the active `CockpitFeed` sender, if fresh.
    pub(super) fn resolve_cockpit_feed_if_fresh(&mut self, now_ms: u64) -> Option<OwnshipState> {
        if !matches!(
            self.source_mode,
            TelemetrySourceMode::ConnextLive | TelemetrySourceMode::Gdl90Live
        ) {
            return None;
        }
        receiver::resolve_predicted_ownship(self, now_ms)
    }

    /// Compact JSON status summary exposed to SwiftUI (`FlightDeckPad` and `FlightDeckXR`).
    #[must_use]
    pub fn cockpit_feed_status_json(&self, now_ms: u64) -> String {
        let cf = &self.cockpit_feed;
        let slot = cf.active_sender_id.and_then(|id| {
            cf.senders
                .iter()
                .flatten()
                .find(|s| s.sender_id == id && now_ms.saturating_sub(s.last_rx_ms) <= 2_500)
        });
        let (active_id, src_label, prio, rate_hz, latency_ms, caged_fb) = match slot {
            Some(s) => (
                s.sender_id,
                s.source_label(),
                s.priority,
                s.rx_rate_hz,
                (s.ewma_transport_us + f64::from(s.payload.rx_to_tx_us)) * 0.001,
                (s.flags & flightdeck_link::cockpit_feed::FLAG_MOUNT_CAGED) != 0,
            ),
            None => (0, "", 0, 0.0, 0.0, false),
        };
        let uid_hash = if cf.user_id.is_empty() {
            String::new()
        } else {
            uid_hash_hex(&cf.user_id)
        };
        format!(
            "{{\"enabled\":{},\"has_key\":{},\"uid_hash\":\"{}\",\"active_sender_id\":{},\"active_source_label\":\"{}\",\"active_priority\":{},\"rx_rate_hz\":{:.1},\"tx_packets\":{},\"rx_packets\":{},\"estimated_latency_ms\":{:.2},\"auth_rejected\":{},\"replay_rejected\":{},\"mount_caged_fallback\":{}}}",
            cf.enabled,
            cf.active_key().is_some(),
            uid_hash,
            active_id,
            src_label,
            prio,
            rate_hz,
            cf.tx_packets,
            cf.rx_packets,
            latency_ms,
            cf.auth_rejected,
            cf.replay_rejected,
            caged_fb,
        )
    }
}
