//! Apply timed and incoming panel events through the same reducer.
use crate::{FlightDeckSession, TelemetrySourceMode};
use flightdeck_link::connext::{ConnextBatch, ConnextEvent, apply_connext_event};
use flightdeck_ownship::{
    FEET_TO_METRES, OwnshipState, TelemetryGroup, flight_phase::Sample, planet::VerticalDatumKind,
};
use serde_json::json;
use world::surveillance::DeliveryPath;

fn sample(own: &OwnshipState, now: u64) -> Sample {
    let fresh = |g| own.clock.age_ms(g, now).is_some_and(|v| v <= 2500.);
    let vector = own
        .clock
        .age_ms(TelemetryGroup::GroundVector, now)
        .is_some_and(|v| v <= 3000.);
    Sample {
        speed_kt: own.ground_speed_kt.filter(|_| vector),
        gps_ft: own
            .gnss_altitude_m
            .filter(|_| own.gnss_valid && fresh(TelemetryGroup::GeometricAltitude))
            .map(|m| m / FEET_TO_METRES),
        pressure_ft: own
            .pressure_altitude_ft
            .filter(|v| v.is_finite() && fresh(TelemetryGroup::PressureAltitude)),
        track_deg: own.ground_track_true_deg.filter(|_| vector),
    }
}

impl FlightDeckSession {
    /// Last accepted panel navigation message, independent of GPS and traffic.
    #[must_use]
    pub const fn guidance_revision(&self) -> u64 {
        self.guidance_revision
    }

    /// Ingests raw Connext bytes from an `ExternalAccessory` or TCP panel link at `now_ms`,
    /// always updating panel ownship identity, `FPN/RP` route state, and `world-surveillance` traffic.
    pub fn ingest_connext_bytes(&mut self, bytes: &[u8], now_ms: u64) -> Vec<Vec<u8>> {
        let pos = if super::fresh_position(&self.panel_state, now_ms) {
            &self.panel_state
        } else {
            self.fusion
                .device_gnss_snapshot(now_ms)
                .unwrap_or(&self.panel_state)
        };
        self.connext.set_panel_position(pos);
        let previous = self.connext.route_problem();
        let batch = self.connext.ingest(bytes, now_ms);
        self.panel_link
            .observe(&self.connext, &batch.events, now_ms);
        if previous != self.connext.route_problem() {
            self.guidance_revision = self.guidance_revision.wrapping_add(1);
        }
        self.apply_batch(batch, now_ms)
    }

    fn apply_batch(&mut self, batch: ConnextBatch, now_ms: u64) -> Vec<Vec<u8>> {
        let drive_ownship = matches!(
            self.source_mode,
            TelemetrySourceMode::ConnextLive | TelemetrySourceMode::Gdl90Live
        );
        for ev in &batch.events {
            if matches!(
                ev,
                ConnextEvent::Restart
                    | ConnextEvent::Guidance(_)
                    | ConnextEvent::ActiveLeg(_)
                    | ConnextEvent::Route(_)
            ) {
                self.guidance_revision = self.guidance_revision.wrapping_add(1);
            }
            if matches!(ev, ConnextEvent::Restart) {
                self.reset_panel_samples();
                self.panel_sync.reset_connection();
                self.panel_ownship = None;
                self.barometer.panel = None;
            }
            self.apply_connext_session_event(ev, now_ms);
            let target_own = if drive_ownship {
                &mut self.ownship
            } else {
                &mut self.panel_state
            };
            let targets = apply_connext_event(target_own, ev, now_ms);
            if self.planet.is_earth_wgs84() {
                for t in &targets {
                    self.traffic
                        .ingest_connext_target(t, DeliveryPath::InstalledAvionics, now_ms)
                        .ok();
                }
            }
        }
        if drive_ownship {
            self.ownship.refresh_geomag_on(self.epoch, &self.planet);
            self.refresh_panel_state(now_ms);
            self.cockpit_feed.note_connext_update(&self.ownship, now_ms);
            self.fusion
                .observe_external_kinematics(&self.ownship, &self.planet, now_ms);
        } else {
            self.panel_state.refresh_geomag_on(self.epoch, &self.planet);
        }
        self.observe_panel_flight(now_ms);
        batch.writes
    }

