//! The satellite receiver of the X500.

use glam::DVec3;
use sim_core::{SimInstant, TickSpan};
use sim_geo::Geodetic;
use sim_gnss::Receiver;
use sim_rf::{RfError, RfScene};

use super::X500_PERIOD;

/// Steps of the plant from one look at the sky to the next: 5 in a second.
const LOOK_STEPS: u64 = 80;

/// The receiver, which goes back with the flight.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Satellites {
    receiver: Receiver,
    steps: u64,
}

impl Satellites {
    /// Lets one step of the plant go by with the drone at `drone` and its antenna facing `up`,
    /// and tells whether the receiver has a fix once it has looked anew.
    pub(super) fn step(
        &mut self,
        drone: &Geodetic,
        up: DVec3,
        scene: RfScene<'_>,
    ) -> Result<Option<bool>, RfError> {
        let look = self.steps.is_multiple_of(LOOK_STEPS);
        let since = X500_PERIOD.ticks_u128().saturating_mul(self.steps.into());
        self.steps = self.steps.wrapping_add(1);
        if !look {
            return Ok(None);
        }
        let at = SimInstant::START.advanced(TickSpan::from_ticks_u128(since));
        self.receiver.advance(at, drone, up, scene)?;
        Ok(Some(self.fixed()))
    }

    /// Whether the receiver has a fix.
    pub(super) fn fixed(&self) -> bool {
        self.receiver.solution().is_some()
    }
}
