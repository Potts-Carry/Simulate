//! Deterministic FAA AIM 2-1-8 Pilot-Controlled Lighting (PCL) state machine
//! driven strictly by [`SimInstant`] (never wall clock).

use sim_spacetime::{SimInstant, TickSpan};

/// Maximum window for counting consecutive PTT clicks (5 seconds, FAA AIM 2-1-8).
pub const PCL_CLICK_WINDOW_S: f64 = 5.0;
/// Active duration before PCL lights extinguish automatically (15 minutes, FAA AIM 2-1-8).
pub const PCL_ACTIVE_DURATION_S: u64 = 900;

/// Active Pilot-Controlled Lighting step commanded via COM mic clicks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PclLevel {
    /// 3 clicks within 5 s: Low intensity (Step 1; REIL off).
    Low,
    /// 5 clicks within 5 s: Medium intensity (Step 3; REIL on).
    Medium,
    /// 7 clicks within 5 s: High intensity (Step 5; REIL & sequenced flashers high).
    High,
}

impl PclLevel {
    /// Short uppercase status label for cockpit and Flight Hub readouts.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MED",
            Self::High => "HIGH",
        }
    }
}

/// Result of pressing COM PTT for Pilot-Controlled Lighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PclKeyOutcome {
    /// Active airport publishes no PCL trigger frequency.
    IgnoredNoPcl,
    /// COM1 active frequency does not match the airport's PCL frequency.
    IgnoredWrongFrequency,
    /// Mic click recorded inside the 5-second window; fewer than 3 clicks so far.
    Counted {
        /// Total valid clicks inside the current 5-second window (`1` or `2`).
        clicks: u8,
    },
    /// Valid 3 / 5 / 7 click sequence activated or changed PCL intensity and reset the 15 min timer.
    Activated {
        /// Newly commanded PCL intensity level.
        level: PclLevel,
        /// Click count inside the 5-second window that triggered activation (`3`, `5`, or `7`).
        clicks: u8,
    },
}

/// Deterministic FAA AIM 2-1-8 / L-854 Pilot-Controlled Lighting controller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PclController {
    click_times: Vec<SimInstant>,
    active_level: Option<PclLevel>,
    expires_at: Option<SimInstant>,
    active_freq_khz: Option<u32>,
}

impl PclController {
    /// Creates an idle PCL controller with no active lighting.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            click_times: Vec::new(),
            active_level: None,
            expires_at: None,
            active_freq_khz: None,
        }
    }

    /// Resets click history and active lighting (e.g. when switching airports).
    pub fn reset(&mut self) {
        self.click_times.clear();
        self.active_level = None;
        self.expires_at = None;
        self.active_freq_khz = None;
    }

    /// Advances expiration state to `now`, pruning stale clicks (> 5 s) and
    /// extinguishing lighting once the 15-minute timer elapses.
    pub fn tick(&mut self, now: SimInstant) {
        self.prune_clicks(now);
        if self.expires_at.is_some_and(|exp| now >= exp) {
            self.active_level = None;
            self.expires_at = None;
            self.active_freq_khz = None;
        }
    }

    /// Processes a single COM1 PTT mic click at `now` on `com_khz` against
    /// the active airport's `airport_pcl_khz`.
    pub fn key_mic(
        &mut self,
        now: SimInstant,
        com_khz: u32,
        airport_pcl_khz: Option<u32>,
    ) -> PclKeyOutcome {
        self.tick(now);
        let Some(target_khz) = airport_pcl_khz else {
            return PclKeyOutcome::IgnoredNoPcl;
        };
        if com_khz != target_khz {
            return PclKeyOutcome::IgnoredWrongFrequency;
        }
        if self.active_freq_khz != Some(target_khz) {
            self.click_times.clear();
            self.active_freq_khz = Some(target_khz);
        }
        self.click_times.push(now);
        let clicks = u8::try_from(self.click_times.len()).unwrap_or(7);
        let level = match clicks {
            3..=4 => Some(PclLevel::Low),
            5..=6 => Some(PclLevel::Medium),
            7.. => Some(PclLevel::High),
            _ => None,
        };
        if let Some(level) = level {
            self.active_level = Some(level);
            self.expires_at = Some(now.advanced(TickSpan::from_seconds_and_subsec_ticks(
                PCL_ACTIVE_DURATION_S,
                0,
            )));
            if clicks >= 7 {
                self.click_times.clear();
            }
            PclKeyOutcome::Activated { level, clicks }
        } else {
            PclKeyOutcome::Counted { clicks }
        }
    }

    /// Currently active PCL level at `now`, or `None` if off / expired.
    #[must_use]
    pub fn active_level(&self, now: SimInstant) -> Option<PclLevel> {
        let exp = self.expires_at?;
        if now >= exp { None } else { self.active_level }
    }

    /// Remaining active duration in seconds at `now` (`0.0` when inactive).
    #[must_use]
    pub fn remaining_s(&self, now: SimInstant) -> f64 {
        let Some(exp) = self.expires_at else {
            return 0.0;
        };
        if now >= exp {
            0.0
        } else {
            exp.duration_since(now).as_seconds().max(0.0)
        }
    }

    /// Number of mic clicks currently inside the 5-second window at `now`.
    #[must_use]
    pub fn pending_clicks(&self, now: SimInstant) -> u8 {
        let count = self
            .click_times
            .iter()
            .filter(|&&t| now >= t && now.duration_since(t).as_seconds() <= PCL_CLICK_WINDOW_S)
            .count();
        u8::try_from(count).unwrap_or(u8::MAX)
    }

    fn prune_clicks(&mut self, now: SimInstant) {
        self.click_times
            .retain(|&t| now >= t && now.duration_since(t).as_seconds() <= PCL_CLICK_WINDOW_S);
    }
}
