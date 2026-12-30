use crate::{catalog::Book, position::Fix};
use flightdeck_core::fusion::cabin_pressure::{
    Behaviour, Changes, Finding, LEAK_OBSERVATION_SECONDS, LEARNING_CLIMB_FT, check, learn, level,
};
use std::collections::VecDeque;

pub(crate) fn altitude(hpa: f64) -> f64 {
    145366.45 * (1. - (hpa / 1013.25).powf(0.190284))
}
#[derive(Clone, Copy)]
struct Sample {
    ms: u64,
    gps: f64,
    panel: f64,
    cabin: f64,
}
#[derive(Default)]
pub(crate) struct Pressure {
    pub panel: Option<(u64, f64)>,
    pub cabin: Option<(u64, f64)>,
    window: VecDeque<Sample>,
    mode: Behaviour,
    base: Option<Sample>,
    dial: Option<f64>,
    latest: Option<Sample>,
    ground: (u64, f64),
    fast: (u64, f64),
    elapsed_ms: u64,
    ground_at: Option<u64>,
    alarms: u64,
    vents: u64,
    last: Option<Finding>,
    findings: Vec<Finding>,
}
impl Pressure {
    pub fn setting(&mut self, ms: u64) {
        self.dial = self
            .latest
            .filter(|s| ms.saturating_sub(s.ms) <= 1500)
            .map(|s| s.panel - s.gps);
    }
    pub fn landing(&self, fix: Fix, book: &mut Book) {
        let id = "alt-baro-field";
        book.stat(id);
        let Some((_, pa)) = self.panel.filter(|(ms, _)| fix.ms.abs_diff(*ms) < 2000) else {
            return;
        };
        let Some(row) = book.reference("metar.json", fix.utc, |v| {
            fix.near(v, 3.) && v.get("qnh_hpa").is_some()
        }) else {
            return;
        };
        let (Some(qnh), Some(field)) = (
            row.get("qnh_hpa").and_then(|v| v.as_f64()),
            row.get("elevation_ft").and_then(|v| v.as_f64()),
        ) else {
            return;
        };
        if !(850.0..=1100.).contains(&qnh) {
            return;
        }
        let error = pa - altitude(qnh) - field;
        book.add(
            id,
            1,
            error.abs() <= 75.,
            format!("landing error {error:+.0} ft"),
            "75 ft",
        );
    }
    pub fn sample(&mut self, fix: Fix, air: bool, book: &mut Book) -> Option<()> {
        let ms = fix.ms;
        let (_, panel) = self.panel.filter(|(t, _)| ms.abs_diff(*t) <= 500)?;
        let (_, cabin) = self.cabin.filter(|(t, _)| ms.abs_diff(*t) <= 500)?;
        let gps = fix.ft?;
        let now = Sample {
            ms,
            panel,
            gps,
            cabin,
        };
        self.latest = Some(now);
        if !air {
            if fix.speed.is_some_and(|s| s <= 15.)
                && self.ground_at.is_none_or(|t| ms.saturating_sub(t) >= 1000)
            {
                self.ground_at = Some(ms);
                self.ground.0 = self.ground.0.wrapping_add(1);
                self.ground.1 += cabin - panel;
            }
            self.window.clear();
            self.base = None;
            return None;
        }
        if let Some(s) = self.window.back() {
            let delta = ms.saturating_sub(s.ms);
            if delta < 1000 {
                return None;
            }
            if delta > 2200 {
                self.window.clear();
                self.base = None;
                self.dial = None;
            } else {
                self.elapsed_ms = self.elapsed_ms.saturating_add(delta);
            }
        }
        if fix.speed.is_some_and(|s| s >= 80.) {
            self.fast.0 = self.fast.0.wrapping_add(1);
            self.fast.1 += cabin - panel;
        }
        self.window.push_back(now);
        while self
            .window
            .front()
            .is_some_and(|s| ms - s.ms > (LEAK_OBSERVATION_SECONDS * 1000.) as u64 + 2200)
        {
            self.window.pop_front();
        }
        if self.base.is_none_or(|s| gps < s.gps) {
            self.base = Some(now);
        }
        self.classify(now, fix, book);
        self.check_windows(now);
        Some(())
    }
    fn classify(&mut self, now: Sample, fix: Fix, book: &mut Book) {
        let (gps, cabin) = (now.gps, now.cabin);
        let Some(base) = self.base else {
            return;
        };
        if self.mode == Behaviour::Unknown && gps - base.gps >= LEARNING_CLIMB_FT {
            self.mode = learn(gps - base.gps, cabin - base.cabin);
            let id = "alt-cabin-behaviour";
            book.stat(id);
            if self.mode != Behaviour::Unknown {
                let value = format!(
                    "{:?}, cabin moved {:.1}%",
                    self.mode,
                    100. * (cabin - base.cabin) / (gps - base.gps)
                );
                book.add(
                    id,
                    1,
                    self.mode == Behaviour::Outside,
                    value.clone(),
                    "60–85% indeterminate",
                );
                if book
                    .reference("aircraft.json", fix.utc, |v| {
                        v.get("pressurized").and_then(|x| x.as_bool()) == Some(true)
                    })
                    .is_some()
                {
                    book.add(
                        "pressurized-cabin",
                        1,
                        self.mode == Behaviour::Pressurized,
                        value,
                        "60–85% indeterminate",
                    );
                }
            }
        }
    }
    fn check_windows(&mut self, now: Sample) {
        let mut finding = Finding::Clear;
        let mut stable = true;
        for s in self.window.iter().rev().skip(1) {
            let d = Changes {
                gps: now.gps - s.gps,
                panel: now.panel - s.panel,
                cabin: now.cabin - s.cabin,
                seconds: (now.ms - s.ms) as f64 / 1000.,
                drift: self.dial.map(|d| now.panel - now.gps - d),
            };
            stable &= level(d.panel, d.gps);
            match check(self.mode, d) {
                Finding::Clear => {}
                Finding::CabinLeak if !stable => {}
                Finding::OldSetting if d.seconds < 30. || !stable => {}
                Finding::Vent => finding = Finding::Vent,
                alert => {
                    finding = alert;
                    break;
                }
            }
        }
        if self.last != Some(finding) {
            match finding {
                Finding::Clear => {}
                Finding::Vent => self.vents = self.vents.wrapping_add(1),
                _ => {
                    self.alarms = self.alarms.wrapping_add(1);
                    if !self.findings.contains(&finding) {
                        self.findings.push(finding);
                    }
                }
            }
        }
        self.last = Some(finding);
    }
    pub fn finish(self, book: &mut Book) {
        if self.ground.0 > 0 && self.fast.0 > 0 {
            let a = self.ground.1 / self.ground.0 as f64;
            let b = self.fast.1 / self.fast.0 as f64;
            book.stat("alt-cabin-suction").paired(
                (self.ground.0, self.fast.0),
                (a - b).abs() <= 100.,
                format!("ground {a:+.0} ft, airborne ≥80 kt {b:+.0} ft"),
                "100 ft shift",
            );
        }
        if self.elapsed_ms > 0 {
            book.stat("alt-check-false-alarms");
            let total = &mut book.exposure;
            total.ms = total.ms.saturating_add(self.elapsed_ms);
            total.alarms = total.alarms.saturating_add(self.alarms);
            total.vents = total.vents.saturating_add(self.vents);
            for item in self.findings {
                if !total.findings.contains(&item) {
                    total.findings.push(item);
                }
            }
        }
    }
}

// Add only time already measured between adjacent eligible samples. Neither
// an alarm window nor elapsed time is ever inferred across missing data.
#[derive(Clone, Default)]
pub(crate) struct Exposure {
    ms: u64,
    alarms: u64,
    vents: u64,
    findings: Vec<Finding>,
}
impl Exposure {
    pub fn complete(&self, s: &mut crate::catalog::Stat) {
        if self.ms == 0 {
            return;
        }
        s.have = self.ms / 1000;
        s.record(
            0,
            self.alarms == 0,
            format!(
                "{} candidate alerts, {} vents over {:.3} h {:?}",
                self.alarms,
                self.vents,
                self.ms as f64 / 3600000.,
                self.findings
            ),
            "unconfirmed alerts require review",
        );
        s.conflicts = self.alarms;
    }
}
