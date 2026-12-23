//! Undoing the wrap of the speeds along one ray.

use super::estimate::folded;

#[cfg(test)]
mod tests;

/// Longest silence the wind is trusted to carry across, metres. Over open
/// water outside the core a hurricane's wind changes by half of the wrap in
/// some 10 km, but across an eye it reverses.
const SILENCE_M: f64 = 3_000.0;
/// Share of each new gate in the running speed that the next one is unwrapped
/// against: an average over about a kilometre.
const NEWEST_SHARE: f64 = 0.15;
/// Fewest gates that other rays must share with a run to place it.
const LEAST_VOTES: u32 = 5;
/// Farthest from a whole number of wraps that a run's vote may fall.
const CLEAR_VOTE: f64 = 0.25;

/// What a ray's speeds are unwrapped by.
pub(super) struct Unwrapping {
    /// Fastest speed the pulses tell apart, m/s.
    pub(super) nyquist_m_s: f64,
    /// Length of one gate, metres.
    pub(super) gate_m: f64,
    /// Wind along the ray at the antenna, which the aircraft measures, m/s.
    pub(super) at_antenna_m_s: f64,
}

/// Gates in a row with no long silence among them, unwrapped against each
/// other.
struct Run {
    first: usize,
    /// Whether the run hangs together with the wind at the antenna.
    anchored: bool,
    running_m_s: f64,
    heard: usize,
}

impl Unwrapping {
    /// The true speeds behind `wrapped`, one a gate, or `None` where the wrap
    /// cannot be told. `others` are speeds that rays close by in place or time
    /// made of the same gate.
    ///
    /// Neighbouring gates differ by less than the wrap, so each is moved by
    /// whole wraps to lie next to the last ones, from the antenna outward.
    /// Past a long silence a run of gates stands on its own. All of it then
    /// moves by the number of wraps that the other rays vote for: one noisy
    /// gate must not carry a whole rain band away, and where the other rays
    /// differ the run is dropped.
    pub(super) fn unwrap(
        &self,
        wrapped: &[Option<f64>],
        others: impl Fn(usize) -> [Option<f64>; 2],
    ) -> Vec<Option<f64>> {
        let mut speeds = vec![None; wrapped.len()];
        let mut run = Run {
            first: 0,
            anchored: self.at_antenna_m_s.is_finite(),
            running_m_s: self.at_antenna_m_s,
            heard: 0,
        };
        for (gate, raw) in wrapped.iter().enumerate() {
            let Some(raw) = *raw else { continue };
            if (gate - run.heard) as f64 * self.gate_m > SILENCE_M || !run.running_m_s.is_finite() {
                self.settle(&run, gate, &mut speeds, &others);
                run = Run {
                    first: gate,
                    anchored: false,
                    running_m_s: raw,
                    heard: gate,
                };
            }
            let speed = run.running_m_s + folded(raw - run.running_m_s, self.nyquist_m_s);
            run.running_m_s += NEWEST_SHARE * (speed - run.running_m_s);
            run.heard = gate;
            if let Some(slot) = speeds.get_mut(gate) {
                *slot = Some(speed);
            }
        }
        self.settle(&run, wrapped.len(), &mut speeds, &others);
        speeds
    }

    /// Moves the run that ends before gate `end` to where the other rays
    /// place it, or drops it.
    fn settle(
        &self,
        run: &Run,
        end: usize,
        speeds: &mut [Option<f64>],
        others: impl Fn(usize) -> [Option<f64>; 2],
    ) {
        if run.anchored {
            return;
        }
        let Some(gates) = speeds.get_mut(run.first..end) else {
            return;
        };
        let wrap = 2.0 * self.nyquist_m_s;
        let (votes, sum) = gates
            .iter()
            .zip(run.first..)
            .filter_map(|(speed, gate)| Some((others(gate), (*speed)?)))
            .flat_map(|(others, speed)| {
                others
                    .into_iter()
                    .flatten()
                    .map(move |o| (o - speed) / wrap)
            })
            .fold((0u32, 0.0), |(n, sum), vote| {
                (n.wrapping_add(1), sum + vote)
            });
        let vote = sum / f64::from(votes.max(1));
        let clear = votes >= LEAST_VOTES && (vote - vote.round()).abs() <= CLEAR_VOTE;
        for speed in gates {
            *speed = speed
                .filter(|_| clear)
                .map(|speed| speed + vote.round() * wrap);
        }
    }
}
