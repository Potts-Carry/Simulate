//! Fit integrated body Z rotation and heading change separately.
use crate::catalog::{Book, Range};
use flightdeck_link::connext::nmea::decode_ahrs;

#[derive(Default, Clone, Copy)]
pub(crate) struct Turn {
    start: u64,
    end: u64,
    bank: f64,
    initial_heading: f64,
    sweep: f64,
    heading: f64,
    body: f64,
    counts: f64,
    seconds: f64,
}
#[derive(Default)]
struct Mean {
    n: u64,
    sum: f64,
}
impl Mean {
    fn push(&mut self, v: f64) {
        self.sum += v;
        self.n = self.n.wrapping_add(1);
    }
    fn get(&self) -> f64 {
        self.sum / self.n.max(1) as f64
    }
}

#[derive(Clone, Copy)]
struct Sample {
    ms: u64,
    heading: f64,
    roll: f64,
    pitch: f64,
    yaw: f64,
}

// Slope of receipt time against sample index. Equal timestamps are
// legitimate samples. Over long windows, transport delay affects the
// intercept while the slope measures the panel's sample period.
#[derive(Default)]
struct Cadence {
    n: f64,
    mean: f64,
    covariance: f64,
}
impl Cadence {
    fn push(&mut self, ms: u64) {
        let t = ms as f64 / 1000.;
        self.n += 1.;
        self.mean += (t - self.mean) / self.n;
        self.covariance += (self.n / 2.) * (t - self.mean);
    }
    fn period(&self) -> Option<f64> {
        let dt = 12. * self.covariance / (self.n * (self.n * self.n - 1.));
        (0.15..=0.25).contains(&dt).then_some(dt)
    }
}

