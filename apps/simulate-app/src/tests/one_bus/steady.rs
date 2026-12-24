//! Avionics made up for the tests, beside an aircraft that has systems: they ask nothing of
//! the servos and keep what they read at each of their steps, so that two flights can be
//! compared by them.

use sim_avionics_bay::{
    AvionicsMaker, InstalledAvionics, PanelKey, PowerOn, Readings, RoutePoint, ServoDemand, Tail,
};
use sim_core::{TICKS_PER_SECOND, TickSpan, VehicleState};

/// Fifty steps a second.
pub(crate) fn fifty_hz() -> TickSpan {
    TickSpan::from_ticks(TICKS_PER_SECOND / 50)
}

/// What the set knows, to compare two of them by.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kept {
    /// How many steps it has made.
    pub(crate) steps: u64,
    /// How the aircraft moved at its last step.
    last: Option<VehicleState>,
    /// Every place the aircraft was at when it stepped, folded into one number.
    places: u64,
}

/// One set of the avionics.
#[derive(Clone)]
pub(crate) struct Steady {
    period: TickSpan,
    pub(crate) kept: Kept,
}

/// Equips one aircraft, whatever livery it wears.
pub(crate) struct SteadyMaker {
    aircraft: String,
    period: TickSpan,
}

impl SteadyMaker {
    /// The maker of avionics for the aircraft `aircraft` that step every `period`.
    pub(crate) fn every(aircraft: &str, period: TickSpan) -> Self {
        Self {
            aircraft: aircraft.to_owned(),
            period,
        }
    }
}

impl AvionicsMaker for SteadyMaker {
    fn fits(&self, tail: &Tail<'_>) -> bool {
        tail.aircraft == self.aircraft
    }

    fn switch_on(&self, _tail: &Tail<'_>, _power: PowerOn) -> Box<dyn InstalledAvionics> {
        Box::new(Steady {
            period: self.period,
            kept: Kept {
                steps: 0,
                last: None,
                places: 0,
            },
        })
    }
}

impl Steady {
    /// The set behind the trait.
    pub(crate) fn of(avionics: &dyn InstalledAvionics) -> &Self {
        let any: &dyn std::any::Any = avionics;
        any.downcast_ref().unwrap()
    }
}

impl InstalledAvionics for Steady {
    fn period(&self) -> TickSpan {
        self.period
    }

    fn step(&mut self, readings: &Readings<'_>) -> ServoDemand {
        let motion = readings.standby.motion;
        let place = motion.position_ecef.to_array().map(f64::to_bits);
        let kept = &mut self.kept;
        kept.steps += 1;
        kept.places = place
            .iter()
            .fold(kept.places, |all, bits| all.rotate_left(7) ^ bits);
        kept.last = Some(motion);
        ServoDemand::default()
    }

    fn copy(&self) -> Box<dyn InstalledAvionics> {
        Box::new(self.clone())
    }

    fn route(&self) -> Vec<RoutePoint> {
        Vec::new()
    }

    fn offer_route(&mut self, _points: &[RoutePoint]) {}

    fn active_point(&self) -> Option<usize> {
        None
    }

    fn take_autopilot(&mut self) {}

    fn press(&mut self, _key: PanelKey) {}
}
