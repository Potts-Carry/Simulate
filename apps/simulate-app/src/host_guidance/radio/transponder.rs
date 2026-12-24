//! The transponder's head in the stack.

use sim_core::analog::{TransponderHead, TransponderMode};
use sim_transponder::{Mode, Transponder, TransponderError};

use super::{COARSE_STEPS, Command, Ether};

#[cfg(test)]
mod tests;

/// Metres in the hundred feet that a transponder reports altitude by.
const HUNDRED_FEET_M: f64 = 30.48;
/// Degrees of a coarse step of the course knob.
const COARSE_COURSE: i16 = 10;

/// The transponder, and a button pressed since it was last read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Head {
    set: Transponder,
    ident_pressed: bool,
}

impl Head {
    pub(super) fn command(&mut self, command: Command) {
        match command {
            Command::Tune(steps) => {
                let digit = usize::from(steps.abs() < COARSE_STEPS);
                self.set.turn(digit, steps.signum());
            }
            Command::Course(deg) => {
                let digit = 2 + usize::from(deg.abs() < COARSE_COURSE);
                self.set.turn(digit, deg.signum());
            }
            Command::Vor => self.set.select_visual(),
            Command::Loc => self.set.mode = self.set.mode.next(),
            Command::Direct => self.ident_pressed = true,
            Command::Select | Command::Training => {}
        }
    }

    pub(super) fn read(
        &mut self,
        ether: &Ether<'_>,
        selected: bool,
    ) -> Result<TransponderHead, TransponderError> {
        let listener = &ether.listener;
        let at = listener.at;
        if std::mem::take(&mut self.ident_pressed) {
            self.set.identify(at);
        }
        self.set
            .listen(at, &listener.position, listener.geoid_m, ether.scene)?;
        let mode = match self.set.mode {
            Mode::Off => TransponderMode::Off,
            Mode::Standby => TransponderMode::Standby,
            Mode::On => TransponderMode::On,
            Mode::Altitude => TransponderMode::Altitude,
        };
        let reported = ether
            .pressure_altitude_m
            .filter(|_| self.set.mode == Mode::Altitude);
        Ok(TransponderHead {
            mode,
            selected,
            code: self.set.code(),
            flight_level: reported.map(|m| (m / HUNDRED_FEET_M).round() as i16),
            replying: self.set.replying(at),
            identifying: self.set.identifying(at),
        })
    }
}
