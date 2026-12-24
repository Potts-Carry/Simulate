//! Why the systems of an aircraft cannot be flown.

use sim_aircraft_systems::InstallationError;
use sim_core::BlockError;

use crate::error::AppSimError;

/// Why the systems of an aircraft cannot be flown.
#[derive(Debug, thiserror::Error)]
pub enum SystemsError {
    /// The maker could not build them, or what it handed over does not hold together.
    #[error("the installation cannot be flown")]
    Installation(#[from] InstallationError),
    /// The systems do not step on whole steps of the flight model.
    #[error(
        "the systems step every {systems_s} s, which is no whole number of the flight model's steps of {model_s} s"
    )]
    Period {
        /// The period of the systems, seconds.
        systems_s: f64,
        /// The step of the flight model, seconds.
        model_s: f64,
    },
    /// The systems read or set properties by name, and the aircraft flies no flight model
    /// that has them so.
    #[error("the aircraft flies no flight model whose properties are read and set by name")]
    NoModel,
    /// The flight model refused the properties wired, or a value held.
    #[error("the flight model refused what the systems read or hold")]
    Model(#[source] Box<BlockError>),
    /// Installed avionics asked for a value that cannot be: one that is not finite, or for
    /// a state one that is no place in its list.
    #[error("the avionics asked the aircraft for {name} with a value it cannot have")]
    Asked {
        /// The thing asked for, or the servo.
        name: String,
    },
    /// The systems told a value that is not finite, where only a number or nothing is told.
    #[error("the systems told the signal {name} as a value that is not finite")]
    Signal {
        /// The signal.
        name: String,
    },
}

impl SystemsError {
    /// The refusal of a flight of `aircraft` for this reason.
    pub(crate) fn refuses(self, aircraft: &str) -> AppSimError {
        AppSimError::Systems {
            aircraft: aircraft.to_owned(),
            fault: Box::new(self),
        }
    }
}

/// The refusal by the flight model `err`.
pub(super) fn model_refused(err: BlockError) -> SystemsError {
    SystemsError::Model(Box::new(err))
}
