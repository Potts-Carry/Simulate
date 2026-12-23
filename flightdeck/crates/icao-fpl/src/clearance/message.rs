//! The departure clearance itself, as issued by ATC.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::clearance::ClearanceValueError;
use crate::plan::time_util::unix_to_civil;

/// Mode 3/A transponder code: four octal digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SquawkCode(String);

impl SquawkCode {
    /// Validates a transponder code.
    ///
    /// # Errors
    ///
    /// Returns [`ClearanceValueError::Squawk`] unless `raw` is exactly four digits from 0 to 7.
    pub fn new(raw: &str) -> Result<Self, ClearanceValueError> {
        if raw.len() == 4 && raw.bytes().all(|b| matches!(b, b'0'..=b'7')) {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ClearanceValueError::Squawk(raw.to_owned()))
        }
    }

    /// The four digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SquawkCode {
    type Error = ClearanceValueError;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        Self::new(&raw)
    }
}

impl From<SquawkCode> for String {
    fn from(code: SquawkCode) -> Self {
        code.0
    }
}

/// Air-band frequency in whole kilohertz, so no channel is ever rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct FrequencyKhz(u32);

impl FrequencyKhz {
    /// Validates a frequency in kHz.
    ///
    /// # Errors
    ///
    /// Returns [`ClearanceValueError::Frequency`] outside the VHF and UHF air bands.
    pub const fn new(khz: u32) -> Result<Self, ClearanceValueError> {
        if matches!(khz, 118_000..=136_992 | 225_000..=399_975) {
            Ok(Self(khz))
        } else {
            Err(ClearanceValueError::Frequency(khz))
        }
    }

    /// The frequency in kHz.
    #[must_use]
    pub const fn khz(self) -> u32 {
        self.0
    }
}

impl fmt::Display for FrequencyKhz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03}", self.0 / 1000, self.0 % 1000)
    }
}

impl TryFrom<u32> for FrequencyKhz {
    type Error = ClearanceValueError;

    fn try_from(khz: u32) -> Result<Self, Self::Error> {
        Self::new(khz)
    }
}

impl From<FrequencyKhz> for u32 {
    fn from(frequency: FrequencyKhz) -> Self {
        frequency.0
    }
}

/// How far the clearance reaches. An airport and a three-letter fix cannot be told apart by their
/// identifiers, and only an airport may replace the plan's destination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearanceLimit {
    /// Cleared to an airport, normally the filed destination.
    Airport {
        /// Airport identifier.
        ident: String,
    },
    /// Cleared only as far as a fix; expect further clearance.
    Fix {
        /// Fix identifier.
        ident: String,
    },
}

impl ClearanceLimit {
    /// Identifier of the limit.
    #[must_use]
    pub fn ident(&self) -> &str {
        match self {
            Self::Airport { ident } | Self::Fix { ident } => ident,
        }
    }
}

/// Route granted by the clearance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearedRoute {
    /// "As filed", after the departure procedure if one is assigned.
    AsFiled,
    /// Full route clearance.
    FullRoute {
        /// Item 15 route text as issued.
        route_text: String,
    },
}

/// Assigned standard instrument departure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidAssignment {
    /// Procedure identifier (e.g. `PORTT4`).
    pub name: String,
    /// Transition fix, if assigned.
    #[serde(default)]
    pub transition: Option<String>,
}

/// First altitude instruction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum InitialClimb {
    /// "Maintain …".
    Maintain {
        /// Altitude in feet.
        altitude_ft: u32,
    },
    /// "Climb via SID", with the top altitude when the clearance states one.
    ClimbViaSid {
        /// "Except maintain …" altitude in feet.
        #[serde(default)]
        top_altitude_ft: Option<u32>,
    },
}

/// "Expect … N minutes after departure".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectAltitude {
    /// Altitude to expect, in feet.
    pub altitude_ft: u32,
    /// Minutes after departure at which to expect it.
    pub minutes_after_departure: u16,
}

/// Limits on when the aircraft may take off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReleaseRestrictions {
    /// The aircraft may not depart until released.
    pub hold_for_release: bool,
    /// Earliest departure (UTC UNIX seconds).
    pub release_time_unix: Option<i64>,
    /// The clearance is void if the aircraft is not airborne by this time (UTC UNIX seconds).
    pub void_time_unix: Option<i64>,
    /// Expect Departure Clearance Time under traffic flow management (UTC UNIX seconds).
    pub edct_unix: Option<i64>,
}

/// One revision of an IFR departure clearance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepartureClearance {
    /// Aircraft identification the clearance is addressed to.
    pub callsign: String,
    /// Departure airport, spelled as in Item 13 of the flight plan.
    pub departure: String,
    /// How far the aircraft is cleared.
    pub clearance_limit: ClearanceLimit,
    /// Route as cleared.
    pub route: ClearedRoute,
    /// Assigned departure procedure.
    #[serde(default)]
    pub sid: Option<SidAssignment>,
    /// First altitude instruction.
    pub initial_climb: InitialClimb,
    /// Altitude to expect later.
    #[serde(default)]
    pub expect_altitude: Option<ExpectAltitude>,
    /// Departure control frequency; `None` when the clearance refers to the published one.
    #[serde(default)]
    pub departure_frequency_khz: Option<FrequencyKhz>,
    /// Assigned transponder code.
    pub squawk: SquawkCode,
    /// Release, void, and flow-control times.
    #[serde(default)]
    pub release: ReleaseRestrictions,
    /// Facility that issued the clearance.
    pub issuing_facility: String,
    /// Issue time (UTC UNIX seconds).
    pub issued_at_unix: i64,
    /// Flight-plan revision the clearance belongs to; a higher number replaces a lower one.
    pub revision: u32,
    /// Remarks or free text.
    #[serde(default)]
    pub remarks: Option<String>,
    /// Message text exactly as the source delivered it, for display.
    pub raw_text: String,
    /// True when no ATC facility issued this clearance. Has no default, so that a provider that
    /// leaves it out is refused instead of passing an exercise off as a real clearance.
    pub is_simulated: bool,
}

impl DepartureClearance {
    /// Cruise altitude the clearance leads to: the altitude to expect, or else the assigned one.
    #[must_use]
    pub const fn cleared_altitude_ft(&self) -> Option<u32> {
        if let Some(expect) = self.expect_altitude {
            return Some(expect.altitude_ft);
        }
        match self.initial_climb {
            InitialClimb::Maintain { altitude_ft } => Some(altitude_ft),
            InitialClimb::ClimbViaSid { top_altitude_ft } => top_altitude_ft,
        }
    }
}

/// `HH:MMZ` text of a clearance time.
pub(crate) fn zulu_text(unix: i64) -> String {
    let time = unix_to_civil(unix, 0);
    format!("{:02}:{:02}Z", time.hour, time.minute)
}

/// An altitude as a pilot reads it, `7,500 ft`.
pub(crate) fn feet_text(altitude_ft: u32) -> String {
    match (altitude_ft / 1_000, altitude_ft % 1_000) {
        (0, feet) => format!("{feet} ft"),
        (thousands, feet) => format!("{thousands},{feet:03} ft"),
    }
}
