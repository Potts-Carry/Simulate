//! External simulator & portable receiver telemetry ingress (`GDL-90 :4000` and
//! `X-Plane / MSFS ForeFlight UDP :49002`) for [`FlightDeckSession`].

use super::{FlightDeckSession, TelemetrySourceMode};
use flightdeck_link::fisb::FisBDecodedEvent;
use flightdeck_link::gdl90::{Gdl90Message, apply_gdl90_message};
use flightdeck_link::xplane_udp::{
    XPlaneUdpMessage, apply_xplane_message, parse_xplane_udp_datagram,
};
use flightdeck_ownship::telemetry::{OwnshipIdentity, OwnshipState, TelemetryGroup};
use web_time::{SystemTime, UNIX_EPOCH};

impl FlightDeckSession {
    /// Active external simulator label reported by incoming `XGPS`/`XATT`/`XTRA` UDP `:49002` packets.
    #[must_use]
    pub fn external_sim_name(&self) -> Option<&str> {
        self.external_sim_name.as_deref()
    }

    /// Count of decoded messages received from external simulator `UDP :49002` datagrams.
    #[must_use]
    pub const fn external_sim_packets(&self) -> u64 {
        self.external_sim_packets
    }

    /// Ingests raw GDL-90 UDP datagram bytes (`:4000`) at `now_ms`, always feeding `0x14` traffic,
    /// `0x0A` ownship identity, and `0x07` UAT FIS-B uplinks into Airmass.
    pub fn ingest_gdl90_bytes(&mut self, bytes: &[u8], now_ms: u64) {
        self.ingest_gdl90_bytes_at(bytes, 0, now_ms);
    }

    /// Ingests raw GDL-90 UDP datagram bytes (`:4000`) with explicit civil UTC seconds `now_utc_s`.
    pub fn ingest_gdl90_bytes_at(&mut self, bytes: &[u8], now_utc_s: i64, now_ms: u64) {
        let msgs = self.gdl90.ingest(bytes);
        let drive_ownship = self.external_udp_drives_ownship(now_ms);
        let mut scratch = OwnshipState::default();
        for msg in &msgs {
            if drive_ownship && matches!(msg, Gdl90Message::Ahrs(_)) {
                self.motion.interrupt();
            }
            if let Gdl90Message::UatUplink(uplink) = msg {
                let events = self.fisb.ingest_uplink(uplink);
                self.seed_fisb_station_positions(&events);
                self.barometer
                    .reports
                    .fisb(&events, &self.navdata, now_utc_s, now_ms);
                let _ = self.airmass.ingest_fisb_events(&events, now_utc_s, now_ms);
            }
            if let Gdl90Message::Ownship(rep) = msg {
                self.gdl90_ownship = Some(OwnshipIdentity {
                    mode_s_code: rep.address,
                    callsign: rep.callsign.clone(),
                });
                if !drive_ownship
                    && self.source_mode == TelemetrySourceMode::ConnextLive
                    && let Some(vs) = rep.vertical_speed_fpm
                {
                    self.ownship.vertical_speed_fpm = Some(vs);
                    self.ownship
                        .clock
                        .mark(TelemetryGroup::VerticalSpeed, now_ms);
                }
            }
            if !drive_ownship
                && self.source_mode == TelemetrySourceMode::ConnextLive
                && let Gdl90Message::Ahrs(ahrs) = msg
                && let Some(ias) = ahrs.indicated_airspeed_kt
            {
                self.ownship.indicated_airspeed_kt = Some(ias);
                self.ownship.clock.mark(TelemetryGroup::Airspeed, now_ms);
            }
            let target_own = if drive_ownship {
                &mut self.ownship
            } else {
                &mut scratch
            };
            if let Some(target) = apply_gdl90_message(target_own, msg, now_ms)
                && self.planet.is_earth_wgs84()
            {
                self.traffic.ingest_gdl90_target(&target, now_ms).ok();
            }
        }
        if drive_ownship {
            self.ownship.refresh_geomag_on(self.epoch, &self.planet);
            self.refresh_panel_state(now_ms);
            self.cockpit_feed.note_gdl90_update(&self.ownship, now_ms);
            self.fusion
                .observe_external_kinematics(&self.ownship, &self.planet, now_ms);
        }
    }

