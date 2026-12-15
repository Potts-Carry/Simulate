//! ICAO Item 19 Supplementary Information (audit D-03, E-01, G-01, H-04).

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::vehicle::SurvivalAndAppearance;

/// Duration formatted as 4-digit `HHMM` for Total EET (Item 16) and Fuel Endurance (Item 19).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct DurationHm {
    /// Total whole minutes (`0..=5999`, formatted as `HHMM`).
    pub total_minutes: u16,
}

impl DurationHm {
    /// Creates a duration from hours (`0..=99`) and minutes (`0..=59`).
    #[must_use]
    pub const fn from_hm(hours: u8, minutes: u8) -> Self {
        let clamped_h = if hours > 99 { 99 } else { hours };
        let clamped_m = if minutes > 59 { 59 } else { minutes };
        Self {
            total_minutes: (clamped_h as u16) * 60 + (clamped_m as u16),
        }
    }

    /// Parses a 4-digit `HHMM` string (`0000..=9959`).
    #[must_use]
    pub fn parse_hhmm(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.len() != 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let h = s.get(0..2)?.parse::<u8>().ok()?;
        let m = s.get(2..4)?.parse::<u8>().ok()?;
        if m > 59 {
            return None;
        }
        Some(Self::from_hm(h, m))
    }

    /// Formats strictly as 4-digit `HHMM`.
    #[must_use]
    pub fn to_hhmm(self) -> String {
        let hours = (self.total_minutes / 60).min(99);
        let mins = self.total_minutes % 60;
        format!("{hours:02}{mins:02}")
    }

    /// Formats as ISO-8601 duration (`PT2H15M`) for briefing relay APIs.
    #[must_use]
    pub fn to_iso8601(self) -> String {
        let hours = (self.total_minutes / 60).min(99);
        let mins = self.total_minutes % 60;
        match (hours, mins) {
            (0, m) => format!("PT{m}M"),
            (h, 0) => format!("PT{h}H"),
            (h, m) => format!("PT{h}H{m}M"),
        }
    }
}

impl fmt::Display for DurationHm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hhmm())
    }
}

/// ICAO Item 19 Supplementary Information (never mixed with Field 18 `RMK/`, audit G-01, D-03, H-04).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplementaryInfo {
    /// Item 19 Fuel Endurance (`HHMM`), required for File/Amend/Activate.
    pub fuel_endurance: Option<DurationHm>,
    /// Item 19 Persons on Board (`1..=30` alnum/space/`\`, or `"TBN"`). Required for filing.
    pub persons_on_board: String,
    /// Item 19 Aircraft Color & Marking (`1..=500` alnum/space/`:`, required per H-04).
    pub color_and_markings: String,
    /// Item 19 Supplemental Remarks — retained at Flight Service ONLY, NOT sent to ATC (G-01).
    pub supplemental_remarks: Option<String>,
    /// Item 19 Pilot in Command (`1..=201` alnum/space/`:`).
    pub pilot_in_command: Option<String>,
    /// Search-and-rescue equipment & dinghies (radios, survival gear, jackets, dinghies).
    pub sar: SurvivalAndAppearance,
}

impl SupplementaryInfo {
    /// Creates Item 19 defaults sourced from a user's [`SurvivalAndAppearance`] vehicle profile.
    #[must_use]
    pub fn from_vehicle_sar(sar: &SurvivalAndAppearance) -> Self {
        Self {
            fuel_endurance: None,
            persons_on_board: String::new(),
            color_and_markings: sar.color_and_markings.clone(),
            supplemental_remarks: None,
            pilot_in_command: None,
            sar: sar.clone(),
        }
    }

    /// Validates Item 19 fields for filing, enforcing fuel endurance, POB, and aircraft color (H-04).
    #[must_use]
    pub fn validate(&self, require_color: bool) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        match self.fuel_endurance {
            None => issues.push(ValidationIssue::error(
                ValidationField::FuelEndurance,
                "missing_fuel_endurance",
                "Fuel endurance (Item 19, HHMM) is required before filing.",
            )),
            Some(dur) if dur.total_minutes == 0 => issues.push(ValidationIssue::error(
                ValidationField::FuelEndurance,
                "zero_fuel_endurance",
                "Fuel endurance (Item 19) must be greater than 0000.",
            )),
            Some(_) => {}
        }
        let pob = self.persons_on_board.trim();
        if pob.is_empty()
            || pob.len() > 30
            || !pob
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '\\')
        {
            issues.push(ValidationIssue::error(
                ValidationField::PersonsOnBoard,
                "invalid_persons_on_board",
                "Persons on board (Item 19) is required (1 to 30 alphanumeric characters, space, or '\\').",
            ));
        }
        let color = self.effective_color();
        if require_color && color.is_empty() {
            issues.push(ValidationIssue::error(
                ValidationField::AircraftColor,
                "missing_aircraft_color",
                "Aircraft Color & Marking (Item 19) is required before filing.",
            ));
        } else if color.len() > 500 {
            issues.push(ValidationIssue::error(
                ValidationField::AircraftColor,
                "aircraft_color_too_long",
                "Aircraft Color & Marking cannot exceed 500 characters.",
            ));
        } else if !color.is_empty() && !is_alnum_space_colon(color) {
            issues.push(ValidationIssue::error(
                ValidationField::AircraftColor,
                "invalid_aircraft_color_charset",
                "Aircraft Color & Marking may only use letters, digits, spaces, and ':'.",
            ));
        }
        self.validate_remarks_and_pic(&mut issues);
        issues.extend(self.sar.validate_dinghies());
        issues
    }

    fn validate_remarks_and_pic(&self, issues: &mut Vec<ValidationIssue>) {
        if let Some(sup) = self
            .supplemental_remarks
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if sup.len() > 500 {
                issues.push(ValidationIssue::error(
                    ValidationField::SupplementalRemarks,
                    "supplemental_remarks_too_long",
                    "Supplemental Remarks (Item 19) cannot exceed 500 characters.",
                ));
            } else if !is_alnum_space_colon(sup) {
                issues.push(ValidationIssue::error(
                    ValidationField::SupplementalRemarks,
                    "invalid_supplemental_remarks_charset",
                    "Supplemental Remarks may only use letters, digits, spaces, and ':'.",
                ));
            }
        }
        if let Some(pic) = self
            .pilot_in_command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && (pic.len() > 201 || !is_alnum_space_colon(pic))
        {
            issues.push(ValidationIssue::error(
                ValidationField::PilotData,
                "invalid_pilot_in_command",
                "Pilot in Command (Item 19) must be 1 to 201 letters, digits, spaces, or ':'.",
            ));
        }
    }

    /// Returns the effective color string, preferring the plan-level override if populated.
    #[must_use]
    pub fn effective_color(&self) -> &str {
        let direct = self.color_and_markings.trim();
        if !direct.is_empty() {
            direct
        } else {
            self.sar.color_and_markings.trim()
        }
    }
}

fn is_alnum_space_colon(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == ':')
}
