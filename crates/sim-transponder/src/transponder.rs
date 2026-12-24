//! The set in the aircraft.

use std::collections::BTreeMap;

use sim_geo::{Geodetic, geodetic_to_ecef};
use sim_rf::{Antenna, RfScene};
use sim_spacetime::SimInstant;

use crate::TransponderError;
use crate::fade::{HOPELESS_DB, draw_db};
use crate::radar::{INTERROGATION, MAST_M, radars};

#[cfg(test)]
mod tests;

/// Code of a flight under visual rules that nobody has given another.
const VISUAL: [u8; 4] = [1, 2, 0, 0];
/// Seconds that the identification pulse goes along with the replies: 18, as the pilot's
/// guide of the KT 76C gives it.
const IDENT_S: f64 = 18.0;
/// Seconds that the reply lamp glows on after a beam has gone by. Assumed.
const LAMP_S: f64 = 0.4;
/// Fixes the fades, so every run of a flight repeats them.
const SEED: u64 = 0x5850_4452;

/// What the function switch stands at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// Without power.
    Off,
    /// Warm, and silent.
    Standby,
    /// Answers with the code alone (mode A).
    On,
    /// Answers with the code and the pressure altitude (modes A and C).
    #[default]
    Altitude,
}

impl Mode {
    /// The next position of the switch, and the first after the last.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Standby,
            Self::Standby => Self::On,
            Self::On => Self::Altitude,
            Self::Altitude => Self::Off,
        }
    }

    /// Whether the set answers a radar.
    #[must_use]
    pub const fn answers(self) -> bool {
        matches!(self, Self::On | Self::Altitude)
    }
}

/// A transponder of modes A and C, with the settings its pilot has made.
#[derive(Debug, Clone, PartialEq)]
pub struct Transponder {
    /// Position of the function switch.
    pub mode: Mode,
    code: [u8; 4],
    identified: Option<SimInstant>,
    replied: Option<SimInstant>,
    /// By radar, the turn its beam last swept over the aircraft in.
    swept: BTreeMap<[u8; 4], i64>,
}

impl Default for Transponder {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            code: VISUAL,
            identified: None,
            replied: None,
            swept: BTreeMap::new(),
        }
    }
}

/// Whether less than `seconds` have gone by since `then`.
fn lately(then: Option<SimInstant>, at: SimInstant, seconds: f64) -> bool {
    then.is_some_and(|then| then <= at && at.duration_since(then).as_seconds() < seconds)
}

impl Transponder {
    /// The code it answers with: four digits from 0 to 7.
    #[must_use]
    pub const fn code(&self) -> [u8; 4] {
        self.code
    }

    /// Turns the knob of `digit`, the first being 0, by `steps`.
    pub fn turn(&mut self, digit: usize, steps: i16) {
        if let Some(digit) = self.code.get_mut(digit) {
            *digit = (i16::from(*digit) + steps.rem_euclid(8)).rem_euclid(8) as u8;
        }
    }

    /// Sets the code for flight under visual rules.
    pub fn select_visual(&mut self) {
        self.code = VISUAL;
    }

    /// Presses the button that makes the controller's screen point the aircraft out.
    pub fn identify(&mut self, at: SimInstant) {
        if self.mode.answers() {
            self.identified = Some(at);
        }
    }

    /// Whether the identification pulse goes along with the replies at `at`.
    #[must_use]
    pub fn identifying(&self, at: SimInstant) -> bool {
        self.mode.answers() && lately(self.identified, at, IDENT_S)
    }

    /// Whether the reply lamp is lit at `at`.
    #[must_use]
    pub fn replying(&self, at: SimInstant) -> bool {
        self.mode.answers() && lately(self.replied, at, LAMP_S)
    }

    /// Answers every radar whose beam has swept over `position` since the last call. Mean sea
    /// level lies `geoid_m` over the ellipsoid there.
    pub fn listen(
        &mut self,
        at: SimInstant,
        position: &Geodetic,
        geoid_m: f64,
        scene: RfScene<'_>,
    ) -> Result<(), TransponderError> {
        // Radars are charted above the sea, so the aircraft joins them there.
        let msl = Geodetic {
            height_m: position.height_m - geoid_m,
            ..*position
        };
        let place = geodetic_to_ecef(&msl);
        for (number, radar) in (0..).zip(radars()) {
            let Some(look) = radar.look(place, msl.height_m, at) else {
                self.swept.remove(&radar.ident);
                continue;
            };
            let before = self.swept.insert(radar.ident, look.turn);
            let passed = before.is_some_and(|turn| turn < look.turn);
            if !passed || !self.mode.answers() {
                continue;
            }
            let mast = Antenna::Mast {
                foot: Geodetic {
                    height_m: radar.foot.height_m + geoid_m,
                    ..radar.foot
                },
                height_m: MAST_M,
            };
            let short_db = look.gain_db + draw_db(SEED, number, look.turn);
            let margin_db = INTERROGATION
                .margin_db(
                    scene,
                    &mast,
                    &Antenna::Aloft(*position),
                    HOPELESS_DB + look.gain_db,
                )
                .map_err(|source| TransponderError::Radar {
                    ident: radar.name(),
                    source,
                })?;
            if margin_db + short_db >= 0.0 {
                self.replied = Some(at);
            }
        }
        Ok(())
    }
}