    pub(super) fn ingest_connext_fisb_uplink(&mut self, uplink: &[u8], now_ms: u64) {
        if !self.planet.is_earth_wgs84() {
            return;
        }
        let events = self.fisb.ingest_uplink(uplink);
        self.seed_fisb_station_positions(&events);
        let now_utc_s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        self.barometer
            .reports
            .fisb(&events, &self.navdata, now_utc_s, now_ms);
        self.airmass.ingest_fisb_events(&events, now_utc_s, now_ms);
    }

    pub(super) fn apply_connext_session_event(
        &mut self,
        ev: &flightdeck_link::connext::ConnextEvent,
        now_ms: u64,
    ) {
        use flightdeck_link::connext::ConnextEvent;
        match ev {
            ConnextEvent::Attitude(att) => self.panel_attitude(att, now_ms),
            ConnextEvent::AttitudeUnavailable => self.motion.interrupt(),
            ConnextEvent::PressureAltitudeFeet(ft)
                if ft.is_finite() && self.barometer.panel.is_none_or(|(t, _)| now_ms >= t) =>
            {
                self.barometer.panel = Some((now_ms, *ft));
            }
            ConnextEvent::Traffic {
                ownship: Some(id), ..
            } => self.panel_ownship = Some(id.clone()),
            ConnextEvent::FisBUplink(uplink) => self.ingest_connext_fisb_uplink(uplink, now_ms),
            _ => {}
        }
    }

    fn seed_fisb_station_positions(&mut self, events: &[FisBDecodedEvent]) {
        for ev in events {
            if let FisBDecodedEvent::TextReports { reports, .. } = ev {
                for rep in reports {
                    if let Some(station) = rep.location.as_deref()
                        && let Some((lat, lon)) = self.navdata.station_position(station)
                    {
                        self.airmass.upsert_station_position(station, lat, lon);
                    }
                }
            }
        }
    }

    /// Ingests one X-Plane / MSFS bridge ForeFlight-protocol UDP (`:49002`) datagram (`XGPS`,
    /// `XATT`, `XTRA`) at `now_ms`, returning the count of valid messages applied.
    pub fn ingest_xplane_udp_bytes(&mut self, bytes: &[u8], now_ms: u64) -> u32 {
        let msgs = parse_xplane_udp_datagram(bytes);
        if msgs.is_empty() {
            return 0;
        }
        let drive_ownship = self.external_udp_drives_ownship(now_ms);
        let mut scratch = OwnshipState::default();
        let mut accepted = 0u32;
        for msg in &msgs {
            if drive_ownship && matches!(msg, XPlaneUdpMessage::Attitude(_)) {
                self.motion.interrupt();
            }
            let sim_name = match msg {
                XPlaneUdpMessage::Gps(gps) => &gps.sim_name,
                XPlaneUdpMessage::Attitude(att) => &att.sim_name,
                XPlaneUdpMessage::Traffic(tr) => &tr.sim_name,
            };
            if self.external_sim_name.as_deref() != Some(sim_name.as_str()) {
                self.external_sim_name = Some(sim_name.clone());
            }
            self.external_sim_packets = self.external_sim_packets.wrapping_add(1);
            accepted = accepted.wrapping_add(1);
            let target_own = if drive_ownship {
                &mut self.ownship
            } else {
                &mut scratch
            };
            if let Some(target) = apply_xplane_message(target_own, msg, now_ms)
                && self.planet.is_earth_wgs84()
            {
                self.traffic
                    .ingest_external_sim_target(&target, now_ms)
                    .ok();
            }
        }
        if drive_ownship {
            self.ownship.refresh_geomag_on(self.epoch, &self.planet);
            self.refresh_panel_state(now_ms);
            self.cockpit_feed.note_gdl90_update(&self.ownship, now_ms);
            self.fusion
                .observe_external_kinematics(&self.ownship, &self.planet, now_ms);
        }
        accepted
    }

    fn external_udp_drives_ownship(&self, now_ms: u64) -> bool {
        let connext_fresh = self
            .ownship
            .clock
            .age_ms(TelemetryGroup::Position, now_ms)
            .is_some_and(|a| a <= 4_500.0);
        self.source_mode == TelemetrySourceMode::Gdl90Live
            || (self.source_mode == TelemetrySourceMode::ConnextLive && !connext_fresh)
    }
}
