//! The made-up autopilot, fitted into one aircraft.

use sim_avionics_bay::{AvionicsMaker, InstalledAvionics, PanelControl, PanelLamp, PowerOn, Tail};

use crate::tests::two_axis::TwoAxisMaker;

/// Fits the sets of `maker` into the aircraft of one package, in any livery.
pub(super) struct Fitter {
    pub(super) maker: TwoAxisMaker,
    pub(super) aircraft: String,
}

impl AvionicsMaker for Fitter {
    fn fits(&self, tail: &Tail<'_>) -> bool {
        tail.aircraft == self.aircraft
    }

    fn controls(&self, tail: &Tail<'_>) -> Vec<PanelControl> {
        self.maker.controls(tail)
    }

    fn lamps(&self, tail: &Tail<'_>) -> Vec<PanelLamp> {
        self.maker.lamps(tail)
    }

    fn switch_on(&self, tail: &Tail<'_>, power: PowerOn) -> Box<dyn InstalledAvionics> {
        self.maker.switch_on(tail, power)
    }
}
