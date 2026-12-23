//! ICAO Field 10a Communication, Navigation, and Approach Aid equipment with MEL serviceability (A-02).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::Field18;

/// Equipment item paired with an operational MEL/serviceability flag (audit A-03 #8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EquipmentToggle<T> {
    /// Installed capability code.
    pub code: T,
    /// When `false` (inoperative/disabled), the code is omitted from filed messages without substitution.
    pub serviceable: bool,
}

impl<T> EquipmentToggle<T> {
    /// Creates an installed, serviceable equipment entry.
    #[must_use]
    pub const fn serviceable(code: T) -> Self {
        Self {
            code,
            serviceable: true,
        }
    }

    /// Creates an installed, inoperative/disabled equipment entry.
    #[must_use]
    pub const fn inoperative(code: T) -> Self {
        Self {
            code,
            serviceable: false,
        }
    }
}

/// All 37 ICAO Field 10a Communication, Navigation, and Approach Aid codes (audit A-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComNavCode {
    /// `N` — NIL (mutually exclusive with all other 10a codes).
    N,
    /// `S` — Standard (VOR, VHF RTF, ILS).
    S,
    /// `A` — GBAS Landing System.
    A,
    /// `B` — LPV (APV with SBAS).
    B,
    /// `C` — LORAN C.
    C,
    /// `D` — DME.
    D,
    /// `E1` — FMC WPR ACARS.
    E1,
    /// `E2` — D-FIS ACARS.
    E2,
    /// `E3` — PDC ACARS.
    E3,
    /// `F` — ADF.
    F,
    /// `G` — GNSS.
    G,
    /// `H` — HF RTF.
    H,
    /// `I` — Inertial Navigation.
    I,
    /// `J1` — CPDLC ATN VDL Mode 2.
    J1,
    /// `J2` — CPDLC FANS 1/A HFDL.
    J2,
    /// `J3` — CPDLC FANS 1/A VDL Mode A.
    J3,
    /// `J4` — CPDLC FANS 1/A Mode 2.
    J4,
    /// `J5` — CPDLC FANS 1/A SATCOM (INMARSAT).
    J5,
    /// `J6` — Reserved.
    J6,
    /// `J7` — CPDLC FANS 1/A SATCOM (Iridium).
    J7,
    /// `K` — MLS.
    K,
    /// `L` — ILS.
    L,
    /// `M1` — ATC SATVOICE (INMARSAT).
    M1,
    /// `M2` — Reserved.
    M2,
    /// `M3` — ATC RTF (Iridium).
    M3,
    /// `O` — VOR.
    O,
    /// `P1` — CPDLC RCP 400.
    P1,
    /// `P2` — CPDLC RCP 240.
    P2,
    /// `P3` — SATVOICE RCP 400.
    P3,
    /// `R` — PBN Approved.
    R,
    /// `T` — TACAN.
    T,
    /// `U` — UHF RTF.
    U,
    /// `V` — VHF RTF.
    V,
    /// `W` — RVSM Approved.
    W,
    /// `X` — MNPS / NAT HLA Approved.
    X,
    /// `Y` — VHF with 8.33 kHz Channel Spacing.
    Y,
    /// `Z` — Other (COM/, DAT/, or NAV/ in Field 18).
    Z,
}

impl ComNavCode {
    /// Complete ordered list of all 37 ICAO Field 10a codes.
    pub const ALL: [Self; 37] = [
        Self::N,
        Self::S,
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E1,
        Self::E2,
        Self::E3,
        Self::F,
        Self::G,
        Self::H,
        Self::I,
        Self::J1,
        Self::J2,
        Self::J3,
        Self::J4,
        Self::J5,
        Self::J6,
        Self::J7,
        Self::K,
        Self::L,
        Self::M1,
        Self::M2,
        Self::M3,
        Self::O,
        Self::P1,
        Self::P2,
        Self::P3,
        Self::R,
        Self::T,
        Self::U,
        Self::V,
        Self::W,
        Self::X,
        Self::Y,
        Self::Z,
    ];

    /// Canonical ICAO code string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::N => "N",
            Self::S => "S",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E1 => "E1",
            Self::E2 => "E2",
            Self::E3 => "E3",
            Self::F => "F",
            Self::G => "G",
            Self::H => "H",
            Self::I => "I",
            Self::J1 => "J1",
            Self::J2 => "J2",
            Self::J3 => "J3",
            Self::J4 => "J4",
            Self::J5 => "J5",
            Self::J6 => "J6",
            Self::J7 => "J7",
            Self::K => "K",
            Self::L => "L",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
            Self::O => "O",
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::P3 => "P3",
            Self::R => "R",
            Self::T => "T",
            Self::U => "U",
            Self::V => "V",
            Self::W => "W",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }

    /// Parses a single Field 10a token.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let up = raw.trim().to_ascii_uppercase();
        Self::ALL.into_iter().find(|c| c.as_str() == up)
    }

    /// Human-readable description for EFB equipment pickers.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::N => "NIL (no COM/NAV/approach equipment or unserviceable)",
            Self::S => "Standard (VOR, VHF RTF, ILS)",
            Self::A => "GBAS Landing System",
            Self::B => "LPV (APV with SBAS)",
            Self::C => "LORAN C",
            Self::D => "DME",
            Self::E1 => "FMC WPR ACARS",
            Self::E2 => "D-FIS ACARS",
            Self::E3 => "PDC ACARS",
            Self::F => "ADF",
            Self::G => "GNSS",
            Self::H => "HF RTF",
            Self::I => "Inertial Navigation",
            Self::J1 => "CPDLC ATN VDL Mode 2",
            Self::J2 => "CPDLC FANS 1/A HFDL",
            Self::J3 => "CPDLC FANS 1/A VDL Mode A",
            Self::J4 => "CPDLC FANS 1/A Mode 2",
            Self::J5 => "CPDLC FANS 1/A SATCOM (INMARSAT)",
            Self::J6 => "Reserved (J6)",
            Self::J7 => "CPDLC FANS 1/A SATCOM (Iridium)",
            Self::K => "MLS",
            Self::L => "ILS",
            Self::M1 => "ATC SATVOICE (INMARSAT)",
            Self::M2 => "Reserved (M2)",
            Self::M3 => "ATC RTF (Iridium)",
            Self::O => "VOR",
            Self::P1 => "CPDLC RCP 400",
            Self::P2 => "CPDLC RCP 240",
            Self::P3 => "SATVOICE RCP 400",
            Self::R => "PBN Approved",
            Self::T => "TACAN",
            Self::U => "UHF RTF",
            Self::V => "VHF RTF",
            Self::W => "RVSM Approved",
            Self::X => "MNPS / NAT HLA Approved",
            Self::Y => "VHF 8.33 kHz Channel Spacing",
            Self::Z => "Other (COM/, DAT/, or NAV/ in Field 18)",
        }
    }
}

