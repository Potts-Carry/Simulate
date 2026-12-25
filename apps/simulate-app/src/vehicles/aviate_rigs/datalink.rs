//! The radio between the X500 and the operator who launched it.

use sim_geo::Geodetic;
use sim_rf::{Antenna, GateNoise, LinkBudget, RfError, RfScene};

#[cfg(test)]
mod tests;

/// The Holybro SiK telemetry radio: 100 mW on 915 MHz, and -105 dBm at 64 kbit/s. At
/// 2 kbit/s it hears 16 dB more, but that is too slow for sticks and telemetry. A whip
/// antenna at each end is taken to add 2 dB, and a signal to need 10 dB over what else is in
/// its channel.
const BUDGET: LinkBudget = LinkBudget {
    frequency_hz: LOWEST_HZ,
    radiated_dbm: 20.0 + 2.0,
    weakest_dbm: -105.0 - 2.0,
    bandwidth_hz: 100.0e3,
    lead_db: 10.0,
};
/// The radio hops over 50 channels from 915 to 928 MHz, its makers' setting for the Americas,
/// so a transmitter on one of them spoils few exchanges and only one as wide as the band
/// spoils them all. From memory.
const LOWEST_HZ: f64 = 915.0e6;
const CHANNELS: f64 = 50.0;
const CHANNEL_HZ: f64 = 13.0e6 / CHANNELS;
/// Height of the operator's antenna over the ground at the place of launch, metres. Assumed.
const OPERATOR_M: f64 = 2.0;
/// Spread of the whips' gain as the drone leans and turns, dB. Assumed.
const SPREAD_DB: f64 = 3.0;
/// Links this far from closing are not worth a look at the terrain, dB.
const HOPELESS_DB: f64 = 20.0;
/// Steps of the plant from one exchange over the radio to the next: 10 in a second.
const EXCHANGE_STEPS: u32 = 40;
/// Exchanges that have to fail in a row before either end gives the other up.
const PATIENCE: u32 = 10;
/// Fixes the fades, so every run of a flight repeats them.
const SEED: u64 = 0x5349_4B52;

/// State of the radio link, which goes back with the flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Datalink {
    /// Where the operator stands.
    operator: Geodetic,
    steps: u32,
    exchanges: u64,
    missed: u32,
}

impl Datalink {
    /// A link that has just been set up, by an operator at `operator`.
    pub(super) const fn new(operator: Geodetic) -> Self {
        Self {
            operator,
            steps: 0,
            exchanges: 0,
            missed: 0,
        }
    }

    /// Whether the drone still takes orders, and the operator still hears from it.
    pub(super) const fn up(&self) -> bool {
        self.missed < PATIENCE
    }

    /// Lets one step of the plant go by with the drone at `drone`.
    pub(super) fn step(&mut self, drone: &Geodetic, scene: RfScene<'_>) -> Result<(), RfError> {
        self.steps = self.steps.wrapping_add(1);
        if !self.steps.is_multiple_of(EXCHANGE_STEPS) {
            return Ok(());
        }
        self.exchanges = self.exchanges.wrapping_add(1);
        let operator = Antenna::Mast {
            foot: self.operator,
            height_m: OPERATOR_M,
        };
        let chance = GateNoise::of_radial(SEED, u128::from(self.exchanges));
        let channel = (CHANNELS * chance.uniform(1)).floor();
        let budget = LinkBudget {
            frequency_hz: LOWEST_HZ + (channel + 0.5) * CHANNEL_HZ,
            ..BUDGET
        };
        let drone = Antenna::Aloft(*drone);
        let margin_db = budget.exchange_margin_db(scene, &operator, &drone, HOPELESS_DB)?;
        let fade = chance.gaussian(0);
        self.missed = if margin_db + SPREAD_DB * fade >= 0.0 {
            0
        } else {
            self.missed.saturating_add(1)
        };
        Ok(())
    }
}
