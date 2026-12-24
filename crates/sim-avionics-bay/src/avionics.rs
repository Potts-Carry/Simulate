//! A set of avionics that has power.

use std::any::Any;

use sim_core::TickSpan;

use crate::{Fault, PanelKey, Readings, RoutePoint, ServoDemand, Signal};

/// Avionics switched on in the aircraft flown.
///
/// A step depends on the set and its readings alone, so a flight repeats with them, bit for
/// bit. The panel of the same maker knows the type behind the trait and takes it from
/// [`Any`].
pub trait InstalledAvionics: Any {
    /// The time between two steps. It does not change.
    fn period(&self) -> TickSpan;

    /// Goes on by one [`period`](Self::period) with what the sensors give at its end, and
    /// says what the servos are to do until the next step. In an aircraft with systems the
    /// demand goes to them: they own the clutches and the power, and give the
    /// [`ServoReport`](crate::ServoReport).
    fn step(&mut self, readings: &Readings<'_>) -> ServoDemand;

    /// The same set, to come back to when the flight is taken back to this moment. It has to
    /// go on from there exactly as this one does.
    fn copy(&self) -> Box<dyn InstalledAvionics>;

    /// The power goes. The maker keeps what the set is to remember. A copy that a flight was
    /// not taken back to is dropped without this, and so is the set itself when a copy of it
    /// goes on in its place. A flight can come back to a copy of a set whose power has gone;
    /// that one is switched off in its turn.
    fn switch_off(&mut self) {}

    /// The points of the route in use, the first flown first. The rest of the simulator
    /// follows every change of it.
    fn route(&self) -> Vec<RoutePoint>;

    /// The route through `points` is offered from outside, in place of one offered before.
    /// The set may take it into use at once, or ask its crew first; until then
    /// [`route`](Self::route) stays as it is. Without points nothing is offered any more.
    fn offer_route(&mut self, points: &[RoutePoint]);

    /// The point of the route in use the set flies to, counted from zero.
    fn active_point(&self) -> Option<usize>;

    /// Flies on with the set's own autopilot, along the route in use if there is one. Until
    /// now another autopilot was flying.
    fn take_autopilot(&mut self);

    /// Does what a key of the keyboard stands for on the set.
    fn press(&mut self, key: PanelKey);

    /// What the set asks of its aircraft by name since its last step, in the order of
    /// [`PowerOn::takes`](crate::PowerOn::takes); `None` asks for nothing, and so does a
    /// place past the end of the list. It is read after every step, and stands until the
    /// next: what is to go on being asked is answered again. The aircraft decides what
    /// comes of it, and the hand of the crew on a control goes first.
    ///
    /// A value has to be finite, and for a state a place in its list. The simulator
    /// refuses the aircraft's step on one that is not.
    fn asks(&self) -> &[Option<f64>] {
        &[]
    }

    /// The things the set asks for of those its aircraft takes by name, each as the set
    /// gives it. As with [`wanted_signals`](Self::wanted_signals), nothing in a flight
    /// depends on the answer: it is there to ask which of them the aircraft does not take
    /// and why ([`Asks::untaken`](crate::Asks::untaken)).
    fn wanted_takes(&self) -> Vec<Signal> {
        Vec::new()
    }

    /// The signals the set reads of those its aircraft tells by name
    /// ([`Readings::signals`]), each as the set wants it told. Nothing in a flight depends
    /// on the answer: it is there to ask which of them the aircraft does not tell and why
    /// ([`Wanted::untold`](crate::Wanted::untold)); those read as nothing for the whole
    /// flight.
    fn wanted_signals(&self) -> Vec<Signal> {
        Vec::new()
    }

    /// What an instructor can break, with what is broken now.
    fn faults(&self) -> Vec<Fault> {
        Vec::new()
    }

    /// Breaks or mends the fault called `id`; `false` when the set has none of that name.
    fn switch_fault(&mut self, _id: &str, _active: bool) -> bool {
        false
    }
}
