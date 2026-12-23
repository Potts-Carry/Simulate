//! The simulated time each drawn frame advances.

/// Longest frame the pace is estimated from, seconds; a longer one is a break, not a frame.
const LONGEST_FRAME_S: f64 = 0.1;
/// How far a frame may differ from the running frame time and still be timer noise, as a
/// fraction of it. A missed refresh doubles the frame and is shown as it is.
const NOISE_NORM: f64 = 0.45;
/// How much of a new frame time, and of the time still owed, each frame takes up.
const PACE_GAIN: f64 = 0.04;
/// Frames in a row that must differ before the display is taken to run at a new rate.
const NEW_RATE_FRAMES: u8 = 3;

/// Simulated time a frame advances, freed from the noise in when the frame began.
///
/// Frames reach the glass on even refreshes, but the instants they start at wander by
/// milliseconds with the work before them. Advancing the flight by the raw difference
/// moves a vehicle passing an observer at `55 m/s` a quarter of a metre too far in one
/// frame and too short in the next. This advances by the running frame time instead and
/// repays the difference slowly, so no time is gained or lost.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SteadyPace {
    frame_s: Option<f64>,
    owed_s: f64,
    odd_frames: u8,
}

impl SteadyPace {
    /// The time to advance for a frame that began `raw_s` after the last one.
    pub fn advance(&mut self, raw_s: f64) -> f64 {
        if !(raw_s > 0.0 && raw_s <= LONGEST_FRAME_S) {
            *self = Self::default();
            return raw_s;
        }
        let Some(frame_s) = self.frame_s else {
            self.frame_s = Some(raw_s);
            return raw_s;
        };
        if (raw_s - frame_s).abs() > NOISE_NORM * frame_s {
            self.odd_frames = self.odd_frames.saturating_add(1);
            if self.odd_frames >= NEW_RATE_FRAMES {
                self.frame_s = Some(raw_s);
                self.odd_frames = 0;
            }
            return raw_s;
        }
        self.odd_frames = 0;
        let frame_s = frame_s + PACE_GAIN * (raw_s - frame_s);
        self.frame_s = Some(frame_s);
        let wanted_s = self.owed_s + raw_s;
        let paid_s = frame_s + PACE_GAIN * (wanted_s - frame_s);
        self.owed_s = wanted_s - paid_s;
        paid_s
    }
}

#[cfg(test)]
mod tests {
    use super::SteadyPace;

    /// The spread of the times `advanced` (`s`).
    fn spread_s(advanced: &[f64]) -> f64 {
        let longest = advanced.iter().copied().fold(f64::MIN, f64::max);
        let shortest = advanced.iter().copied().fold(f64::MAX, f64::min);
        longest - shortest
    }

    #[test]
    fn timer_noise_is_not_flown_and_no_time_is_lost() {
        let raw: Vec<f64> = (0..1_200_u32)
            .map(|n| {
                let noise = f64::from(n.wrapping_mul(7_919) % 101) / 100.0 - 0.5;
                1.0 / 60.0 + 0.006 * noise
            })
            .collect();
        let mut pace = SteadyPace::default();
        let flown: Vec<f64> = raw.iter().map(|&s| pace.advance(s)).collect();
        let settled = flown.get(120..).unwrap_or_default();
        assert!(spread_s(&raw) > 0.005);
        assert!(spread_s(settled) < 0.001, "{}", spread_s(settled));
        let drift = raw.iter().sum::<f64>() - flown.iter().sum::<f64>();
        assert!(drift.abs() < 0.01, "{drift} s behind the clock");
    }

    #[test]
    fn a_missed_refresh_is_flown_whole_and_a_new_rate_is_adopted() {
        let mut pace = SteadyPace::default();
        for _ in 0..120 {
            let _settled = pace.advance(1.0 / 60.0);
        }
        assert!((pace.advance(1.0 / 30.0) - 1.0 / 30.0).abs() < 1.0e-12);
        assert!((pace.advance(1.0 / 60.0) - 1.0 / 60.0).abs() < 1.0e-3);
        let slow: f64 = (0..60).map(|_| pace.advance(1.0 / 30.0)).sum();
        assert!((slow - 2.0).abs() < 0.02, "{slow}");
        assert_eq!(pace.advance(2.5), 2.5, "a break is not smoothed");
    }
}
