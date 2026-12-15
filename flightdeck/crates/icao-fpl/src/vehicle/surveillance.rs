//! ICAO Field 10b Surveillance Equipment (transponder, ADS-B, ADS-C) with MEL serviceability (A-03).

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::vehicle::equipment::EquipmentToggle;

/// Transponder letter (at most one permitted in Field 10b, audit A-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TransponderCode {
    /// `A` — Mode A.
    A,
    /// `C` — Modes A and C.
    C,
    /// `E` — Mode S, ID, Alt, and Extended Squitter.
    E,
    /// `H` — Mode S, ID, Alt, and Enhanced Surveillance.
    H,
    /// `I` — Mode S, ID no Alt.
    I,
    /// `L` — Mode S, ID, Alt, Extended Squitter, and Enhanced Surveillance.
    L,
    /// `P` — Mode S, Alt no ID.
    P,
    /// `S` — Mode S, ID and Alt.
    S,
    /// `X` — Mode S, no ID no Alt.
    X,
}

impl TransponderCode {
    /// All 9 ICAO transponder letters.
    pub const ALL: [Self; 9] = [
        Self::A,
        Self::C,
        Self::E,
        Self::H,
        Self::I,
        Self::L,
        Self::P,
        Self::S,
        Self::X,
    ];

    /// Single-character ICAO code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::C => "C",
            Self::E => "E",
            Self::H => "H",
            Self::I => "I",
            Self::L => "L",
            Self::P => "P",
            Self::S => "S",
            Self::X => "X",
        }
    }

    /// Parses a single transponder letter.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let up = raw.trim().to_ascii_uppercase();
        Self::ALL.into_iter().find(|c| c.as_str() == up)
    }
}

/// 1090ES ADS-B capability pair (`B1` Out or `B2` Out+In, mutually exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Adsb1090Code {
    /// `B1` — 1090 MHz Out.
    B1,
    /// `B2` — 1090 MHz Out and In.
    B2,
}

impl Adsb1090Code {
    /// Canonical ICAO code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::B1 => "B1",
            Self::B2 => "B2",
        }
    }
}

/// 978 UAT ADS-B capability pair (`U1` Out or `U2` Out+In, mutually exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdsbUatCode {
    /// `U1` — UAT Out.
    U1,
    /// `U2` — UAT Out and In.
    U2,
}

impl AdsbUatCode {
    /// Canonical ICAO code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::U1 => "U1",
            Self::U2 => "U2",
        }
    }
}

/// VDL Mode 4 ADS-B capability pair (`V1` Out or `V2` Out+In, mutually exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdsbVdl4Code {
    /// `V1` — VDL Mode 4 Out.
    V1,
    /// `V2` — VDL Mode 4 Out and In.
    V2,
}

impl AdsbVdl4Code {
    /// Canonical ICAO code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "V1",
            Self::V2 => "V2",
        }
    }
}

/// Structured ICAO Field 10b Surveillance Equipment preventing illegal combinations by construction (audit A-03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveillanceEquipment {
    /// Optional transponder slot (`A, C, E, H, I, L, P, S, X`) with MEL serviceability flag.
    pub transponder: Option<EquipmentToggle<TransponderCode>>,
    /// Optional 1090 MHz ADS-B (`B1` or `B2`) with MEL serviceability flag.
    pub adsb_1090: Option<EquipmentToggle<Adsb1090Code>>,
    /// Optional UAT ADS-B (`U1` or `U2`) with MEL serviceability flag.
    pub adsb_uat: Option<EquipmentToggle<AdsbUatCode>>,
    /// Optional VDL Mode 4 ADS-B (`V1` or `V2`) with MEL serviceability flag.
    pub adsb_vdl4: Option<EquipmentToggle<AdsbVdl4Code>>,
    /// Optional FANS 1/A ADS-C (`D1`), where `Some(true)` = serviceable, `Some(false)` = disabled/inop.
    pub adsc_fans_d1: Option<bool>,
    /// Optional ATN ADS-C (`G1`), where `Some(true)` = serviceable, `Some(false)` = disabled/inop.
    pub adsc_atn_g1: Option<bool>,
}

impl Default for SurveillanceEquipment {
    fn default() -> Self {
        Self {
            transponder: Some(EquipmentToggle::serviceable(TransponderCode::C)),
            adsb_1090: None,
            adsb_uat: None,
            adsb_vdl4: None,
            adsc_fans_d1: None,
            adsc_atn_g1: None,
        }
    }
}

impl SurveillanceEquipment {
    /// No surveillance equipment (`"N"`).
    #[must_use]
    pub const fn nil() -> Self {
        Self {
            transponder: None,
            adsb_1090: None,
            adsb_uat: None,
            adsb_vdl4: None,
            adsc_fans_d1: None,
            adsc_atn_g1: None,
        }
    }

