//! Passive RF detection monitor running on the flight's radio clock.

use sim_core::{SimInstant, TICKS_PER_SECOND, TickSpan};
use sim_radar::RadarPlatform;
use sim_rf::{Antenna, EmitterTrack, Intercept, PassiveReceiver, PassiveSpec, RfError, RfScene};

use super::Flight;

#[cfg(test)]
mod tests;

/// Passive detector cadence, Hz.
const PASSIVE_RATE_HZ: u64 = 2;
const _: () = assert!(TICKS_PER_SECOND.is_multiple_of(PASSIVE_RATE_HZ));
const PASSIVE_PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND / PASSIVE_RATE_HZ);
/// Deterministic noise seed for the airborne passive receiver.
const PASSIVE_SEED: u64 = 0x5041_5353;

/// Airborne passive RF monitor that listens at [`PASSIVE_RATE_HZ`] and rewinds with the flight.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PassiveMonitor {
    receiver: PassiveReceiver,
    at: Option<SimInstant>,
}

impl PassiveMonitor {
    pub(super) fn new() -> Result<Self, RfError> {
        Ok(Self {
            receiver: PassiveReceiver::new(PassiveSpec::wideband(), PASSIVE_SEED)?,
            at: None,
        })
    }

    pub(super) fn advance(
        &mut self,
        platform: &RadarPlatform,
        scene: RfScene<'_>,
    ) -> Result<(), RfError> {
        let recent = self
            .at
            .filter(|last| *last <= platform.at)
            .is_some_and(|last| platform.at.duration_since(last) < PASSIVE_PERIOD);
        if recent {
            return Ok(());
        }
        self.receiver
            .listen(&Antenna::Aloft(platform.position), scene)?;
        self.at = Some(platform.at);
        Ok(())
    }

    pub(super) fn intercepts(&self) -> &[Intercept] {
        self.receiver.intercepts()
    }

    #[cfg_attr(not(test), allow(dead_code, reason = "used by passive monitor tests"))]
    pub(super) fn tracks(&self) -> &[EmitterTrack] {
        self.receiver.tracks()
    }
}

impl Flight {
    /// Intercepts measured during the latest passive RF listen cycle.
    #[must_use]
    pub fn passive_intercepts(&self) -> &[Intercept] {
        self.radio
            .passive
            .as_ref()
            .map_or(&[], PassiveMonitor::intercepts)
    }

    /// Rolling passive RF tracks with triangulated fixes where parallax suffices.
    #[cfg_attr(not(test), allow(dead_code, reason = "used by passive monitor tests"))]
    #[must_use]
    pub fn passive_tracks(&self) -> &[EmitterTrack] {
        self.radio
            .passive
            .as_ref()
            .map_or(&[], PassiveMonitor::tracks)
    }
}
