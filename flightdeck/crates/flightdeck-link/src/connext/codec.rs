//! Connext record-frame wire encoders, event-to-ownship state reducer, and TSV capture parser.

#[cfg(test)]
use super::ReplayRow;
use super::auth::encode_fpl_filetype_negotiation;
use super::plan::decode_fpn_route;
use super::{CONTROL_HEADER, CONTROL_KIND, ConnextEvent, DATA_HEADER, DATA_KIND, MARKER};
use super::{ConnextBatch, ConnextIngestor};
use crate::connext::nmea::ConnextTrafficTarget;
use flightdeck_ownship::error::FlightDeckError;
use flightdeck_ownship::telemetry::{FPM_TO_MPS, KNOTS_TO_MPS, OwnshipState, TelemetryGroup};

/// Live packet, CXP, and flight-plan diagnostic counters tracked by [`super::ConnextIngestor`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnextDiagnostics {
    /// Total inner records decoded since creation or last reset.
    pub decoded_records: u64,
    /// Full `FPN/RP` route messages received from `svc 0x50, src 0x02`.
    pub route_rx_count: u64,
    /// Active-leg / Direct-To `FPN/RP` messages received from `svc 0x50, src 0x10`.
    pub active_leg_rx_count: u64,
    /// Outbound `FPN/RI` flight-plan writes encoded toward the panel.
    pub route_tx_count: u64,
    /// NMEA (`svc 0x20`) records decoded.
    pub nmea_rx_count: u64,
    /// AHRS (`svc 0x21`) records decoded.
    pub ahrs_rx_count: u64,
    /// ADS-B traffic (`svc 0x30`) records decoded.
    pub traffic_rx_count: u64,
    /// Latest `svc 0x21` AHRS header word (`0x103F6403` when aligned).
    pub last_ahrs_format: u32,
    /// Truncated last raw `FPN/RP` string received from `svc 0x50, src 0x02`.
    pub last_fpn_raw: String,
    /// Truncated last raw `FPN/RI` string transmitted toward `svc 0x50, src 0x01`.
    pub last_tx_fpn_raw: String,
}

impl ConnextDiagnostics {
    /// Creates zeroed diagnostic counters.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            decoded_records: 0,
            route_rx_count: 0,
            active_leg_rx_count: 0,
            route_tx_count: 0,
            nmea_rx_count: 0,
            ahrs_rx_count: 0,
            traffic_rx_count: 0,
            last_ahrs_format: 0,
            last_fpn_raw: String::new(),
            last_tx_fpn_raw: String::new(),
        }
    }

    /// Zeroes all per-connection counters and raw strings cleanly on reconnect.
    pub fn reset(&mut self) {
        self.decoded_records = 0;
        self.route_rx_count = 0;
        self.active_leg_rx_count = 0;
        self.route_tx_count = 0;
        self.nmea_rx_count = 0;
        self.ahrs_rx_count = 0;
        self.traffic_rx_count = 0;
        self.last_ahrs_format = 0;
        self.last_fpn_raw.clear();
        self.last_tx_fpn_raw.clear();
    }
}

