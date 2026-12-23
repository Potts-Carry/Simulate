//! Typed, actionable errors and validation issues for ICAO flight planning.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Severity of a flight-plan validation issue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    /// Non-blocking informational notice.
    Info,
    /// Advisory warning that may still allow filing.
    Warning,
    /// Blocking validation failure that prevents filing or amending.
    Error,
}

/// Canonical field identifier for actionable UI and API error reporting.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationField {
    /// Item 7 Aircraft Identification.
    AircraftId,
    /// Item 8 Flight Rules (VFR/IFR).
    FlightRules,
    /// Item 8 Flight Type.
    FlightType,
    /// Item 9 Number of Aircraft.
    AircraftCount,
    /// Item 9 Aircraft Type.
    AircraftType,
    /// Item 9 Wake Turbulence Category.
    WakeTurbulence,
    /// Item 10a Com/Nav Equipment.
    Equipment10a,
    /// Item 10b Surveillance Equipment.
    Surveillance10b,
    /// Item 13 Departure Aerodrome/Point.
    Departure,
    /// Item 13 Departure Date & Time.
    DepartureTime,
    /// Item 15 Cruising Speed.
    CruisingSpeed,
    /// Item 15 Cruising Level.
    CruisingLevel,
    /// Item 15 Route of Flight.
    Route,
    /// Item 16 Destination Aerodrome/Point.
    Destination,
    /// Item 16 Total Estimated Elapsed Time.
    TotalEet,
    /// Item 16 Alternate Aerodrome 1.
    Alternate1,
    /// Item 16 Alternate Aerodrome 2.
    Alternate2,
    /// Item 18 Other Information as a whole, such as its total length.
    Field18,
    /// Item 18 `STS/` entry.
    Field18Sts,
    /// Item 18 `PBN/` entry.
    Field18Pbn,
    /// Item 18 `NAV/` entry.
    Field18Nav,
    /// Item 18 `COM/` entry.
    Field18Com,
    /// Item 18 `DAT/` entry.
    Field18Dat,
    /// Item 18 `SUR/` entry.
    Field18Sur,
    /// Item 18 `DEP/` entry.
    Field18Dep,
    /// Item 18 `DEST/` entry.
    Field18Dest,
    /// Item 18 `DOF/` entry.
    Field18Dof,
    /// Item 18 `REG/` entry.
    Field18Reg,
    /// Item 18 `EET/` entry.
    Field18Eet,
    /// Item 18 `SEL/` entry.
    Field18Sel,
    /// Item 18 `TYP/` entry.
    Field18Typ,
    /// Item 18 `CODE/` entry.
    Field18Code,
    /// Item 18 `DLE/` entry.
    Field18Dle,
    /// Item 18 `OPR/` entry.
    Field18Opr,
    /// Item 18 `ORGN/` entry.
    Field18Orgn,
    /// Item 18 `PER/` entry.
    Field18Per,
    /// Item 18 `ALTN/` entry.
    Field18Altn,
    /// Item 18 `RALT/` entry.
    Field18Ralt,
    /// Item 18 `TALT/` entry.
    Field18Talt,
    /// Item 18 `RIF/` entry.
    Field18Rif,
    /// Item 18 `RMK/` entry.
    Field18Rmk,
    /// Item 19 Fuel Endurance.
    FuelEndurance,
    /// Item 19 Persons on Board.
    PersonsOnBoard,
    /// Item 19 Aircraft Color & Marking.
    AircraftColor,
    /// Item 19 Supplemental Remarks (Flight Service only).
    SupplementalRemarks,
    /// Item 19 Survival Equipment / Dinghies.
    SurvivalEquipment,
    /// Pilot Contact Information (`pilotData`).
    PilotData,
    /// Pilot Full Name.
    PilotName,
    /// Pilot Phone Number.
    PilotPhone,
    /// Pilot/Aircraft Home Base.
    PilotHomeBase,
    /// Overdue close landing location description.
    ArrivalLocation,
    /// Authentication / Sign-in requirement.
    Authentication,
}

/// Human-readable, actionable validation diagnostic (audit criterion C-03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Field associated with the diagnostic.
    pub field: ValidationField,
    /// Severity level.
    pub severity: ValidationSeverity,
    /// Stable machine-readable diagnostic identifier.
    pub code: String,
    /// Plain-language actionable message suitable for pilot display.
    pub message: String,
}

impl ValidationIssue {
    /// Constructs a blocking error issue.
    #[must_use]
    pub fn error(
        field: ValidationField,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            field,
            severity: ValidationSeverity::Error,
            code: code.into(),
            message: message.into(),
        }
    }

    /// Constructs a non-blocking warning issue.
    #[must_use]
    pub fn warning(
        field: ValidationField,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            field,
            severity: ValidationSeverity::Warning,
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Authentication gate error when attempting restricted briefing/filing operations.
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum AuthGateError {
    /// No user is signed in.
    #[error("Sign in with a valid account before requesting a briefing or filing a flight plan.")]
    SignedOut,
    /// The session or credential has expired.
    #[error("Your session credential has expired. Sign in again to continue.")]
    CredentialExpired,
}

/// Error returned when removing a flight plan from a list or repository (audit F-03 / F-04).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RemoveError<E> {
    /// Outstanding plans (`PROPOSED`, `ACTIVE`, `OVERDUE`) cannot be removed.
    #[error("Cannot remove an active, proposed, or overdue flight plan from the list.")]
    ProtectedStatus,
    /// Underlying storage error.
    #[error("Storage failure while removing flight plan: {0}")]
    Storage(#[from] E),
}

/// Persistence error for local repositories.
#[derive(Debug, Error)]
pub enum StoreError {
    /// Invalid user or entity identifier.
    #[error("Invalid identifier: {0}")]
    InvalidIdentifier(String),
    /// Filesystem I/O failure.
    #[error("Storage I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization/deserialization failure.
    #[error("Storage serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

/// Top-level error returned by validation, lifecycle transitions, and filing operations.
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum FplError {
    /// Authentication gate rejected the operation.
    #[error("{0}")]
    Auth(#[from] AuthGateError),
    /// One or more validation issues prevented the action.
    #[error("{summary}")]
    Validation {
        /// Plain-language summary of blocking issues.
        summary: String,
        /// Full list of validation diagnostics.
        issues: Vec<ValidationIssue>,
    },
    /// Lifecycle transition was rejected by VFR/IFR state rules.
    #[error("{0}")]
    TransitionRefused(String),
    /// Entity was not found in repository or mock service.
    #[error("Flight plan or aircraft not found: {0}")]
    NotFound(String),
    /// Alert payload could not be parsed.
    #[error("Unrecognized flight-plan alert payload: {0}")]
    InvalidAlert(String),
    /// Exchange format (`.fpl`, `.gpx`, URL, route text) could not be parsed.
    #[error("Flight-plan exchange error: {0}")]
    Exchange(String),
}

impl FplError {
    /// Builds a validation error from blocking issues.
    #[must_use]
    pub fn from_issues(issues: Vec<ValidationIssue>) -> Self {
        let summary = issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
            .map(|issue| issue.message.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let summary = if summary.is_empty() {
            "Flight plan validation failed.".to_owned()
        } else {
            summary
        };
        Self::Validation { summary, issues }
    }
}
