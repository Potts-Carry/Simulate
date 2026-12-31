use crate::{
    reader::{Part, Row, frames, invalid, scan},
    redaction::ground::{NEARBY_MS, PanelFixes, Phase, Zones},
};
mod ground;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn timestamp(time: OffsetDateTime) -> String {
    let utc = time.to_offset(time::UtcOffset::UTC);
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        utc.date(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond()
    )
}

#[derive(Default)]
struct Writer {
    out: PathBuf,
    last_device: Option<u64>,
    last_wire: Option<u64>,
    state: String,
    interrupted: bool,
    gaps: usize,
    part: Option<BufWriter<File>>,
    size: usize,
    rows: u64,
    digest: Sha256,
    parts: Vec<Part>,
    start: String,
    end: String,
    clock: Option<(u64, OffsetDateTime)>,
}
impl Writer {
    fn close(&mut self) -> io::Result<()> {
        if let Some(mut f) = self.part.take() {
            f.flush()?;
            let digest = std::mem::take(&mut self.digest);
            self.parts.push(Part {
                name: format!("part-{:03}.tsv", self.parts.len() + 1),
                rows: self.rows,
                sha256: digest
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
            });
            self.size = 0;
            self.rows = 0;
        }
        Ok(())
    }
    fn line(&mut self, line: &str) -> io::Result<()> {
        self.part
            .as_mut()
            .ok_or_else(|| invalid("missing part"))?
            .write_all(line.as_bytes())?;
        self.digest.update(line.as_bytes());
        self.rows = self.rows.wrapping_add(1);
        self.size += line.len();
        Ok(())
    }
    fn push(&mut self, ms: u64, stream: &str, body: &str) -> io::Result<()> {
        let line = format!("{ms}\t{stream}\t{body}\n");
        if self.size + line.len() > 16777216 {
            self.close()?;
        }
        if let Some((t, utc)) = self.clock {
            let at = utc
                .checked_add(time::Duration::milliseconds(
                    i64::try_from(ms.saturating_sub(t)).map_err(|_| invalid("clock"))?,
                ))
                .ok_or_else(|| invalid("clock"))?;
            self.end = timestamp(at);
            if self.start.is_empty() {
                self.start = self.end.clone();
            }
        }
        if self.part.is_none() {
            if self.parts.len() >= 4096 {
                return Err(invalid("too many parts"));
            }
            self.part = Some(BufWriter::new(File::create_new(
                self.out
                    .join(format!("part-{:03}.tsv", self.parts.len() + 1)),
            )?));
            if stream != "clock" && !self.end.is_empty() {
                self.line(&format!("{ms}\tclock\t{}\n", self.end))?;
            }
        }
        self.line(&line)
    }
    fn visible(&mut self, ms: u64, data: Data) -> io::Result<()> {
        // Never let the evaluator time an apparent outage across a withheld
        // interval. A recovery snapshot follows every discontinuity.
        if matches!(data, Data::Gap(_)) {
            self.last_wire = None;
            self.last_device = None;
            self.interrupted = false;
        } else if let Some(last) = self.last_wire.or(self.last_device)
            && (self.interrupted || ms.saturating_sub(last) > NEARBY_MS)
        {
            let state = self.state.clone();
            self.gap(
                ms,
                &json!({"from_ms":last,"reason":"redacted","dropped":0}).to_string(),
            )?;
            self.push(ms, "app_state", &state)?;
            self.last_wire = None;
            self.last_device = None;
            self.interrupted = false;
        }
        if matches!(data, Data::Gps(_) | Data::Pressure(_)) {
            self.last_device = Some(ms);
            self.interrupted = false;
        }
        match data {
            Data::Clock(utc) => {
                self.clock = Some((ms, utc));
                self.push(ms, "clock", &timestamp(utc))
            }
            Data::State(state) => {
                self.push(ms, "app_state", &state)?;
                self.state = state;
                Ok(())
            }
            Data::Gap(payload) => self.gap(ms, &payload),
            Data::Gps(payload) => self.push(ms, "device_gps", &payload),
            Data::Pressure(payload) => self.push(ms, "device_pressure", &payload),
            Data::Wire(bytes) => {
                self.last_wire = Some(ms);
                self.interrupted = false;
                let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                self.push(ms, "device_to_controller", &hex)
            }
        }
    }
    fn gap(&mut self, ms: u64, payload: &str) -> io::Result<()> {
        self.gaps = self.gaps.saturating_add(1);
        if self.gaps > 4096 {
            return Err(invalid("redacted gap limit exceeded"));
        }
        // Leave room for the mandatory recovery state without a part clock between them.
        if self.size + 2048 > 16777216 {
            self.close()?;
        }
        self.push(ms, "gap", payload)
    }
}

