//! Aircraft exterior appearance (H-04) and Item 19 survival equipment (D-03).

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};

/// Emergency and survival radio flags (Item 19).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencyRadios {
    /// VHF emergency radio (30–300 MHz).
    pub vhf: bool,
    /// UHF emergency radio (300 MHz–3 GHz).
    pub uhf: bool,
    /// Emergency Locator Beacon–Aircraft (`ELBA` / ELT).
    pub elba: bool,
}

/// Survival equipment flags (Item 19).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalEquipment {
    /// Polar survival equipment carried.
    pub polar: bool,
    /// Desert survival equipment carried.
    pub desert: bool,
    /// Maritime survival equipment carried.
    pub maritime: bool,
    /// Jungle survival equipment carried.
    pub jungle: bool,
}

/// Life jacket flags (Item 19).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeJackets {
    /// Life jackets fitted with lights.
    pub light: bool,
    /// Life jackets fitted with fluorescein dye.
    pub fluorescent: bool,
    /// Life jackets equipped with UHF radio.
    pub uhf: bool,
    /// Life jackets equipped with VHF radio.
    pub vhf: bool,
}

/// Dinghies specification (Item 19, audit D-03).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dinghies {
    /// Number of dinghies carried (`1..=99`).
    pub count: u8,
    /// Combined person capacity of all dinghies (`1..=999`).
    pub capacity: u16,
    /// Whether the dinghies are covered.
    pub covered: bool,
    /// Color of the dinghies (`1..=20` alpha characters + spaces).
    pub color: String,
}

/// Aircraft appearance & Item 19 SAR equipment persisted per vehicle and flight plan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalAndAppearance {
    /// Exterior color scheme and markings (`:` separates colors; required for filing per H-04).
    pub color_and_markings: String,
    /// Emergency radio capabilities.
    pub emergency_radios: EmergencyRadios,
    /// Survival equipment flags.
    pub survival_equipment: SurvivalEquipment,
    /// Life jacket flags.
    pub jackets: LifeJackets,
    /// Optional dinghies carried on board.
    pub dinghies: Option<Dinghies>,
}

impl SurvivalAndAppearance {
    /// Validates dinghies fields when dinghies are carried.
    #[must_use]
    pub fn validate_dinghies(&self) -> Vec<ValidationIssue> {
        let Some(d) = &self.dinghies else {
            return Vec::new();
        };
        let mut issues = Vec::new();
        if d.count == 0 || d.count > 99 {
            issues.push(ValidationIssue::error(
                ValidationField::SurvivalEquipment,
                "invalid_dinghy_count",
                "Number of dinghies must be between 1 and 99.",
            ));
        }
        if d.capacity == 0 || d.capacity > 999 {
            issues.push(ValidationIssue::error(
                ValidationField::SurvivalEquipment,
                "invalid_dinghy_capacity",
                "Total dinghy capacity must be between 1 and 999.",
            ));
        }
        let color = d.color.trim();
        if color.is_empty()
            || color.len() > 20
            || !color.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
        {
            issues.push(ValidationIssue::error(
                ValidationField::SurvivalEquipment,
                "invalid_dinghy_color",
                "Dinghy color must be 1 to 20 alphabetic characters (including spaces).",
            ));
        }
        issues
    }
}