#[derive(Default)]
pub(crate) struct Attitude {
    samples: std::collections::VecDeque<Sample>,
    prev: Option<Sample>,
    cadence: Cadence,
    rollout: u8,
    turn: Turn,
    straight: Mean,
    coordinated: Mean,
    slip: Mean,
    climb: u64,
    level: u64,
    longitudinal: Mean,
    normal: Mean,
}
impl Attitude {
    pub fn sample(
        &mut self,
        ms: u64,
        body: &[u8],
        vertical: Option<f64>,
        book: &mut Book,
    ) -> Option<()> {
        let sample = decode_ahrs(0, body)?;
        let (hdg, roll, pitch) = (
            sample.magnetic_heading_deg?,
            sample.roll_deg?,
            sample.pitch_deg?,
        );
        let [a, b, c] = sample.raw_axes_456.map(f64::from);
        let mut heading = hdg;
        if let Some(last) = self.samples.back() {
            let delta = (hdg - last.heading + 180.).rem_euclid(360.) - 180.;
            if ms.saturating_sub(last.ms) > 1500 || delta.abs() > 15. {
                self.end_turn(book);
                self.samples.clear();
                self.prev = None;
                self.cadence = Cadence::default();
            } else {
                heading = last.heading + delta;
            }
        }
        self.cadence.push(ms);
        self.samples.push_back(Sample {
            ms,
            heading,
            roll,
            pitch,
            yaw: c,
        });
        if self.samples.len() <= 5 {
            return None;
        }
        let old = self.samples.pop_front()?;
        let smooth = self.smooth();
        let prev = std::mem::replace(&mut self.prev, smooth);
        let rate = (heading - old.heading) / (5. * self.cadence.period().unwrap_or(0.2));
        let turning = smooth.is_some_and(|s| {
            s.roll.abs() >= 5.
                && s.roll.abs() <= 65.
                && rate.abs() >= 0.5
                && rate.signum() == s.roll.signum()
        });
        if turning {
            self.rollout = 0;
            if let (Some(a), Some(b)) = (prev, smooth) {
                self.integrate(a, b, old.heading, heading, book);
            }
        } else {
            self.rollout = self.rollout.saturating_add(1);
            if self.rollout >= 5 {
                self.end_turn(book);
            }
        }
        self.axes(smooth?, vertical, turning, rate, [a, b])
    }
    fn axes(
        &mut self,
        sample: Sample,
        vertical: Option<f64>,
        turning: bool,
        rate: f64,
        [a, b]: [f64; 2],
    ) -> Option<()> {
        let Sample { pitch, roll, .. } = sample;
        if turning {
            self.coordinated.push(a);
        } else if rate.abs() <= 0.2 {
            if roll.abs() <= 0.5 {
                self.straight.push(a);
            } else if roll.abs() >= 5. {
                self.slip.push(a / (roll.to_radians().sin() * 1000.));
            }
        }
        let climb = vertical?;
        if climb > 300. && pitch >= 3. && roll.abs() < 2. {
            self.climb = self.climb.wrapping_add(1);
        } else if turning && climb.abs() < 100. && roll.abs() >= 15. {
            self.level = self.level.wrapping_add(1);
        } else {
            return None;
        }
        self.longitudinal
            .push((b + 1000. * pitch.to_radians().sin()).powi(2));
        self.normal
            .push((b - 1000. * (roll.to_radians().cos().recip() - 1.)).powi(2));
        Some(())
    }
    // Use identical moving averages for both sides of the integral.
    // Exclude windows straddling large bank or pitch steps.
    fn smooth(&self) -> Option<Sample> {
        let first = self.samples.front()?;
        let mut mean = Sample {
            ms: first.ms,
            heading: 0.,
            pitch: 0.,
            roll: 0.,
            yaw: 0.,
        };
        for s in &self.samples {
            if (s.roll - first.roll).abs() > 2. || (s.pitch - first.pitch).abs() > 2. {
                return None;
            }
            mean.heading += s.heading / 5.;
            mean.roll += s.roll / 5.;
            mean.pitch += s.pitch / 5.;
            mean.yaw += s.yaw / 5.;
        }
        Some(mean)
    }
    fn integrate(&mut self, a: Sample, b: Sample, start: f64, end: f64, book: &mut Book) {
        let dh = b.heading - a.heading;
        let bank = (a.roll + b.roll) * 0.5;
        if self.turn.heading * bank < 0. {
            self.end_turn(book);
        }
        let turn = &mut self.turn;
        if turn.seconds == 0. {
            turn.start = a.ms;
            turn.initial_heading = start;
        }
        // The first and last window centres are each two samples inside the
        // turn. Qualify its full observed extent, then fit like-filtered data.
        turn.sweep = end - turn.initial_heading;
        turn.end = self.samples.back().map_or(b.ms, |v| v.ms);
        let phi = bank.to_radians();
        turn.heading += dh;
        turn.body += dh * phi.cos() * ((b.pitch + a.pitch) * 0.5).to_radians().cos()
            - (b.pitch - a.pitch) * phi.sin();
        turn.bank += bank.abs();
        turn.counts += (a.yaw + b.yaw) * 0.5;
        turn.seconds += 1.;
    }
    fn end_turn(&mut self, book: &mut Book) {
        let mut turn = std::mem::take(&mut self.turn);
        if turn.sweep.abs() >= 30.
            && let Some(dt) = self.cadence.period()
        {
            turn.bank /= turn.seconds;
            turn.seconds *= dt;
            turn.counts *= dt;
            if book.turns.len() < 8192 {
                book.turns.push(turn);
            } else {
                book.overflow = true;
            }
            if let Some(range) = book.range {
                let s = book.stats.entry("ahrs-w5-rate").or_default();
                if s.ranges.len() < 8192 {
                    s.ranges.push(Range {
                        flight: range.flight,
                        position_source: None,
                        from_ms: turn.start,
                        to_ms: turn.end,
                    });
                }
                s.observe(1);
            }
        }
    }
    pub fn finish(mut self, book: &mut Book) {
        self.end_turn(book);
        let n = self.straight.n.min(self.coordinated.n);
        if n > 0 {
            let (a, b) = (self.straight.get(), self.coordinated.get());
            book.stat("ahrs-w3-bias").paired(
                (self.straight.n, self.coordinated.n),
                (a - b).abs() <= 5. && a.abs().max(b.abs()) <= 15.,
                format!("straight {a:.2}, coordinated {b:.2} counts"),
                "5 counts between means",
            );
        }
        if self.slip.n > 0 {
            let k = self.slip.get();
            book.add(
                "ahrs-w3-scale",
                self.slip.n,
                (k + 1.).abs() <= 0.15,
                format!("{k:.3} count/mg"),
                "±0.15 count/mg",
            );
        }
        self.end_vertical(book);
    }
    pub fn end_vertical(&mut self, book: &mut Book) {
        let n = self.climb.min(self.level);
        if n > 0 {
            let (a, b) = (self.longitudinal.get().sqrt(), self.normal.get().sqrt());
            book.stat("ahrs-w4-axis").paired(
                (self.climb, self.level),
                a <= 15. && b > 30.,
                format!("longitudinal RMS {a:.1}, ΔG RMS {b:.1} counts"),
                "15 counts RMS",
            );
        }
        self.climb = 0;
        self.level = 0;
        self.longitudinal = Mean::default();
        self.normal = Mean::default();
    }
}