    pub(in crate::session) fn apply_due_gps(&mut self, now_ms: u64) {
        let batch = self.connext.due_gps(now_ms);
        if !batch.events.is_empty() {
            self.apply_batch(batch, now_ms);
        }
    }

    /// Runs the periodic Connext `FPN/RP` route-poll timer at `now_ms`.
    pub fn tick_connext(&mut self, now_ms: u64) -> Vec<Vec<u8>> {
        let batch = self.connext.tick(now_ms);
        if batch.events.is_empty() {
            return batch.writes;
        }
        self.apply_batch(batch, now_ms)
    }

    pub(in crate::session) fn observe_panel_flight(&mut self, now: u64) {
        let own = &self.panel_state;
        self.flight.observe(
            now,
            sample(own, now),
            own.clock.timestamp_ms(TelemetryGroup::GroundVector),
        );
        self.barometer_phase();
    }

    /// Whether staging probes may transmit at the current flight phase and speed.
    pub fn probes_allowed(&self, now: u64) -> bool {
        self.flight.probes_allowed(now) && !self.connext.pending_high_speed()
    }

    pub(in crate::session) fn observe_flight(&mut self, own: &OwnshipState, now: u64) {
        if matches!(
            self.source_mode,
            TelemetrySourceMode::ConnextLive | TelemetrySourceMode::Gdl90Live
        ) {
            self.flight.observe(
                now,
                sample(own, now),
                own.clock.timestamp_ms(TelemetryGroup::GroundVector),
            );
            self.barometer_phase();
        }
    }

    fn altitude_class(
        &self,
        altimetry: Option<&flightdeck_ownship::altimetry::Indication>,
    ) -> &'static str {
        let Some(own) = self.last_fused_ownship.as_ref() else {
            return "unknown";
        };
        if own.altimetry.is_some() {
            let Some(tape) = altimetry else {
                return "unknown";
            };
            use flightdeck_ownship::altimetry::Class;
            return match (tape.feet, tape.class) {
                (_, Class::Baro) => "baro_indicated",
                (_, Class::Std) => "pressure",
                (None, _) => "unknown",
                (_, Class::Msl) => "geometric_msl",
            };
        }
        if self.planet.has_atmosphere && own.tape_pressure_ft().is_some() {
            "pressure"
        } else if own.navigation_height_m().is_none() {
            "unknown"
        } else if self.planet.is_earth_wgs84()
            && self.planet.vertical_datum == VerticalDatumKind::OrthometricMslEgm96
        {
            "geometric_msl"
        } else {
            "local_relative"
        }
    }

    pub(super) fn recording_fields(&self, now: u64) -> String {
        let events: Vec<_> = self
            .flight
            .events()
            .map(|e| json!({"sequence":e.sequence,"time_ms":e.time_ms,"kind":e.kind}))
            .collect();
        let (height, time) = self.fusion.cabin();
        let cabin = self
            .barometer
            .cabin
            .details(now, (height, time), self.barometer.panel);
        let height = height.filter(|_| {
            time.and_then(|t| now.checked_sub(t))
                .is_some_and(|age| age <= flightdeck_ownship::altimetry::FRESH_MS)
        });
        let altimetry = self.status_altimetry(now);
        let fields = json!({"panel_revision":self.guidance_revision(),"panel_flight_end":self.panel_sync.flight_end,"flight_phase":self.flight.phase().label(),"flight_events":events,
            "panel_link_notice":self.panel_link.notice(now), "panel_link_silent":self.panel_link.silent(now), "panel_motion_issues":self.motion.diagnostics(),
            "panel_route_version":self.connext.route_version(),
            "panel_route_problem":self.connext.route_problem(),
            "panel_route_error":self.connext.last_route_error(),
            "panel_unreadable_count":self.connext.unreadable_route_count(),
            "speed_fresh":self.flight.speed_fresh(now),"probes_allowed":self.probes_allowed(now),"altitude_class":self.altitude_class(altimetry.as_ref()),
            "panel_gps":self.connext.gps_status(now), "altimetry":altimetry,
            "cabin":cabin, "cabin_pressure_altitude_ft":height,"cabin_pressure_ms":time});
        fields
            .to_string()
            .trim_start_matches('{')
            .strip_suffix('}')
            .unwrap_or_default()
            .to_owned()
    }
}