enum Data {
    Clock(OffsetDateTime),
    State(String),
    Gap(String),
    Gps(String),
    Pressure(String),
    Wire(Vec<u8>),
}

impl Data {
    fn size(&self) -> usize {
        match self {
            Self::Wire(b) => b.len(),
            Self::Gps(s) | Self::Pressure(s) | Self::State(s) | Self::Gap(s) => s.len(),
            Self::Clock(_) => 32,
        }
    }
}

fn state(v: &serde_json::Value) -> String {
    let phase = v
        .get("flight_phase")
        .and_then(|v| v.as_str())
        .filter(|s| matches!(*s, "airborne" | "on_ground"))
        .unwrap_or("unknown");
    json!({
        "flight_phase":phase,
        "app":if v.get("app").and_then(|v|v.as_str())==Some("background"){"background"}else{"foreground"},
        "screen_locked":v.get("screen_locked").and_then(|v|v.as_bool()).unwrap_or(false),
        "guidance":"none","route_revision":0,"route_cause":"initial",
        "attitude_source":"unknown","position_source":"unknown","altitude_class":"unknown"
    }).to_string()
}

#[derive(Default)]
struct Tick {
    ms: u64,
    fixes: ground::Fixes,
    rows: Vec<Data>,
    bytes: usize,
}
impl Tick {
    fn add(&mut self, data: Data) -> io::Result<()> {
        self.bytes += data.size();
        if self.bytes > MAX_BYTES || self.rows.len() >= MAX_ROWS {
            return Err(invalid("redaction burst limit exceeded"));
        }
        self.rows.push(data);
        Ok(())
    }
    fn input(&mut self, r: &Row<'_>, zones: &Zones, panel: &mut PanelFixes) -> io::Result<()> {
        match r.stream {
            "clock" => {
                if let Ok(utc) = OffsetDateTime::parse(r.payload, &Rfc3339) {
                    self.add(Data::Clock(utc))?;
                }
            }
            "app_state" => self.add(Data::State(state(&serde_json::from_str(r.payload)?)))?,
            "gap" => {
                let v: serde_json::Value = serde_json::from_str(r.payload)?;
                let reason = v
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .filter(|s| matches!(*s, "backlog" | "low_disk" | "write_error"))
                    .unwrap_or("unknown");
                self.add(Data::Gap(json!({"from_ms":v.get("from_ms").and_then(|v|v.as_u64()),"reason":reason,"dropped":0}).to_string()))?;
            }
            "device_pressure" if r.payload.parse::<f64>().is_ok_and(f64::is_finite) => {
                self.add(Data::Pressure(r.payload.into()))?
            }
            "device_gps" => {
                let mut outside = ground::device(r).map(|p| zones.safe(p));
                let mut fields = r.payload.split(',');
                let age = fields
                    .nth(6)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_default();
                if outside == Some(true) {
                    if fields.next().is_none()
                        && r.payload
                            .split(',')
                            .all(|s| s.is_empty() || s.parse::<f64>().is_ok_and(f64::is_finite))
                    {
                        self.add(Data::Gps(r.payload.into()))?;
                    } else {
                        outside = None;
                    }
                }
                self.fixes.observe(self.ms, false, outside, age);
            }
            "device_to_controller" => {
                for frame in frames(&r.bytes) {
                    if let [1, _, _, 0 | 4 | 8 | 12, 0, 33 | 34, 0, 0, ..] = frame {
                        self.add(Data::Wire(frame.to_vec()))?;
                    }
                    for body in panel.read(true, frame)? {
                        let mut outside = ground::panel(&body).map(|p| zones.safe(p));
                        if outside == Some(true) {
                            if let Some(data) = ground::gps_frame(frame, body) {
                                self.add(Data::Wire(data))?;
                            } else {
                                outside = None;
                            }
                        }
                        self.fixes.observe(self.ms, true, outside, 0.);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

const MAX_ROWS: usize = 8192;
const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default)]
struct Window {
    ticks: VecDeque<Tick>,
    last: ground::Fixes,
    phase: Phase,
    rows: usize,
    bytes: usize,
    gps: PanelFixes,
    delivery: Delivery,
}
impl Window {
    fn row(&mut self, row: Row<'_>, zones: &Zones, w: &mut Writer) -> io::Result<()> {
        if row.stream == "gap" {
            self.reset(Phase::Unknown, w)?;
        } else if row.stream == "app_state" {
            let phase = Phase::state(row.payload)?;
            if self.phase != phase {
                self.reset(phase, w)?;
            }
        }
        while self
            .ticks
            .front()
            .is_some_and(|t| row.ms.saturating_sub(t.ms) > NEARBY_MS)
        {
            self.release(w)?;
        }
        if self.ticks.back().is_none_or(|t| t.ms != row.ms) {
            self.ticks.push_back(Tick {
                ms: row.ms,
                ..Tick::default()
            });
        }
        let tick = self
            .ticks
            .back_mut()
            .ok_or_else(|| invalid("missing redaction time"))?;
        let (size, n) = (tick.bytes, tick.rows.len());
        tick.input(&row, zones, &mut self.gps)?;
        self.bytes += tick.bytes - size;
        self.rows += tick.rows.len() - n;
        if self.bytes > MAX_BYTES || self.rows > MAX_ROWS {
            return Err(invalid("redaction lookahead limit exceeded"));
        }
        Ok(())
    }
    fn reset(&mut self, phase: Phase, w: &mut Writer) -> io::Result<()> {
        while !self.ticks.is_empty() {
            self.release(w)?;
        }
        self.delivery.stop(w)?;
        self.last = ground::Fixes::default();
        self.gps = PanelFixes::default();
        self.phase = phase;
        Ok(())
    }
    fn release(&mut self, w: &mut Writer) -> io::Result<()> {
        let Some(tick) = self.ticks.pop_front() else {
            return Ok(());
        };
        self.bytes -= tick.bytes;
        self.rows -= tick.rows.len();
        // A later row with the same receive time can veto the entire
        // burst, but cannot retrospectively authorize a measurement.
        let mut anchored = self.last.fresh(tick.ms);
        let (agree, safe) =
            self.last
                .assess(tick.ms, tick.fixes, self.ticks.iter().map(|t| t.fixes));
        let allowed = self.phase == Phase::Air && safe;
        if !allowed
            || !anchored
            || self
                .delivery
                .waiting
                .first()
                .is_some_and(|(ms, _)| tick.ms - ms > NEARBY_MS)
        {
            self.delivery.stop(w)?;
        }
        w.interrupted |= tick.fixes.withheld();
        for data in tick.rows {
            match &data {
                Data::Wire(b) if matches!(b.get(5), Some(33 | 34)) => {
                    if allowed && anchored {
                        self.delivery.motion(tick.ms, b, w)?;
                    } else {
                        w.interrupted = true;
                    }
                }
                Data::Pressure(_) if !allowed || !anchored => w.interrupted = true,
                Data::Gps(_) | Data::Wire(_) if !agree => w.interrupted = true,
                Data::Gps(_) | Data::Wire(_) => {
                    anchored = true;
                    self.delivery.send(tick.ms, data, w)?;
                }
                _ => self.delivery.send(tick.ms, data, w)?,
            }
        }
        Ok(())
    }
}

// A fragmented sensor record is released atomically. Intervening rows wait
// behind it in file order. Invalid, incomplete or interrupted chains disappear.
#[derive(Default)]
struct Delivery {
    chains: BTreeMap<u8, Chain>,
    waiting: Vec<(u64, Option<Data>)>,
    bytes: usize,
}
#[derive(Default)]
struct Chain {
    body: Vec<u8>,
    pieces: Vec<(usize, Data)>,
}
fn valid_motion(svc: u8, body: &[u8]) -> bool {
    matches!((svc,body),(33,[3,100,63,16,..]) if body.len()==16)
        || svc == 34 && <[u8; 4]>::try_from(body).is_ok_and(|b| f32::from_le_bytes(b).is_finite())
}
impl Delivery {
    fn stop(&mut self, w: &mut Writer) -> io::Result<()> {
        self.chains.clear();
        for (ms, data) in self.waiting.drain(..) {
            if let Some(data) = data {
                w.visible(ms, data)?;
            }
        }
        self.bytes = 0;
        Ok(())
    }
    fn send(&mut self, ms: u64, data: Data, w: &mut Writer) -> io::Result<()> {
        if self.chains.is_empty() {
            return w.visible(ms, data);
        }
        self.hold(ms, Some(data))
    }
    fn hold(&mut self, ms: u64, data: Option<Data>) -> io::Result<()> {
        self.bytes += data.as_ref().map_or(32, Data::size);
        if self.waiting.len() >= MAX_ROWS || self.bytes > MAX_BYTES {
            return Err(invalid("motion fragment buffer limit exceeded"));
        }
        self.waiting.push((ms, data));
        Ok(())
    }
    fn motion(&mut self, ms: u64, frame: &[u8], w: &mut Writer) -> io::Result<()> {
        let [_, _, _, kind, _, svc, _, _, body @ ..] = frame else {
            return Ok(());
        };
        if matches!(kind, 4 | 12) {
            self.chains.remove(svc);
        }
        if self.chains.is_empty() {
            self.stop(w)?;
        }
        if *kind == 12 {
            if valid_motion(*svc, body) {
                self.send(ms, Data::Wire(frame.to_vec()), w)?;
            }
            return Ok(());
        }
        if *kind == 4 {
            self.chains.insert(*svc, Chain::default());
        }
        let Some(mut chain) = self.chains.remove(svc) else {
            return Ok(());
        };
        if !body.is_empty() && chain.body.len() + body.len() <= 16 {
            chain.body.extend_from_slice(body);
            chain
                .pieces
                .push((self.waiting.len(), Data::Wire(frame.to_vec())));
            self.hold(ms, None)?;
            if *kind != 8 {
                self.chains.insert(*svc, chain);
            } else if valid_motion(*svc, &chain.body) {
                for (i, data) in chain.pieces {
                    if let Some((_, slot)) = self.waiting.get_mut(i) {
                        *slot = Some(data);
                    }
                }
            }
        }
        if self.chains.is_empty() {
            self.stop(w)?;
        }
        Ok(())
    }
}

/// Write a new privacy-filtered recording without translating positions.
/// # Errors
/// Refuses existing destinations, uncertain ground endpoints, cut recordings and protection overflows.
pub fn redact(input: &Path, out: &Path) -> io::Result<()> {
    let ground::SurveyResult {
        zones,
        rows,
        events,
    } = ground::survey(input)?;
    fs::create_dir(out)?;
    let mut w = Writer {
        out: out.to_owned(),
        state: state(&json!({})),
        ..Writer::default()
    };
    let mut events = events.into_iter().peekable();
    let mut window = Window::default();
    let second = scan(input, |r| {
        while let Some((_, phase)) = events.next_if(|(ms, _)| *ms <= r.ms) {
            window.reset(phase, &mut w)?;
        }
        window.row(r, &zones, &mut w)
    })?;
    window.reset(Phase::Unknown, &mut w)?;
    if second.cut || second.rows != rows {
        return Err(invalid("source changed"));
    }
    w.close()?;
    let manifest = json!({"version":2,"start":w.start,"end":w.end,"parts":w.parts,"panelSoftware":[],"appBuild":"redacted"});
    serde_json::to_writer(File::create_new(out.join("manifest.json"))?, &manifest)?;
    Ok(())
}
