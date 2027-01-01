//! Retain every complete fast epoch for diagnosis, with a separate unprobed vote.
use crate::catalog::{Book, Stat};

#[derive(Default)]
pub(super) struct Epochs {
    last: Option<(i64, u64)>,
    active: bool,
    pub(super) probing: bool,
    crossing: bool,
    all: Counts,
    quiet: Counts,
}
#[derive(Clone, Default)]
struct Counts {
    ms: u64,
    intervals: u64,
    gaps: u64,
    missing: u64,
    delay: u64,
    longest: u64,
    fallback: u64,
    twins: u64,
    probe_ms: u64,
    probe_missing: u64,
    probes: bool,
}
impl Counts {
    fn interval(&mut self, receipt: u64, delta: u64, probe: bool) {
        self.ms = self.ms.saturating_add(receipt);
        self.intervals = self.intervals.wrapping_add(1);
        let skipped = if delta.abs_diff(receipt) <= 3000 {
            self.delay = self.delay.max(receipt.saturating_sub(delta));
            self.longest = self.longest.max(delta);
            ((delta + 100) / 200).saturating_sub(1)
        } else {
            0
        };
        self.gaps = self.gaps.saturating_add(u64::from(skipped > 0));
        self.missing = self.missing.saturating_add(skipped);
        if probe {
            self.probe_ms = self.probe_ms.saturating_add(receipt);
            self.probe_missing = self.probe_missing.saturating_add(skipped);
        }
    }
    fn add(&mut self, s: &Self) {
        self.ms = self.ms.saturating_add(s.ms);
        self.intervals = self.intervals.saturating_add(s.intervals);
        self.gaps = self.gaps.saturating_add(s.gaps);
        self.missing = self.missing.saturating_add(s.missing);
        self.twins = self.twins.saturating_add(s.twins);
        self.fallback = self.fallback.saturating_add(s.fallback);
        self.delay = self.delay.max(s.delay);
        self.longest = self.longest.max(s.longest);
        self.probe_ms = self.probe_ms.saturating_add(s.probe_ms);
        self.probe_missing = self.probe_missing.saturating_add(s.probe_missing);
        self.probes |= s.probes;
    }
    fn measurement(&self) -> String {
        let rate = self.intervals as f64 * 1000. / self.ms as f64;
        let share = 100. * self.missing as f64 / (self.missing + self.intervals) as f64;
        let probes = if self.probes {
            format!(
                "yes ({} ms overlapping, {} missing)",
                self.probe_ms, self.probe_missing
            )
        } else {
            "no".into()
        };
        format!(
            "Measured {rate:.2} Hz, {} missing ({share:.1}%), longest UTC gap {} ms, {} fallbacks, probes {probes}",
            self.missing, self.longest, self.fallback
        )
    }
}
impl Epochs {
    pub fn marker(&mut self, label: &str) {
        match label {
            "PROBE_SWEEP_START" => {
                self.probing = true;
                self.all.probes = true;
            }
            "PROBE_SWEEP_END" | "PROBE_STOPPED" => self.probing = false,
            _ => return,
        }
        self.crossing = true;
    }
    pub fn twin(&mut self) {
        if !self.probing {
            self.quiet.twins = self.quiet.twins.wrapping_add(1);
        }
    }
    pub fn update(&mut self, ms: u64, times: &[i64], active: bool) {
        if !active && self.active {
            self.all.fallback = self.all.fallback.wrapping_add(1);
            if !self.probing && !self.crossing {
                self.quiet.fallback = self.quiet.fallback.wrapping_add(1);
            }
        }
        self.active = active;
        for &time in times {
            let overlap = self.probing || std::mem::take(&mut self.crossing);
            if let Some((last, received)) = self.last.replace((time, ms)) {
                let receipt = ms.saturating_sub(received);
                let delta = if time > last { time.abs_diff(last) } else { 0 };
                self.all.interval(receipt, delta, overlap);
                if !overlap {
                    self.quiet.interval(receipt, delta, false);
                }
            }
        }
    }
    pub fn finish(self, book: &mut Book) {
        if self.all.ms > 0 {
            book.stat("gps-5hz");
            book.gps.measured.add(&self.all);
            if self.quiet.twins > 0 && self.quiet.ms > book.gps.longest.ms {
                book.gps.longest = self.quiet;
            }
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct GpsTotals {
    measured: Counts,
    longest: Counts,
    combined: Counts,
}
impl GpsTotals {
    pub fn end_flight(&mut self) {
        self.combined.add(&std::mem::take(&mut self.longest));
    }
    pub fn measurement(&self) -> Option<String> {
        (self.measured.ms > 0).then(|| self.measured.measurement())
    }
    pub fn complete(&self, stat: &mut Stat) {
        if self.measured.ms == 0 {
            return;
        }
        let description = self.measured.measurement();
        let t = &self.combined;
        if t.ms == 0 {
            stat.values.push(description);
            return;
        }
        let rate = t.gaps as f64 * 3600000. / t.ms as f64;
        stat.have = t.ms / 1000;
        stat.record(0,rate<=5. && t.fallback==0,format!(
            "{rate:.2} gaps/h, {} missing epochs, {} twins, {} fallbacks, max excess receive delay {} ms outside probes. {description}",
            t.missing,t.twins,t.fallback,t.delay
        ),"200 ms UTC epochs");
    }
}
