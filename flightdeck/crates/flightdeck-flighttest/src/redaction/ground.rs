//! Discover exclusion zones before writing any part. Both receivers contribute,
//! including when they disagree or the app selects only one for navigation.
use crate::{
    position::{Fix, distance, sentence, valid},
    reader::{Row, frames, invalid, scan},
};
use flightdeck_link::connext::{framing::FragmentAssembler, nmea::decode_nmea_position};
use serde_json::Value;
use std::{collections::BTreeMap, io, path::Path};

const MAX_CENTRES: usize = 1024;
const MERGE_NM: f64 = 0.5;
// Includes a 0.04 NM allowance for spherical distance error.
const RADIUS_NM: f64 = 5.04;
pub(super) const NEARBY_MS: u64 = 1500;

#[derive(Clone, Copy)]
struct Point(f64, f64);
impl Point {
    fn range(self, p: Self) -> f64 {
        distance(self.0, self.1, p.0, p.1)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Position {
    point: Point,
    speed: Option<f64>,
}

pub(super) fn device(row: &Row<'_>) -> Option<Position> {
    let fix = Fix::parse(row.ms, None, row.payload)?;
    Some(Position {
        point: Point(fix.lat, fix.lon),
        speed: fix.speed,
    })
}

pub(super) fn panel(body: &[u8]) -> Option<Position> {
    let text = sentence(body)?;
    if text.matches('$').count() != 1 {
        return None;
    }
    let p = decode_nmea_position(body)?;
    if !p.fix_valid || !valid(p.latitude_deg, p.longitude_deg) {
        return None;
    }
    // A stationary receiver may omit track. Missing speed is not zero.
    let speed = if p.reports_altitude {
        None
    } else {
        text.split(',')
            .nth(7)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s >= 0.)
    };
    Some(Position {
        point: Point(p.latitude_deg, p.longitude_deg),
        speed,
    })
}

struct Zone {
    centre: Point,
    spread: f64,
}
#[derive(Default)]
pub(super) struct Zones(Vec<Zone>);
impl Zones {
    fn protect(&mut self, p: Point) -> io::Result<()> {
        for zone in &mut self.0 {
            let offset = zone.centre.range(p);
            if offset < MERGE_NM {
                // Never move the centre. By the triangle inequality this
                // covers the entire exclusion disc of every merged point.
                zone.spread = zone.spread.max(offset);
                return Ok(());
            }
        }
        if self.0.len() >= MAX_CENTRES {
            return Err(invalid(
                "ground protection limit exceeded (1024 separate places)",
            ));
        }
        self.0.push(Zone {
            centre: p,
            spread: 0.,
        });
        Ok(())
    }
    pub(super) fn safe(&self, position: Position) -> bool {
        !self.0.is_empty()
            && self
                .0
                .iter()
                .all(|z| z.centre.range(position.point) > RADIUS_NM + z.spread)
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Phase {
    #[default]
    Unknown,
    Ground,
    Air,
}
impl Phase {
    pub(super) fn state(text: &str) -> io::Result<Self> {
        let v: Value = serde_json::from_str(text)?;
        Ok(match v.get("flight_phase").and_then(Value::as_str) {
            Some("on_ground") => Self::Ground,
            Some("airborne") => Self::Air,
            _ => Self::Unknown,
        })
    }
}

#[derive(Default)]
struct Receiver {
    last: Option<(u64, Point)>,
    protect_next: bool,
    sampled_ground: bool,
}
#[derive(Default)]
struct Survey {
    zones: Zones,
    device: Receiver,
    panel: Receiver,
    phase: Phase,
    saw_position: bool,
    first: Option<bool>,
    opening_gga: Option<(u64, Point)>,
    last_on_ground: bool,
    slow: Option<u64>,
    departure: Option<u64>,
    leading_gap: bool,
    trailing_gap: bool,
    panel_fixes: PanelFixes,
}
#[derive(Default)]
pub(super) struct PanelFixes {
    inbound: FragmentAssembler,
    outbound: FragmentAssembler,
    // A GPS sentence may straddle complete Connext data records.
    partial: BTreeMap<(bool, u8), Vec<u8>>,
}
impl PanelFixes {
    pub(super) fn read(&mut self, inbound: bool, frame: &[u8]) -> io::Result<Vec<Vec<u8>>> {
        let mut fixes = Vec::new();

        let [1, _, _, kind, src @ 0..=3, 32, 0, 0, raw @ ..] = frame else {
            return Ok(fixes);
        };
        let assembler = if inbound {
            &mut self.inbound
        } else {
            &mut self.outbound
        };
        let Some(body) = assembler.push(*kind, *src, 32, 0, raw) else {
            return Ok(fixes);
        };
        let key = (inbound, *src);
        let mut pending = self.partial.remove(&key).unwrap_or_default();
        for byte in body {
            if matches!(byte, b'$' | b'\r' | b'\n' | 0) {
                Self::read_sentence(&mut fixes, &pending);
                pending.clear();
            }
            if byte == b'$' || !pending.is_empty() {
                if pending.len() >= 4096 {
                    return Err(invalid("panel GPS sentence exceeds protection limit"));
                }
                pending.push(byte);
            }
        }
        if !pending.is_empty() {
            // As in the panel receiver, a checksum ends a sentence even
            // when the transport omits CRLF. Also handle bare GGA/RMC.
            let complete = match pending.iter().position(|&b| b == b'*') {
                Some(star) => pending.len() >= star + 3,
                None => {
                    let commas = pending.iter().filter(|&&b| b == b',').count();
                    match pending.get(3..6) {
                        Some(b"GGA") => commas >= 14,
                        Some(b"RMC") => commas >= 11,
                        _ => false,
                    }
                }
            };
            if complete {
                Self::read_sentence(&mut fixes, &pending);
            } else {
                self.partial.insert(key, pending);
            }
        }
        Ok(fixes)
    }
    fn read_sentence(fixes: &mut Vec<Vec<u8>>, body: &[u8]) {
        if matches!(body.get(3..6), Some(b"GGA" | b"RMC")) {
            fixes.push(body.to_vec());
        }
    }
}
impl Survey {
    fn transition(&mut self, ms: u64, phase: Phase) -> io::Result<()> {
        if phase == Phase::Air && self.first.is_none() {
            return Err(invalid(
                "recording must begin on the ground with a trustworthy position",
            ));
        }
        if phase == Phase::Air {
            self.last_on_ground = false;
        }
        if phase != self.phase && self.phase == Phase::Ground {
            // The ground side of each transition is protected in observe.
            // Bracket a touch-and-go between fixes on each receiver separately.
            self.bracket(true)?;
            self.departure = Some(ms);
        } else if phase != self.phase && phase == Phase::Ground {
            self.protect_recent(ms)?;
        }
        self.phase = phase;
        Ok(())
    }
    fn bracket(&mut self, only_unsampled: bool) -> io::Result<()> {
        for source in [&mut self.device, &mut self.panel] {
            if std::mem::take(&mut source.sampled_ground) && only_unsampled {
                continue;
            }
            if let Some((_, p)) = source.last {
                self.zones.protect(p)?;
            }
            source.protect_next = true;
        }
        Ok(())
    }
    fn protect_recent(&mut self, ms: u64) -> io::Result<()> {
        for receiver in [&self.device, &self.panel] {
            if let Some((t, p)) = receiver.last
                && ms.abs_diff(t) <= NEARBY_MS
            {
                self.zones.protect(p)?;
            }
        }
        Ok(())
    }
    fn observe(&mut self, ms: u64, pos: Position, is_panel: bool) -> io::Result<()> {
        let slow = pos.speed.is_some_and(|s| s < 30.);
        if slow {
            self.slow = Some(ms);
            self.protect_recent(ms)?;
        }
        let near_stop = self.slow.is_some_and(|t| ms.abs_diff(t) <= NEARBY_MS);
        let ground = match self.phase {
            Phase::Air => false,
            Phase::Ground => true,
            Phase::Unknown => slow || pos.speed.is_none() && near_stop,
        };
        // Allow the speed-bearing RMC to follow a speedless GGA in the
        // opening burst of an older recording without phase rows.
        if self.first.is_none() {
            self.first = Some(ground);
            if is_panel && pos.speed.is_none() && self.phase == Phase::Unknown {
                self.opening_gga = Some((ms, pos.point));
            }
        } else if is_panel
            && pos.speed.is_some()
            && let Some((t, point)) = self.opening_gga.take()
            && self.phase == Phase::Unknown
            && slow
            && ms.abs_diff(t) <= NEARBY_MS
            && point.range(pos.point) < MERGE_NM
        {
            self.first = Some(true);
        }
        self.last_on_ground = ground;
        self.trailing_gap = false;
        let source = if is_panel {
            &mut self.panel
        } else {
            &mut self.device
        };
        let departing = self.departure.is_some_and(|t| ms.abs_diff(t) <= NEARBY_MS);
        if source.last.is_none() || source.protect_next || ground || near_stop || departing {
            self.zones.protect(pos.point)?;
        }
        source.sampled_ground |= self.phase == Phase::Ground;
        source.protect_next = false;
        source.last = Some((ms, pos.point));
        Ok(())
    }
    fn row(&mut self, row: Row<'_>) -> io::Result<()> {
        match row.stream {
            "app_state" => self.transition(row.ms, Phase::state(row.payload)?)?,
            "gap" => {
                self.leading_gap |= self.first.is_none();
                self.trailing_gap = true;
                self.slow = None;
                self.departure = None;
                self.opening_gga = None;
                self.panel_fixes = PanelFixes::default();
                self.bracket(false)?;
                self.phase = Phase::Unknown;
            }
            "device_gps" => {
                self.saw_position = true;
                if let Some(p) = device(&row) {
                    self.observe(row.ms, p, false)?;
                }
            }
            _ => {
                for frame in frames(&row.bytes) {
                    for body in self
                        .panel_fixes
                        .read(row.stream == "device_to_controller", frame)?
                    {
                        self.saw_position = true;
                        if let Some(p) = panel(&body) {
                            self.observe(row.ms, p, true)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn finish(mut self) -> io::Result<Zones> {
        if self.leading_gap || self.trailing_gap {
            return Err(invalid("gap hides a recording endpoint"));
        }
        if self.saw_position && self.first.is_none() {
            return Err(invalid("no trustworthy first and last position"));
        }
        if self.phase == Phase::Air
            || self.first == Some(false)
            || self.saw_position && !self.last_on_ground
            || !self.saw_position && self.phase != Phase::Ground
        {
            return Err(invalid(
                "recording must begin and end on the ground with trustworthy fixes",
            ));
        }
        self.bracket(false)?;
        Ok(self.zones)
    }
}

// Markers may describe an event earlier than their row. Resolve their times
// before visiting fixes, without retaining the track or reordering wire data.
pub(super) struct SurveyResult {
    pub zones: Zones,
    pub rows: u64,
    pub events: Vec<(u64, Phase)>,
}
pub(super) fn survey(input: &Path) -> io::Result<SurveyResult> {
    let mut events = Vec::new();
    let check = scan(input, |row| {
        if row.stream == "# MARKER" {
            let mut fields = row.payload.split('\t');
            let phase = match fields.nth(1) {
                Some("landing") => Phase::Ground,
                Some("takeoff") => Phase::Air,
                _ => return Ok(()),
            };
            let delay = fields
                .next()
                .and_then(|s| s.strip_prefix("delay_ms="))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_default();
            if events.len() >= 4096 {
                return Err(invalid("ground transition limit exceeded"));
            }
            events.push((row.ms.saturating_sub(delay), phase));
        }
        Ok(())
    })?;
    if check.cut {
        return Err(invalid("cut recording may hide a ground endpoint"));
    }
    events.sort_by_key(|v| v.0);
    let mut changes = events.iter().copied().peekable();
    let mut survey = Survey::default();
    let second = scan(input, |row| {
        while let Some((ms, phase)) = changes.next_if(|(ms, _)| *ms <= row.ms) {
            survey.transition(ms, phase)?;
        }
        survey.row(row)
    })?;
    if second.cut || second.rows != check.rows {
        return Err(invalid("source changed during ground survey"));
    }
    Ok(SurveyResult {
        zones: survey.finish()?,
        rows: check.rows,
        events,
    })
}

pub(super) fn gps_frame(frame: &[u8], mut body: Vec<u8>) -> Option<Vec<u8>> {
    let [_, _, _, _, src, ..] = frame else {
        return None;
    };
    if body.len() + 10 > flightdeck_link::connext::framing::MAX_RECORD_LEN {
        return None;
    }
    let payload = std::str::from_utf8(&body).ok()?;
    let (sentence, _) = payload.split_once('*')?;
    let (tag, fields) = sentence.split_once(',')?;
    if !matches!(tag, "$GPGGA" | "$GNGGA" | "$GPRMC" | "$GNRMC")
        || !fields.split(',').all(|x| {
            matches!(x, "" | "A" | "V" | "N" | "E" | "W" | "S" | "M" | "D")
                || x.parse::<f64>().is_ok_and(f64::is_finite)
        })
    {
        return None;
    }
    body.extend_from_slice(b"\r\n");
    Some(flightdeck_link::connext::encode_data_record(
        12, *src, 32, 0, &body,
    ))
}

// Each receiver is independent. Simultaneous sentences are one
// observation for privacy purposes, with any invalid or inside reading a veto.
#[derive(Clone, Copy)]
struct Observation {
    ms: u64,
    outside: bool,
    inside: bool,
    age: f64,
}
#[derive(Default, Clone, Copy)]
pub(super) struct Fixes([Option<Observation>; 2]);
impl Fixes {
    pub(super) fn observe(&mut self, ms: u64, panel: bool, outside: Option<bool>, age: f64) {
        let [device, wire] = &mut self.0;
        let slot = if panel { wire } else { device };
        let current = slot.get_or_insert(Observation {
            ms,
            outside: true,
            inside: false,
            age,
        });
        current.inside |= outside == Some(false);
        current.outside &= outside == Some(true);
        current.age = current.age.max(age);
    }
    pub(super) fn withheld(&self) -> bool {
        self.0.iter().flatten().any(|f| !f.outside)
    }
    pub(super) fn fresh(&self, ms: u64) -> bool {
        let mut live = self.0.iter().flatten().filter(|f| ms - f.ms <= NEARBY_MS);
        live.clone().all(|f| f.outside)
            && live.any(|f| (ms - f.ms) as f64 + f.age <= NEARBY_MS as f64)
    }
    // Look for the first subsequent report from each receiver separately.
    // An outside panel fix must not mask an approaching device fix, or vice versa.
    pub(super) fn assess(
        &mut self,
        ms: u64,
        current: Self,
        future: impl Iterator<Item = Self>,
    ) -> (bool, bool) {
        for (last, fix) in self.0.iter_mut().zip(current.0) {
            if fix.is_some() {
                *last = fix;
            }
        }
        let clear = self
            .0
            .iter()
            .flatten()
            .all(|f| !f.inside || ms - f.ms > NEARBY_MS);
        let mut next = [None; 2];
        for later in future {
            for (slot, fix) in next.iter_mut().zip(later.0) {
                if slot.is_none() {
                    *slot = fix;
                }
            }
            if next.iter().all(Option::is_some) {
                break;
            }
        }
        let bracketed =
            next.iter().any(Option::is_some) && next.iter().flatten().all(|f| f.outside);
        (clear, self.fresh(ms) && bracketed)
    }
}