fn fit(turns: &[Turn], body: bool) -> (f64, f64) {
    let x = |t: &Turn| if body { t.body } else { t.heading };
    let slope = turns.iter().map(|t| t.counts * x(t)).sum::<f64>()
        / turns.iter().map(|t| x(t).powi(2)).sum::<f64>();
    // Conservative scatter bound plus half a wire count per sample and
    // two rounded Euler endpoints. Do not gain confidence by repeating a bank.
    let bound = turns
        .iter()
        .map(|t| {
            let angle = x(t).abs();
            (t.counts / x(t) - slope).abs() + (0.5 * t.seconds + 0.012 * slope.abs()) / angle
        })
        .fold(0., f64::max);
    (slope, bound)
}
pub(crate) fn yaw(book: &mut Book) {
    let turns = &book.turns;
    if turns.is_empty() {
        return;
    }
    let (lo, hi) = turns
        .iter()
        .fold((90f64, 0f64), |(a, b), t| (a.min(t.bank), b.max(t.bank)));
    let n = book.stats.get("ahrs-w5-rate").map_or(0, |s| s.have);
    let id = "ahrs-w5-rate";
    if hi - lo < 5. || n < 2 {
        let s = book.stat(id);
        s.have = n.min(1);
        s.pending = Some("turns at two banks at least 5° apart".into());
        return;
    }
    let mut plausible = 0u32;
    let mut winner = None;
    let mut fits = Vec::new();
    for (label, body) in [("body", true), ("heading", false)] {
        let (slope, err) = fit(turns, body);
        fits.push(format!("{label} {slope:.3} ±{err:.3}"));
        for scale in [32., 32.768] {
            let distance = (slope - scale).abs();
            let compatible = turns.iter().all(|t| {
                let x = if body { t.body } else { t.heading };
                (t.counts - scale * x).abs()
                    <= 0.01 * scale * x.abs() + 0.5 * t.seconds + 0.012 * scale
            });
            if compatible {
                plausible = plausible.wrapping_add(1);
            }
            if distance + err <= scale * 0.01 {
                winner = Some((label, scale));
            }
        }
    }
    if let Some((label, scale)) = winner
        && plausible == 1
    {
        let display = if scale.fract() == 0. {
            format!("{scale:.1}")
        } else {
            scale.to_string()
        };
        book.add(
            id,
            0,
            label == "body" && scale == 32.,
            format!(
                "{label} rate, {display} counts per °/s ({})",
                fits.join(", ")
            ),
            "max turn residual plus wire quantization",
        );
    } else {
        // The turns are real evidence even if they do not resolve a model.
        book.stat(id).inconclusive = Some(format!("unique fit within 1% ({})", fits.join(", ")));
    }
}