    /// Encodes Field 10b strictly in order: Transponder -> ADS-B -> ADS-C, or `"N"` if none are serviceable (A-03).
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = String::new();
        if let Some(xpdr) = self.transponder
            && xpdr.serviceable
        {
            out.push_str(xpdr.code.as_str());
        }
        if let Some(b) = self.adsb_1090
            && b.serviceable
        {
            out.push_str(b.code.as_str());
        }
        if let Some(u) = self.adsb_uat
            && u.serviceable
        {
            out.push_str(u.code.as_str());
        }
        if let Some(v) = self.adsb_vdl4
            && v.serviceable
        {
            out.push_str(v.code.as_str());
        }
        if self.adsc_fans_d1 == Some(true) {
            out.push_str("D1");
        }
        if self.adsc_atn_g1 == Some(true) {
            out.push_str("G1");
        }
        if out.is_empty() { "N".to_owned() } else { out }
    }

    /// Parses a Field 10b string and strictly enforces all A-03 rules (no `N`+other, max 1 transponder, max 1 per ADS-B pair).
    ///
    /// # Errors
    ///
    /// Returns actionable [`ValidationIssue`]s describing any invalid code or rule violation.
    pub fn parse_strict(raw: &str) -> Result<Self, Vec<ValidationIssue>> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(vec![ValidationIssue::error(
                ValidationField::Surveillance10b,
                "missing_surveillance_10b",
                "Surveillance Equipment (Field 10b) is required; use 'N' if none.",
            )]);
        }
        let tokens = tokenize_10b(&s)?;
        if tokens.contains(&"N") {
            if tokens.len() > 1 {
                return Err(vec![ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "surveillance_n_combined",
                    "Surveillance code 'N' cannot be combined with any other surveillance code.",
                )]);
            }
            return Ok(Self::nil());
        }
        assemble_10b_tokens(&tokens)
    }
}

impl fmt::Display for SurveillanceEquipment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode())
    }
}

fn tokenize_10b(s: &str) -> Result<Vec<&'static str>, Vec<ValidationIssue>> {
    const ALL_10B: [&str; 18] = [
        "B1", "B2", "U1", "U2", "V1", "V2", "D1", "G1", "N", "A", "C", "E", "H", "I", "L", "P",
        "S", "X",
    ];
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < s.len() {
        let two = s.get(idx..idx.saturating_add(2)).unwrap_or("");
        if let Some(found) = ALL_10B.into_iter().find(|c| c.len() == 2 && *c == two) {
            out.push(found);
            idx = idx.saturating_add(2);
            continue;
        }
        let one = s.get(idx..idx.saturating_add(1)).unwrap_or("");
        if let Some(found) = ALL_10B.into_iter().find(|c| c.len() == 1 && *c == one) {
            out.push(found);
            idx = idx.saturating_add(1);
            continue;
        }
        return Err(vec![ValidationIssue::error(
            ValidationField::Surveillance10b,
            "invalid_surveillance_code",
            format!("Unrecognized Field 10b surveillance code in '{s}'."),
        )]);
    }
    Ok(out)
}

fn assemble_10b_tokens(tokens: &[&str]) -> Result<SurveillanceEquipment, Vec<ValidationIssue>> {
    let mut eq = SurveillanceEquipment::nil();
    let mut issues = Vec::new();
    for &tok in tokens {
        if let Some(xpdr) = TransponderCode::parse(tok) {
            if eq.transponder.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "multiple_transponders",
                    "Only one transponder code (A, C, E, H, I, L, P, S, or X) may be filed in Field 10b.",
                ));
            } else {
                eq.transponder = Some(EquipmentToggle::serviceable(xpdr));
            }
            continue;
        }
        apply_ads_token(&mut eq, tok, &mut issues);
    }
    if eq.transponder.is_none()
        && (eq.adsb_1090.is_some()
            || eq.adsb_uat.is_some()
            || eq.adsb_vdl4.is_some()
            || eq.adsc_fans_d1.is_some()
            || eq.adsc_atn_g1.is_some())
    {
        issues.push(ValidationIssue::error(
            ValidationField::Surveillance10b,
            "missing_transponder_for_ads",
            "Field 10b requires a transponder letter when filing ADS-B or ADS-C additions.",
        ));
    }
    if issues.is_empty() {
        Ok(eq)
    } else {
        Err(issues)
    }
}

fn apply_ads_token(eq: &mut SurveillanceEquipment, tok: &str, issues: &mut Vec<ValidationIssue>) {
    match tok {
        "B1" | "B2" => {
            if eq.adsb_1090.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "duplicate_adsb_1090",
                    "Select at most one 1090 MHz ADS-B code (B1 or B2, never both).",
                ));
            } else {
                let code = if tok == "B1" {
                    Adsb1090Code::B1
                } else {
                    Adsb1090Code::B2
                };
                eq.adsb_1090 = Some(EquipmentToggle::serviceable(code));
            }
        }
        "U1" | "U2" => {
            if eq.adsb_uat.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "duplicate_adsb_uat",
                    "Select at most one UAT ADS-B code (U1 or U2, never both).",
                ));
            } else {
                let code = if tok == "U1" {
                    AdsbUatCode::U1
                } else {
                    AdsbUatCode::U2
                };
                eq.adsb_uat = Some(EquipmentToggle::serviceable(code));
            }
        }
        "V1" | "V2" => {
            if eq.adsb_vdl4.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "duplicate_adsb_vdl4",
                    "Select at most one VDL Mode 4 ADS-B code (V1 or V2, never both).",
                ));
            } else {
                let code = if tok == "V1" {
                    AdsbVdl4Code::V1
                } else {
                    AdsbVdl4Code::V2
                };
                eq.adsb_vdl4 = Some(EquipmentToggle::serviceable(code));
            }
        }
        "D1" => {
            if eq.adsc_fans_d1.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "duplicate_adsc_d1",
                    "Field 10b code D1 may be listed at most once.",
                ));
            } else {
                eq.adsc_fans_d1 = Some(true);
            }
        }
        "G1" => {
            if eq.adsc_atn_g1.is_some() {
                issues.push(ValidationIssue::error(
                    ValidationField::Surveillance10b,
                    "duplicate_adsc_g1",
                    "Field 10b code G1 may be listed at most once.",
                ));
            } else {
                eq.adsc_atn_g1 = Some(true);
            }
        }
        _ => {}
    }
}