/// Applies a [`ConnextEvent`] to `ownship` at `now_ms`, returning any ADS-B traffic targets.
pub fn apply_connext_event(
    ownship: &mut OwnshipState,
    event: &ConnextEvent,
    now_ms: u64,
) -> Vec<ConnextTrafficTarget> {
    match event {
        ConnextEvent::Position(fix) => apply_position_fix(ownship, fix, now_ms),
        ConnextEvent::GroundVector(vec) => {
            if vec.fix_valid || !ownship.ground_vector_valid {
                ownship.ground_track_true_deg = Some(vec.track_true_deg);
                ownship.ground_speed_kt = Some(vec.speed_kt);
                ownship.ground_vector_valid = vec.fix_valid;
            }
            ownship.panel_variation_deg_east = vec.magnetic_variation_deg_east;
            if vec.magnetic_variation_deg_east.is_some() {
                ownship.magnetic_variation_deg_east = vec.magnetic_variation_deg_east;
            }
            if vec.fix_valid {
                let received = vec.received_ms.unwrap_or(now_ms);
                ownship.clock.mark(TelemetryGroup::GroundVector, received);
            }
        }
        ConnextEvent::Velocity3d(vel) => apply_velocity3d(ownship, vel, now_ms),
        ConnextEvent::AttitudeUnavailable => {}
        ConnextEvent::Attitude(att) => {
            ownship.raw_ahrs_axes_456 = Some(att.raw_axes_456);
            if let (Some(hdg), Some(pitch), Some(roll)) =
                (att.magnetic_heading_deg, att.pitch_deg, att.roll_deg)
            {
                ownship.magnetic_heading_deg = Some(hdg);
                ownship.pitch_deg = Some(pitch);
                ownship.roll_deg = Some(roll);
                ownship.clock.mark(TelemetryGroup::Attitude, now_ms);
            }
        }
        ConnextEvent::PressureAltitudeFeet(feet) => {
            ownship.pressure_altitude_ft = Some(*feet);
            ownship.clock.mark(TelemetryGroup::PressureAltitude, now_ms);
        }
        ConnextEvent::Traffic {
            ownship: id,
            targets,
        } => {
            if let Some(ident) = id {
                ownship.identity = Some(ident.clone());
            }
            return targets.clone();
        }
        ConnextEvent::Route(wps) => ownship.route.waypoints.clone_from(wps),
        ConnextEvent::RouteProcedures {
            departure_tag,
            arrival_tag,
            approach_tag,
        } => {
            ownship.route.departure_tag.clone_from(departure_tag);
            ownship.route.arrival_tag.clone_from(arrival_tag);
            ownship.route.approach_tag.clone_from(approach_tag);
        }
        ConnextEvent::Guidance(command) => ownship.route.set_guidance(command.as_ref().clone()),
        ConnextEvent::Restart => {
            ownship.route = Default::default();
            ownship.panel_variation_deg_east = None;
        }
        ConnextEvent::ActiveLeg(wps) => ownship.route.apply_active_leg_waypoints(wps),
        ConnextEvent::DeviceInfo(_) | ConnextEvent::FisBUplink(_) | ConnextEvent::Control(_) => {}
    }
    ownship.refresh_panel_guidance();
    expire_sensors(ownship, now_ms);
    Vec::new()
}

fn expire_sensors(ownship: &mut OwnshipState, now_ms: u64) {
    if ownship
        .clock
        .age_ms(TelemetryGroup::Airspeed, now_ms)
        .is_none_or(|age| age > 3_000.0)
    {
        ownship.indicated_airspeed_kt = None;
    }
    if ownship
        .clock
        .age_ms(TelemetryGroup::VerticalSpeed, now_ms)
        .is_none_or(|age| age > 3_000.0)
    {
        ownship.vertical_speed_fpm = None;
    }
}

fn apply_velocity3d(
    ownship: &mut OwnshipState,
    vel: &crate::connext::nmea::ConnextVelocity3d,
    now_ms: u64,
) {
    let gs_mps = libm::hypot(vel.east_mps, vel.north_mps);
    ownship.ground_speed_kt = Some(gs_mps / KNOTS_TO_MPS);
    if gs_mps >= 0.5 {
        let trk = libm::atan2(vel.east_mps, vel.north_mps)
            .to_degrees()
            .rem_euclid(360.0);
        ownship.ground_track_true_deg = Some(trk);
    }
    ownship.ground_vector_valid = true;
    ownship.vertical_speed_fpm = Some(vel.up_mps / FPM_TO_MPS);
    ownship.clock.mark(TelemetryGroup::GroundVector, now_ms);
    ownship.clock.mark(TelemetryGroup::VerticalSpeed, now_ms);
}

fn apply_position_fix(
    ownship: &mut OwnshipState,
    fix: &crate::connext::nmea::ConnextPositionFix,
    now_ms: u64,
) {
    let received = fix.received_ms.unwrap_or(now_ms);
    // A delayed join must not put an older observation under a newer stamp.
    let recent = |group| {
        ownship
            .clock
            .timestamp_ms(group)
            .is_none_or(|t| received >= t)
    };
    let accept_position = recent(TelemetryGroup::Position);
    let accept_height = recent(TelemetryGroup::GeometricAltitude);
    let keep_valid = !fix.fix_valid
        && ownship.gnss_valid
        && ownship
            .clock
            .age_ms(TelemetryGroup::Position, now_ms)
            .is_some_and(|a| a <= 2_500.0);
    if accept_position && !keep_valid {
        ownship.latitude_deg = Some(fix.latitude_deg);
        ownship.longitude_deg = Some(fix.longitude_deg);
        ownship.gnss_valid = fix.fix_valid;
    }
    if accept_height && fix.reports_altitude {
        ownship.set_geometric_altitude(fix.altitude_m.filter(|_| fix.fix_valid), received);
    } else if accept_height && !ownship.gnss_valid {
        ownship.set_geometric_altitude(None, now_ms);
    }
    if accept_position && fix.satellites.is_some() {
        ownship.satellites = fix.satellites;
    }
    if accept_position && fix.fix_valid {
        ownship.clock.set(TelemetryGroup::Position, Some(received));
    }
}

