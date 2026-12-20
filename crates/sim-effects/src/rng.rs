//! Deterministic serializable PRNG backed by `sim_spacetime::TrialRng` (zero OS entropy).

use serde::{Deserialize, Serialize};
use sim_spacetime::{TrialRng, TrialStreamKey};

/// Serializable, fork-identical deterministic pseudo-random stream for engagement effects.
///
/// Stores `(key, draws)` so snapshots and forks reconstruct the exact same future sequence
/// on both native and `wasm32-unknown-unknown` targets with zero OS entropy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectsRng {
    key: TrialStreamKey,
    draws: u64,
    #[serde(skip)]
    cached: Option<TrialRng>,
}

impl EffectsRng {
    /// Creates a new deterministic stream from a [`TrialStreamKey`].
    #[must_use]
    pub fn from_key(key: TrialStreamKey) -> Self {
        let cached = Some(TrialRng::from_key(key));
        Self {
            key,
            draws: 0,
            cached,
        }
    }

    /// Creates a new deterministic stream from `(run_seed, trial_index, stream_tag)`.
    #[must_use]
    pub fn from_seed(run_seed: u64, trial_index: u64, stream_tag: u64) -> Self {
        Self::from_key(TrialStreamKey::new(run_seed, trial_index, stream_tag))
    }

    /// Returns the stream key backing this generator.
    #[must_use]
    pub const fn key(&self) -> TrialStreamKey {
        self.key
    }

    /// Returns the total number of draws consumed so far.
    #[must_use]
    pub const fn draws(&self) -> u64 {
        self.draws
    }

    /// Draws the next uniform `f64` strictly in `[0.0, 1.0)`.
    pub fn next_f64_unit(&mut self) -> f64 {
        let rng = self.ensure_rng();
        let val = rng.next_f64_unit();
        self.draws = self.draws.wrapping_add(1);
        val
    }

    /// Draws the next uniform `u64`.
    pub fn next_u64(&mut self) -> u64 {
        let rng = self.ensure_rng();
        let val = rng.next_u64();
        self.draws = self.draws.wrapping_add(1);
        val
    }

    fn ensure_rng(&mut self) -> &mut TrialRng {
        self.cached.get_or_insert_with(|| {
            let mut rebuilt = TrialRng::from_key(self.key);
            let mut sink = 0_u64;
            for _ in 0..self.draws {
                sink ^= rebuilt.next_u64();
            }
            let _ = sink;
            rebuilt
        })
    }
}
