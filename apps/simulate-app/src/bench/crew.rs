//! The checklists of the aircraft on the bench, and the automatic crew that runs one through
//! the controls of the cockpit alone.

use sim_aircraft_systems::Checklist;
use sim_cockpit_page::AutomaticCrew;
use sim_core::ControlInputs;

use super::{Bench, BenchError};

impl Bench {
    /// The checklists of the aircraft on the bench, in its order; none in an aircraft
    /// without systems.
    #[must_use]
    pub fn checklists(&self) -> &[Checklist] {
        self.flight
            .cockpit_flown()
            .map_or(&[], |flown| flown.lists.as_ref())
    }

    /// Has `crew` run its checklist while the aircraft flies on in frames of `frame_s` with
    /// `controls` held, until the crew is finished. It looks at the cockpit once in every
    /// frame, and what it does is carried out from the aircraft's next step on.
    ///
    /// The crew tells afterwards what became of the items; an item that could not be done is
    /// no error here. Without a positive `frame_s` no time goes by and nothing happens.
    ///
    /// # Errors
    ///
    /// Returns that the aircraft has no systems, or why the flight model stopped.
    pub fn run_checklist(
        &mut self,
        crew: &mut AutomaticCrew,
        frame_s: f64,
        controls: ControlInputs,
    ) -> Result<(), BenchError> {
        while frame_s > 0.0 && !crew.is_finished() {
            let Some(flown) = self.flight.cockpit_flown() else {
                return Err(BenchError::NoSystems {
                    id: self.aircraft().to_owned(),
                });
            };
            for action in crew.step(&flown.view, flown.now) {
                self.flight.work(action);
            }
            if !crew.is_finished() {
                self.fly(frame_s, frame_s, controls)?;
            }
        }
        Ok(())
    }
}
