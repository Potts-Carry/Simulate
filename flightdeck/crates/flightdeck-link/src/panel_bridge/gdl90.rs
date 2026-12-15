//! Coalesced GDL-90 UDP datagram framing and unicast/broadcast dispatch for
//! [`super::PanelBridgeServer`].

use super::PanelBridgeServer;
use super::discovery::is_broadcast_addr;
use crate::gdl90::{
    Gdl90AhrsReport, encode_ahrs_frame, encode_foreflight_id_frame, encode_geo_altitude_frame,
    encode_heartbeat_frame, encode_participant_frame,
};
use crate::panel_bridge::discovery::PanelTelemetryFrame;

const BROADCAST_GDL90_INTERVAL_MS: u64 = 1_000;

impl PanelBridgeServer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_gdl90_coalesced(
        &mut self,
        now_ms: u64,
        frame: &PanelTelemetryFrame,
        send_ahrs: bool,
        send_ownship_geo: bool,
        send_traffic: bool,
        send_heartbeat: bool,
        include_connext_peers: bool,
    ) {
        if self.udp_socket.is_none() {
            return;
        }
        let send_broadcast = self.should_send_gdl90_broadcast(now_ms);
        let has_unicast = self.has_gdl90_unicast_target(include_connext_peers);
        if !send_broadcast && !has_unicast {
            return;
        }
        if send_heartbeat {
            let hb = encode_heartbeat_frame(true, frame.utc_seconds);
            self.send_gdl90_datagram(&hb, send_broadcast, include_connext_peers);
            let id = encode_foreflight_id_frame("Simulate", "Simulate Panel");
            self.send_gdl90_datagram(&id, send_broadcast, include_connext_peers);
        }
        if send_ahrs {
            let ahrs = encode_ahrs_frame(&Gdl90AhrsReport {
                roll_deg: Some(frame.roll_deg),
                pitch_deg: Some(frame.pitch_deg),
                heading_deg: Some(frame.heading_mag_deg),
                heading_is_magnetic: true,
                indicated_airspeed_kt: frame.indicated_airspeed_kt,
                true_airspeed_kt: frame.true_airspeed_kt,
            });
            self.send_gdl90_datagram(&ahrs, send_broadcast, include_connext_peers);
        }
        if send_ownship_geo {
            let ownship =
                frame.gdl90_ownship_report(self.config.mode_s_address, &self.config.callsign);
            let own_pkt = encode_participant_frame(0x0A, &ownship);
            self.send_gdl90_datagram(&own_pkt, send_broadcast, include_connext_peers);
            let geo_pkt = encode_geo_altitude_frame(frame.altitude_msl_m);
            self.send_gdl90_datagram(&geo_pkt, send_broadcast, include_connext_peers);
        }
        if send_traffic {
            for target in &frame.traffic {
                if target.address == self.config.mode_s_address {
                    continue;
                }
                let pkt = encode_participant_frame(0x14, target);
                self.send_gdl90_datagram(&pkt, send_broadcast, include_connext_peers);
            }
        }
    }

    fn should_send_gdl90_broadcast(&mut self, now_ms: u64) -> bool {
        let send_broadcast = self.config.gdl90_targets.iter().any(is_broadcast_addr)
            && (!self.has_clients()
                || self
                    .last_broadcast_gdl90_ms
                    .is_none_or(|t| now_ms.saturating_sub(t) >= BROADCAST_GDL90_INTERVAL_MS));
        if send_broadcast {
            self.last_broadcast_gdl90_ms = Some(now_ms);
        }
        send_broadcast
    }

    fn has_gdl90_unicast_target(&self, include_connext_peers: bool) -> bool {
        (include_connext_peers && self.clients.iter().any(|c| c.peer_gdl90_addr.is_some()))
            || self.foreflight.has_peers()
            || self
                .config
                .gdl90_targets
                .iter()
                .any(|a| !is_broadcast_addr(a))
    }

    fn send_gdl90_datagram(
        &self,
        datagram: &[u8],
        include_broadcast: bool,
        include_connext_peers: bool,
    ) {
        let Some(ref sock) = self.udp_socket else {
            return;
        };
        for target in &self.config.gdl90_targets {
            if include_broadcast || !is_broadcast_addr(target) {
                drop(sock.send_to(datagram, target));
            }
        }
        if include_connext_peers {
            for client in &self.clients {
                if let Some(peer_addr) = client.peer_gdl90_addr
                    && (!include_broadcast || !self.config.gdl90_targets.contains(&peer_addr))
                {
                    drop(sock.send_to(datagram, peer_addr));
                }
            }
        }
        for peer_addr in self.foreflight.peers() {
            let sent_via_config = self.config.gdl90_targets.contains(&peer_addr)
                && (include_broadcast || !is_broadcast_addr(&peer_addr));
            let sent_via_client = include_connext_peers
                && self
                    .clients
                    .iter()
                    .any(|c| c.peer_gdl90_addr == Some(peer_addr));
            if !sent_via_config && !sent_via_client {
                drop(sock.send_to(datagram, peer_addr));
            }
        }
    }
}
