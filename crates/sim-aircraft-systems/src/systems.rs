//! The systems of an aircraft: what they are given at a step and what follows from it.

use sim_avionics_bay::{Fault, ServoDemand, ServoReport};
use sim_core::{AntiIceControls, ControlInputs, IcingEffects, TickSpan};

use crate::{CockpitEffect, Positions};

/// The systems of the aircraft flown: everything between its cockpit and its flight
/// model.
///
/// A step depends on the systems and their input alone: no clock, no file and no chance
/// of their own. So a flight repeats with them, bit for bit.
pub trait InstalledSystems {
    /// The time between two steps. It does not change, and it is a whole number of the
    /// flight model's steps.
    fn period(&self) -> TickSpan;

    /// Called once, at the flight's first instant, before any step and before avionics
    /// are switched on: `input` is the flight model as it was set up and the air around
    /// it. After it the signals and the effects are those of an aircraft that has been
    /// in this state for a long time. No time passes.
    fn begin(&mut self, input: &SystemsInput<'_>, effects: &mut Effects);

    /// Goes on by one period, and states what follows from it for the flight model, the
    /// ice protection and the cockpit. `effects` comes empty: what a step does not state
    /// is not held.
    fn step(&mut self, input: &SystemsInput<'_>, effects: &mut Effects);

    /// The same systems, to come back to when the flight is taken back to this moment.
    /// They have to go on from there exactly as these do. It is made twice a second, so
    /// it is state alone: what does not change in a flight is shared, not copied.
    fn copy(&self) -> Box<dyn InstalledSystems>;

    /// What the systems tell by name, as the last step left it, in the order of
    /// [`Installation::signals`](crate::Installation::signals). `None` where there is
    /// nothing to tell: a sensor without power gives none, and never zero.
    ///
    /// The list has its full length from the moment the systems are built, before
    /// [`Self::begin`]: [`Installation::check`](crate::Installation::check) counts it then.
    /// Every value told is finite, and `None` stands for everything else. A value that is
    /// not finite is a fault of the systems, not something to show: the simulator refuses
    /// the installation, or the step, that tells one ([`not_finite`]).
    fn signals(&self) -> &[Option<f64>];

    /// What the servos tell installed avionics, as the last step left them. `None` in an
    /// aircraft whose systems have no servos for avionics to fly by.
    fn servos(&self) -> Option<ServoReport> {
        None
    }

    /// What an instructor can break, with what is broken now.
    fn faults(&self) -> Vec<Fault> {
        Vec::new()
    }

    /// Breaks or mends the fault called `id`; `false` when there is none of that name.
    /// The simulator calls it between two steps, at a stamped instant.
    fn switch_fault(&mut self, _id: &str, _active: bool) -> bool {
        false
    }
}

/// The place of the first value in `told` that is not finite, which
/// [`InstalledSystems::signals`] must never tell.
#[must_use]
pub fn not_finite(told: &[Option<f64>]) -> Option<usize> {
    told.iter()
        .position(|value| value.is_some_and(|value| !value.is_finite()))
}

/// What the systems are given at one step.
#[derive(Debug, Clone, Copy)]
pub struct SystemsInput<'a> {
    /// Where every control stands, with the crew's commands due by now carried out.
    pub positions: &'a Positions,
    /// The stick, the pedals and the thrust axis as the pilot holds them.
    pub pilot: ControlInputs,
    /// The properties named in [`ModelWiring::read`], in that order, as the flight
    /// model's last step left them.
    pub model: &'a [f64],
    /// The air the aircraft is in: the weather's, which the flight model is given too.
    /// It is the truth, for the systems' own physics. It is never passed on as a signal:
    /// a temperature that a display shows comes from a probe of the aircraft, with its
    /// heat, its lag and its failure.
    pub air: AirAround,
    /// The ice on the aircraft, as the simulator's icing model has it.
    pub ice: IcingEffects,
    /// What installed avionics ask of the aircraft.
    pub asked: Asked<'a>,
}

/// What installed avionics ask of the aircraft, as their last step left it.
///
/// It is a level and never an event: it stands from the avionics' step until their next,
/// and the systems see it at each of their own steps in between. The systems decide what
/// comes of it: a servo without power does nothing, whatever is asked of it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Asked<'a> {
    /// The value asked of each thing in [`Installation::takes`](crate::Installation::takes),
    /// in that order; `None` where nothing is asked. Every value is one the thing can
    /// have: the simulator refuses the step on any other. All `None` while no avionics are
    /// installed.
    pub values: &'a [Option<f64>],
    /// What the servos are to do; `None` while no avionics are installed.
    pub servos: Option<ServoDemand>,
}

impl Asked<'_> {
    /// What is asked of the thing at `place` in
    /// [`Installation::takes`](crate::Installation::takes).
    #[must_use]
    pub fn value(&self, place: usize) -> Option<f64> {
        self.values.get(place).copied().flatten()
    }
}

/// The air around the aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAround {
    /// Static temperature, kelvin.
    pub temperature_k: f64,
    /// Static pressure, pascals.
    pub pressure_pa: f64,
    /// Density, kg/m³.
    pub density_kg_m3: f64,
    /// Speed of the aircraft through the air, m/s.
    pub true_airspeed_m_s: f64,
}

/// What follows from a step: a whole statement, made anew at every step. The simulator
/// hands it over empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Effects {
    /// For each property named in [`ModelWiring::set`], in that order. `Some(v)`: `v` is
    /// written before every step of the flight model until the systems' next step.
    /// `None`: the property is the flight model's own until then.
    pub model: Vec<Option<f64>>,
    /// Which parts are kept free of ice until the systems' next step. In an aircraft
    /// with systems this alone reaches the icing model: heat that has lost its bus or
    /// its breaker is not there.
    pub protection: AntiIceControls,
    /// What the systems do in the cockpit.
    pub cockpit: Vec<CockpitEffect>,
}

impl Effects {
    /// An empty statement for systems that set the properties of `wiring`.
    #[must_use]
    pub fn for_wiring(wiring: &ModelWiring) -> Self {
        Self {
            model: vec![None; wiring.set.len()],
            protection: AntiIceControls::default(),
            cockpit: Vec::new(),
        }
    }

    /// Makes the statement empty again, for the next step: nothing held, nothing kept
    /// free of ice, nothing done in the cockpit.
    pub fn clear(&mut self) {
        self.model.fill(None);
        self.protection = AntiIceControls::default();
        self.cockpit.clear();
    }

    /// Holds the property at `place` in [`ModelWiring::set`] to `value`. `false`, and
    /// nothing held, when there is no such place.
    pub fn hold(&mut self, place: usize, value: f64) -> bool {
        match self.model.get_mut(place) {
            Some(held) => {
                *held = Some(value);
                true
            }
            None => false,
        }
    }
}

/// The properties of the flight model that an aircraft's systems read and set, by the
/// names its own model file gives them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelWiring {
    /// Read after each step of the flight model.
    pub read: Vec<String>,
    /// Set before each step of the flight model, after everything the simulator sets
    /// itself, in this order. A name stands once.
    pub set: Vec<String>,
}

impl ModelWiring {
    /// The place of the property called `name` among those read.
    #[must_use]
    pub fn reads(&self, name: &str) -> Option<usize> {
        self.read.iter().position(|read| read == name)
    }

    /// The place of the property called `name` among those set.
    #[must_use]
    pub fn sets(&self, name: &str) -> Option<usize> {
        self.set.iter().position(|set| set == name)
    }
}

#[cfg(test)]
mod tests;
