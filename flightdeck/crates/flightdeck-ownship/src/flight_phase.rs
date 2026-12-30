//! Conservative ground/air transitions and bounded manoeuvre history.
use std::collections::VecDeque;

/// Flight phase inferred from fresh aircraft observations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlightPhase {
    /// Slow, stable ground motion.
    OnGround,
    /// Sustained flight, including short interruptions and touch-and-goes.
    Airborne,
    /// Insufficient evidence or accelerating through taxi speed.
    #[default]
    Unknown,
}

impl FlightPhase {
    /// Stable label for recordings and receiver status.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Airborne => "airborne",
            Self::OnGround => "on_ground",
        }
    }
}

/// Fresh observations only. Missing speed is never interpreted as zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Ground speed in knots.
    pub speed_kt: Option<f64>,
    /// GPS MSL altitude in feet.
    pub gps_ft: Option<f64>,
    /// Aircraft pressure altitude in feet, never cabin pressure.
    pub pressure_ft: Option<f64>,
    /// True track in degrees.
    pub track_deg: Option<f64>,
}

/// A timed recorder marker, with a session-local sequence number.
#[derive(Clone, Debug)]
pub struct Event {
    /// Event sequence number.
    pub sequence: u64,
    /// Monotonic observation time, including the actual start of a confirmed turn.
    pub time_ms: u64,
    /// Stable lower-case marker label.
    pub kind: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct HeightRange {
    since: Option<u64>,
    low: f64,
    high: f64,
}

impl HeightRange {
    fn extend(previous: Option<Self>, now: u64, height: Option<f64>) -> Option<Self> {
        let Some(h) = height.filter(|h| h.is_finite()) else {
            // A dropout breaks continuity but a jump on return still vetoes the other source.
            return previous.map(|range| Self {
                since: None,
                ..range
            });
        };
        let mut range = previous.unwrap_or(Self {
            since: None,
            low: h,
            high: h,
        });
        range.since.get_or_insert(now);
        range.low = range.low.min(h);
        range.high = range.high.max(h);
        Some(range)
    }
}

/// Stateful detector. Keep across short link losses.
#[derive(Clone, Debug, Default)]
pub struct Detector {
    phase: FlightPhase,
    speed: Option<f64>,
    speed_ms: Option<u64>,
    last: Option<u64>,
    gps: Option<HeightRange>,
    pressure: Option<HeightRange>,
    fast: Option<u64>,
    base: Option<Sample>,
    track: Option<(f64, u64)>,
    turn: Option<(f64, u64)>,
    vertical: Option<(bool, f64, f64, u64)>,
    climbing: bool,
    events: VecDeque<Event>,
    sequence: u64,
}

impl Detector {
    /// Current inferred state.
    pub const fn phase(&self) -> FlightPhase {
        self.phase
    }

    /// Check the original observation time, even when rendering a cached vector.
    pub fn speed_fresh(&self, now: u64) -> bool {
        self.speed_ms
            .and_then(|t| now.checked_sub(t))
            .is_some_and(|age| age <= 3000)
    }

    /// Preserve the manual-load notice for confirmed flight or last known fast motion.
    pub fn airborne_or_fast(&self) -> bool {
        self.phase == FlightPhase::Airborne || self.speed.is_some_and(|v| v > 30.)
    }

    /// Only confirmed ground operation with recent taxi speed permits a staging probe.
    pub fn probes_allowed(&self, now: u64) -> bool {
        self.can_clear_route(now) && self.speed.is_some_and(|v| v <= 30.)
    }

    /// Automatic deletion needs positive evidence of ground operation.
    pub fn can_clear_route(&self, now: u64) -> bool {
        self.phase == FlightPhase::OnGround && self.speed_fresh(now)
    }

    /// Last 32 events in detection order.
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.iter()
    }