impl ConnextIngestor {
    pub(super) fn handle_fpl_service_payload(
        &mut self,
        source: u8,
        body: &[u8],
        now: u64,
        batch: &mut ConnextBatch,
    ) {
        if source == 0 {
            if self.authenticated() && !self.fpl_negotiation_sent {
                batch.writes.push(encode_fpl_filetype_negotiation());
                self.fpl_negotiation_sent = true;
            }
            return;
        }
        let stats = &mut self.stats;
        let events = &mut batch.events;
        if let Ok(ascii) = core::str::from_utf8(body) {
            let trimmed = ascii.trim_matches(|c: char| c.is_whitespace() || c == '\0');
            // A first OF-only reply remains useful diagnostic text. Double-dot
            // commands can contain a synthetic point and must never cross the bridge.
            let standalone = source == 0x10
                && stats.last_fpn_raw.is_empty()
                && trimmed.starts_with("FPN/RP:OF:")
                && !trimmed.contains("..");
            if source == 2 && trimmed.contains(":ON:") && trimmed.contains("..") {
                return;
            }
            if (source == 0x02 || standalone) && !trimmed.is_empty() {
                stats.last_fpn_raw = trimmed.chars().take(160).collect();
            }
            if trimmed.starts_with("FPN/RP") || trimmed.starts_with("FPN/RI") {
                match source {
                    0x02 => {
                        let kind = super::reports::validate(trimmed);
                        let parsed = decode_fpn_route(trimmed.as_bytes());
                        if trimmed.starts_with("FPN/RP") {
                            self.poll.route(now, parsed.hold.clone(), kind.is_ok());
                        }
                        if !self.poll.reports.accept(trimmed, now, &parsed, kind) {
                            return;
                        }
                        stats.route_rx_count = stats.route_rx_count.wrapping_add(1);
                        events.push(ConnextEvent::Route(parsed.waypoints));
                        events.push(ConnextEvent::RouteProcedures {
                            departure_tag: parsed.departure_tag,
                            arrival_tag: parsed.arrival_tag,
                            approach_tag: parsed.approach_tag,
                        });
                    }
                    0x10 => {
                        let command = if trimmed.contains("..") {
                            let pos = self.poll.aircraft(now, events);
                            let Some(guidance) = super::plan::decode_panel_pair(body, &pos) else {
                                return;
                            };
                            ConnextEvent::Guidance(Box::new(guidance))
                        } else {
                            let parsed = decode_fpn_route(body);
                            if trimmed != "FPN/RP"
                                && (parsed.waypoints.is_empty() || trimmed.ends_with(':'))
                            {
                                return;
                            }
                            ConnextEvent::ActiveLeg(parsed.waypoints)
                        };
                        stats.active_leg_rx_count = stats.active_leg_rx_count.wrapping_add(1);
                        self.poll.active(now, &command);
                        events.push(command);
                    }
                    _ => {}
                }
            }
        } else if source == 2 {
            self.poll.reports.invalid_text(body, now);
        }
    }
}

/// Splits NUL-terminated ASCII device identification fields from a `svc 0x10` record body.
#[must_use]
pub fn parse_device_fields(body: &[u8]) -> Vec<String> {
    let mut rem = body.get(2..).unwrap_or(&[]);
    let mut fields = Vec::new();
    while fields.len() < 4 {
        let Some(nul_pos) = rem.iter().position(|&b| b == 0) else {
            break;
        };
        let Some(field) = rem
            .get(..nul_pos)
            .and_then(|v| core::str::from_utf8(v).ok())
        else {
            return Vec::new();
        };
        fields.push(field.to_owned());
        rem = rem.get(nul_pos.saturating_add(1)..).unwrap_or(&[]);
    }
    fields
}

