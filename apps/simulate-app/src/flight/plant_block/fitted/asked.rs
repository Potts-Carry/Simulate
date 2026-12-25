//! What installed avionics ask of the systems of the aircraft flown.

use std::sync::Arc;

use sim_aircraft_systems::Asked;
use sim_avionics_bay::{AxisDemand, ServoDemand, ServoReport, Signal};

use super::{Fitted, PlantBlock, SystemsError};

/// What installed avionics asked at their last step. It stands until they ask again, and
/// goes back with the systems when a flight is taken back.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Asking {
    /// One for each thing the systems take.
    values: Vec<Option<f64>>,
    servos: Option<ServoDemand>,
}

impl Asking {
    /// Nothing asked of systems that take `takes`, as while no avionics are installed.
    pub(super) fn nothing(takes: &[Signal]) -> Self {
        Self {
            values: vec![None; takes.len()],
            servos: None,
        }
    }

    /// Whether avionics asked it: they do so at each of their steps while they are installed.
    pub(super) const fn by_avionics(&self) -> bool {
        self.servos.is_some()
    }

    /// The same, as the systems are given it.
    pub(super) fn given(&self) -> Asked<'_> {
        Asked {
            values: &self.values,
            servos: self.servos,
        }
    }
}

/// The servo that `asked` gives a figure that is not finite.
fn wrong_servo(asked: ServoDemand) -> Option<&'static str> {
    let wrong = |axis: Option<AxisDemand>| {
        axis.is_some_and(|axis| !(axis.attitude_deg.is_finite() && axis.share.is_finite()))
    };
    if wrong(asked.roll) {
        Some("the roll servo")
    } else if wrong(asked.pitch) {
        Some("the pitch servo")
    } else {
        None
    }
}

impl Fitted {
    /// Everything the systems take by name from installed avionics. It is the same for
    /// the whole flight.
    #[must_use]
    pub fn takes(&self) -> &Arc<[Signal]> {
        &self.takes
    }

    /// What the servos tell the avionics; nothing in an aircraft without servos for them.
    #[must_use]
    pub fn servo_report(&self) -> Option<ServoReport> {
        self.live.systems.servos()
    }

    /// The refusal of avionics that ask for a value that cannot be.
    pub(super) fn asked_wrong(&self) -> Option<SystemsError> {
        let asking = &self.live.asked;
        let mut asked = self.takes.iter().zip(&asking.values);
        let cannot_be =
            asked.find(|(taken, value)| value.is_some_and(|value| !taken.kind.can_be(value)));
        let name = match cannot_be {
            Some((taken, _)) => taken.name.clone(),
            None => wrong_servo(asking.servos?)?.to_owned(),
        };
        Some(SystemsError::Asked { name })
    }
}

impl PlantBlock {
    /// Gives the aircraft's systems what installed avionics ask from the systems' next
    /// step on: `values` in the order of [`Fitted::takes`], nothing past their end, and
    /// what the servos are to do, `None` when no avionics are installed. It stands until
    /// it is given anew. The avionics ask at the end of a step, so they have read by then
    /// what the systems told. `false`, and nothing given, in an aircraft without systems.
    pub fn ask_systems(&mut self, values: &[Option<f64>], servos: Option<ServoDemand>) -> bool {
        let Some(fitted) = self.fitted.as_mut() else {
            return false;
        };
        let asking = &mut fitted.live.asked;
        let mut given = values.iter().copied();
        for asked in &mut asking.values {
            *asked = given.next().flatten();
        }
        asking.servos = servos;
        fitted.live.unseen.avionics_read();
        true
    }
}
