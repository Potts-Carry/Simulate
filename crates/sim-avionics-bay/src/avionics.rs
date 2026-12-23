//! A set of avionics that has power.

use std::any::Any;

use sim_core::TickSpan;

use crate::{Fault, PanelKey, Readings, RoutePoint, ServoDemand};

/// Avionics switched on in the aircraft flown.
///
/// A step depends on the set and its readings alone, so a flight repeats with them, bit for
/// bit. The panel of the same maker knows the type behind the trait and takes it from
/// [`Any`].
pub trait InstalledAvionics: Any {
    /// The time between two steps. It does not change.
    fn period(&self) -> TickSpan;

    /// Goes on by one [`period`](Self::period) with what the sensors give at its end, and
    /// says what the servos are to do until the next step.
    fn step(&mut self, readings: &Readings<'_>) -> ServoDemand;

    /// The same set, to come back to when the flight is taken back to this moment. It has to
    /// go on from there exactly as this one does.
    fn copy(&self) -> Box<dyn InstalledAvionics>;

    /// The power goes. The maker keeps what the set is to remember. A copy that a flight was
    /// not taken back to is dropped without this.
    fn switch_off(&mut self) {}

    /// The points of the route entered in the set, the first flown first.
    fn route(&self) -> Vec<RoutePoint>;

    /// Enters `points` in place of the route it has.
    fn set_route(&mut self, points: &[RoutePoint]);

    /// The point of the route the set flies to, counted from zero.
    fn active_point(&self) -> Option<usize>;

    /// Flies the route with the set's own autopilot, which another one was flying until now.
    fn take_autopilot(&mut self);

    /// Does what a key of the keyboard stands for on the set.
    fn press(&mut self, key: PanelKey);

    /// What an instructor can break, with what is broken now.
    fn faults(&self) -> Vec<Fault> {
        Vec::new()
    }

    /// Breaks or mends the fault called `id`; `false` when the set has none of that name.
    fn switch_fault(&mut self, _id: &str, _active: bool) -> bool {
        false
    }
}