/// Encodes one Connext addressed data record.
#[must_use]
pub fn encode_data_record(
    kind_wire: u8,
    source: u8,
    service: u8,
    subtype: u16,
    body: &[u8],
) -> Vec<u8> {
    let total = DATA_HEADER.saturating_add(body.len());
    let mut out = Vec::with_capacity(total);
    out.push(MARKER);
    out.extend_from_slice(&(total as u16).to_le_bytes());
    out.push(kind_wire);
    out.push(source);
    out.push(service);
    out.extend_from_slice(&subtype.to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// Encodes one Connext control record (`0x02`).
#[must_use]
pub fn encode_control_record(body: &[u8]) -> Vec<u8> {
    let total = CONTROL_HEADER.saturating_add(body.len());
    let mut out = Vec::with_capacity(total);
    out.push(MARKER);
    out.extend_from_slice(&(total as u16).to_le_bytes());
    out.push(CONTROL_KIND);
    out.extend_from_slice(body);
    out
}

/// Encodes a confirmed Flight Stream AHRS `0x21` record (`0x103f6403`).
#[must_use]
pub fn encode_ahrs_record(mag_heading_deg: f64, pitch_deg: f64, roll_deg: f64) -> Vec<u8> {
    let scale = 32_768.0 / 180.0;
    let wrapped = if mag_heading_deg >= 180.0 {
        mag_heading_deg - 360.0
    } else {
        mag_heading_deg
    };
    let hdg_cnt = (wrapped * scale).round().clamp(-32_768.0, 32_767.0) as i16;
    let pitch_cnt = (pitch_deg * scale).round().clamp(-32_768.0, 32_767.0) as i16;
    let roll_cnt = (roll_deg * scale).round().clamp(-32_768.0, 32_767.0) as i16;
    let mut body = Vec::with_capacity(16);
    body.extend_from_slice(&0x103f_6403u32.to_le_bytes());
    body.extend_from_slice(&hdg_cnt.to_le_bytes());
    body.extend_from_slice(&pitch_cnt.to_le_bytes());
    body.extend_from_slice(&roll_cnt.to_le_bytes());
    body.extend_from_slice(&0i16.to_le_bytes());
    body.extend_from_slice(&0i16.to_le_bytes());
    body.extend_from_slice(&0i16.to_le_bytes());
    encode_data_record(DATA_KIND, 0, 0x21, 0, &body)
}

/// Split one legacy or format-2 row. Marker payloads retain UTC, label and detail.
/// # Errors
/// Returns an error for a malformed data line or timestamp.
pub fn capture_fields(line: &str) -> Result<Option<(u64, &str, &str)>, FlightDeckError> {
    let line = line.trim_end_matches(['\r', '\n']);
    let invalid = || FlightDeckError::ConnextRecord {
        reason: "invalid capture row".into(),
    };
    let (t, stream, payload) = if let Some(rest) = line.strip_prefix("# MARKER\t") {
        let (ms, rest) = rest.split_once('\t').ok_or_else(invalid)?;
        (ms, "# MARKER", rest)
    } else {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            return Ok(None);
        }
        let mut fields = line.splitn(3, '\t');
        (
            fields.next().ok_or_else(invalid)?,
            fields.next().ok_or_else(invalid)?,
            fields.next().ok_or_else(invalid)?,
        )
    };
    Ok(Some((t.parse().map_err(|_| invalid())?, stream, payload)))
}

/// Parses `device_to_controller` rows from a `real-session.tsv` capture text.
///
/// # Errors
///
/// Returns [`FlightDeckError::ConnextRecord`] if a row contains malformed hexadecimal bytes.
#[cfg(test)]
pub fn parse_capture_tsv(tsv: &str) -> Result<Vec<ReplayRow>, FlightDeckError> {
    let mut rows = Vec::new();
    for line in tsv.split_inclusive('\n') {
        let Some((time_ms, "device_to_controller", hex_str)) = capture_fields(line)? else {
            continue;
        };
        if !line.ends_with('\n') {
            // Preserve complete legacy EOF records, ignore a torn final frame.
            let Ok(bytes) = decode_hex(hex_str) else {
                break;
            };
            if !matches!(bytes.as_slice(),[1,a,b,_,..] if usize::from(u16::from_le_bytes([*a,*b]))<=bytes.len())
            {
                break;
            }
        }
        rows.push(ReplayRow {
            time_ms,
            bytes: decode_hex(hex_str)?,
        });
    }
    Ok(rows)
}

/// Decodes an even-length hexadecimal string into bytes.
///
/// # Errors
///
/// Returns [`FlightDeckError::ConnextRecord`] on odd length or non-hex characters.
pub fn decode_hex(hex: &str) -> Result<Vec<u8>, FlightDeckError> {
    let trimmed = hex.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(FlightDeckError::ConnextRecord {
            reason: "odd hex length".to_owned(),
        });
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    let mut idx = 0usize;
    while let Some(pair) = trimmed.get(idx..idx.saturating_add(2)) {
        let byte = u8::from_str_radix(pair, 16).map_err(|_| FlightDeckError::ConnextRecord {
            reason: format!("invalid hex byte {pair}"),
        })?;
        out.push(byte);
        idx = idx.saturating_add(2);
    }
    Ok(out)
}