/// Aircraft Field 10a Com/Nav configuration with per-code MEL switches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComNavEquipment {
    /// Installed Field 10a capabilities and their operational status.
    pub entries: Vec<EquipmentToggle<ComNavCode>>,
}

impl Default for ComNavEquipment {
    fn default() -> Self {
        Self {
            entries: vec![
                EquipmentToggle::serviceable(ComNavCode::S),
                EquipmentToggle::serviceable(ComNavCode::G),
            ],
        }
    }
}

impl ComNavEquipment {
    /// Parses a Field 10a string (`"SGR"`, `"N"`, `"BDE2G"`), rejecting unknown tokens.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationIssue`] if empty, unrecognized tokens appear, or `N` is combined with others.
    pub fn parse_strict(raw: &str) -> Result<Self, Vec<ValidationIssue>> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(vec![ValidationIssue::error(
                ValidationField::Equipment10a,
                "missing_equipment_10a",
                "Choose the radio and navigation equipment, or N if there is none.",
            )]);
        }
        let mut codes = Vec::new();
        let mut idx = 0usize;
        while idx < s.len() {
            let two = s
                .get(idx..idx.saturating_add(2))
                .and_then(ComNavCode::parse);
            if let Some(code) = two {
                codes.push(code);
                idx = idx.saturating_add(2);
                continue;
            }
            let one = s
                .get(idx..idx.saturating_add(1))
                .and_then(ComNavCode::parse);
            if let Some(code) = one {
                codes.push(code);
                idx = idx.saturating_add(1);
                continue;
            }
            return Err(vec![ValidationIssue::error(
                ValidationField::Equipment10a,
                "invalid_equipment_10a_code",
                format!("'{s}' has an equipment code that does not exist."),
            )]);
        }
        let eq = Self {
            entries: codes
                .into_iter()
                .map(EquipmentToggle::serviceable)
                .collect(),
        };
        let issues = eq.validate();
        if issues.is_empty() {
            Ok(eq)
        } else {
            Err(issues)
        }
    }

    /// Validates Field 10a rules (`N` exclusivity, non-empty).
    #[must_use]
    pub fn validate(&self) -> Vec<ValidationIssue> {
        let active: BTreeSet<ComNavCode> = self
            .entries
            .iter()
            .filter(|e| e.serviceable)
            .map(|e| e.code)
            .collect();
        if active.is_empty() {
            return vec![ValidationIssue::error(
                ValidationField::Equipment10a,
                "missing_equipment_10a",
                "Choose the radio and navigation equipment, or N if there is none.",
            )];
        }
        if active.contains(&ComNavCode::N) && active.len() > 1 {
            return vec![ValidationIssue::error(
                ValidationField::Equipment10a,
                "equipment_10a_n_conflict",
                "N means no equipment, so it cannot stand beside other codes.",
            )];
        }
        let encoded_len: usize = active.iter().map(|c| c.as_str().len()).sum();
        if encoded_len > 64 {
            return vec![ValidationIssue::error(
                ValidationField::Equipment10a,
                "equipment_10a_too_long",
                "The equipment codes may not have more than 64 characters.",
            )];
        }
        Vec::new()
    }

    /// Encodes Field 10a in canonical ICAO order, automatically adding `Z`/`R` from Field 18 when applicable.
    #[must_use]
    pub fn encode(&self, field18: &Field18) -> String {
        let mut active: BTreeSet<ComNavCode> = self
            .entries
            .iter()
            .filter(|e| e.serviceable)
            .map(|e| e.code)
            .collect();
        if active.is_empty() || (active.len() == 1 && active.contains(&ComNavCode::N)) {
            if !field18.requires_equipment_z() && !field18.requires_equipment_r() {
                return "N".to_owned();
            }
            active.remove(&ComNavCode::N);
        } else {
            active.remove(&ComNavCode::N);
        }
        if field18.requires_equipment_z() {
            active.insert(ComNavCode::Z);
        }
        if field18.requires_equipment_r() {
            active.insert(ComNavCode::R);
        }
        let mut out = String::new();
        for code in ComNavCode::ALL {
            if code != ComNavCode::N && active.contains(&code) {
                out.push_str(code.as_str());
            }
        }
        if out.is_empty() { "N".to_owned() } else { out }
    }
}
