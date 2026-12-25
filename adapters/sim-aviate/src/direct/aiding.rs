//! What the simulated sensors give the flight controller, and how often.

use aviate_core::control::VehicleController;
use aviate_core::mixer::Mixer;
use aviate_core::state::StateValidFlags;
use aviate_xil_direct::{DirectSensorRates, DirectXilBoard};

use super::AviateDirectRunner;

/// Simulated pitot-static air-data cadence (`25 Hz`, `40,000 µs`), matching
/// the C172 air-data sensor suite.
const AIRSPEED_PERIOD_US: u64 = 40_000;

/// The rates of the sensors that `board` needs, with fixes only while it `hears` satellites.
pub(super) fn rates<C, M>(board: &DirectXilBoard<C, M>, hears: bool) -> DirectSensorRates
where
    C: VehicleController,
    M: Mixer,
{
    let pipeline = board.kernel().pipeline();
    let needs_pitot =
        pipeline.controller.flies_airspeed_target() || pipeline.estimator.has_air_aiding();
    let every = DirectSensorRates::default();
    DirectSensorRates {
        gnss_period_us: if hears {
            every.gnss_period_us
        } else {
            u64::MAX
        },
        airspeed_period_us: needs_pitot.then_some(AIRSPEED_PERIOD_US),
        ..every
    }
}

impl<C, M> AviateDirectRunner<C, M>
where
    C: VehicleController,
    M: Mixer,
{
    /// Whether the satellite receiver gives the flight controller fixes from now on. It has to
    /// be told of every change; a new runner and a reset one get them.
    pub fn hear_satellites(&mut self, hears: bool) {
        let rates = rates(&self.board, hears);
        self.board.set_sensor_rates(rates);
    }

    /// Whether the flight controller vouches for its position and its speed over the ground.
    /// Without fixes it does so for some seconds; its height and attitude outlast them.
    #[must_use]
    pub fn knows_place(&self) -> bool {
        let estimate = self.board.kernel().state.estimator.get_estimate();
        (estimate.valid_flags).contains(StateValidFlags::POSITION | StateValidFlags::VELOCITY)
    }
}