    fn mark(&mut self, kind: &'static str, time_ms: u64) {
        if self.events.len() >= 32 {
            self.events.pop_front();
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.events.push_back(Event {
            kind,
            time_ms,
            sequence: self.sequence,
        });
    }

    /// Advance with a monotonic sample. A gap interrupts dwell timers, never implies landing.
    pub fn update(&mut self, now: u64, s: Sample) {
        self.observe(now, s, Some(now));
    }

    /// Update from a composite sample carrying the ground vector's original timestamp.
    pub fn observe(&mut self, now: u64, s: Sample, observed: Option<u64>) {
        if self.last.is_some_and(|t| now < t) {
            return;
        }
        let speed = s
            .speed_kt
            .filter(|v| v.is_finite() && *v >= 0. && observed.is_some());
        if speed.is_some() && observed < self.speed_ms {
            return;
        }
        if speed.is_none() || self.last.is_some_and(|t| now.saturating_sub(t) > 3000) {
            self.gps = None;
            self.pressure = None;
            self.fast = None;
            self.track = None;
            self.end_turn(now);
            self.vertical = None;
            self.climbing = false;
            self.base = None;
        }
        let Some(v) = speed else {
            return;
        };
        self.last = Some(now);
        self.speed = Some(v);
        self.speed_ms = observed;
        let base = *self.base.get_or_insert(s);
        let gps = s.gps_ft.zip(base.gps_ft).map(|(a, b)| a - b);
        let baro = s.pressure_ft.zip(base.pressure_ft).map(|(a, b)| a - b);
        if v <= 30. {
            self.fast = None;
            self.base = Some(s);
            self.observe_ground(now, v, s);
        } else {
            self.gps = None;
            self.pressure = None;
            if self.phase != FlightPhase::Airborne {
                self.phase = FlightPhase::Unknown;
                let rising = gps.is_some_and(|d| d >= 60.) || baro.is_some_and(|d| d >= 80.);
                if v < 45. {
                    self.fast = None;
                } else if now.saturating_sub(*self.fast.get_or_insert(now)) >= 3000
                    && (rising || v >= 65.)
                {
                    self.phase = FlightPhase::Airborne;
                    self.mark("takeoff", now);
                }
            }
        }
        if v > 30. {
            self.observe_turn(now, s.track_deg);
            self.observe_height(now, s);
        } else {
            self.track = None;
            self.end_turn(now);
            self.vertical = None;
            self.climbing = false;
        }
    }

    fn observe_ground(&mut self, now: u64, speed: f64, s: Sample) {
        let landing = self.phase == FlightPhase::Airborne;
        if self.phase == FlightPhase::OnGround
            || (landing && speed > 22.)
            || (s.gps_ft.is_none() && s.pressure_ft.is_none())
        {
            self.gps = None;
            self.pressure = None;
            return;
        }
        // One source must span the dwell. Movement on either vetoes both.
        self.gps = HeightRange::extend(self.gps, now, s.gps_ft);
        self.pressure = HeightRange::extend(self.pressure, now, s.pressure_ft);
        let ranges = self.gps.into_iter().chain(self.pressure);
        if ranges.clone().any(|h| h.high - h.low > 40.) {
            self.gps = HeightRange::extend(None, now, s.gps_ft);
            self.pressure = HeightRange::extend(None, now, s.pressure_ft);
            return;
        }
        let dwell = if landing { 12000 } else { 5000 };
        if ranges
            .filter_map(|h| h.since)
            .any(|start| now.saturating_sub(start) >= dwell)
        {
            self.phase = FlightPhase::OnGround;
            if landing {
                self.mark("landing", now);
            }
        }
    }

    fn observe_turn(&mut self, now: u64, track: Option<f64>) {
        let Some(t) = track.filter(|t| t.is_finite()) else {
            return;
        };
        let (previous, changed) = *self.track.get_or_insert((t, now));
        let delta = (t - previous + 180.).rem_euclid(360.) - 180.;
        if delta.abs() >= 1. {
            if self.turn.is_some_and(|(angle, _)| angle * delta < 0.) {
                self.end_turn(changed);
            }
            let (total, start) = self.turn.unwrap_or((0., changed));
            let next = total + delta;
            if total.abs() < 30. && next.abs() >= 30. {
                self.mark("turn_start", start);
            }
            self.turn = Some((next, start));
            self.track = Some((t, now));
        } else if now.saturating_sub(changed) >= 3000 {
            self.end_turn(changed);
            self.track = Some((t, now));
        }
    }

    fn end_turn(&mut self, now: u64) {
        if self
            .turn
            .take()
            .is_some_and(|(angle, _)| angle.abs() >= 30.)
        {
            self.mark("turn_end", now);
        }
    }

    fn observe_height(&mut self, now: u64, s: Sample) {
        let Some(h) = s.pressure_ft.or(s.gps_ft).filter(|v| v.is_finite()) else {
            return;
        };
        let baro = s.pressure_ft.is_some();
        let (source, mut base, mut prev, mut changed) = self.vertical.unwrap_or((baro, h, h, now));
        if source != baro {
            self.vertical = Some((baro, h, h, now));
            self.climbing = false;
            return;
        }
        if (h - base).abs() >= 500. {
            self.mark(if h > base { "climb" } else { "descent" }, now);
            base = h;
        }
        if (h - prev).abs() >= 15. {
            changed = now;
            prev = h;
            self.climbing = true;
        } else if self.climbing && now.saturating_sub(changed) >= 8000 {
            self.mark("level_off", now);
            self.climbing = false;
            base = h;
        }
        self.vertical = Some((baro, base, prev, changed));
    }
}
