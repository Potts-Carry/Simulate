//! ICAO Item 18 Other Information structured model, canonical ordering, and additive `RMK/` (A-16, B-02..04, G-01, G-02).

mod validate;

use serde::{Deserialize, Serialize};

use crate::error::ValidationIssue;
use crate::icao::field19::DurationHm;

/// All 23 ICAO Field 18 indicators in canonical transmission sequence (audit A-16).
pub const CANONICAL_FIELD18_ORDER: [&str; 23] = [
    "STS/", "PBN/", "NAV/", "COM/", "DAT/", "SUR/", "DEP/", "DEST/", "DOF/", "REG/", "EET/",
    "SEL/", "TYP/", "CODE/", "DLE/", "OPR/", "ORGN/", "PER/", "ALTN/", "RALT/", "TALT/", "RIF/",
    "RMK/",
];

/// Structured ICAO Field 18 Other Information (emitted in canonical sequence, `"0"` when empty).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field18 {
    /// `STS/` — Special handling codes (space-separated).
    pub sts: Vec<String>,
    /// `PBN/` — RNAV/RNP capability codes (max 8).
    pub pbn: Vec<String>,
    /// `NAV/` — Significant navigation equipment (auto-adds `Z` to Field 10a).
    pub nav: Option<String>,
    /// `COM/` — Communications capabilities (auto-adds `Z` to Field 10a).
    pub com: Option<String>,
    /// `DAT/` — Data link capabilities (auto-adds `Z` to Field 10a).
    pub dat: Option<String>,
    /// `SUR/` — Additional surveillance capabilities.
    pub sur: Option<String>,
    /// `DEP/` — Departure location when Item 13 is `AFIL` or `ZZZZ`.
    pub dep: Option<String>,
    /// `DEST/` — Destination location when Item 16 is `ZZZZ`.
    pub dest: Option<String>,
    /// `DOF/` — Date of flight (`YYMMDD`).
    pub dof: Option<String>,
    /// `REG/` — Aircraft registration mark (required when Item 7 is a callsign).
    pub reg: Option<String>,
    /// `EET/` — Significant points / FIR boundaries and cumulative `HHMM` times.
    pub eet: Vec<String>,
    /// `SEL/` — SELCAL code.
    pub sel: Option<String>,
    /// `TYP/` — Aircraft type description when Item 9 is `ZZZZ`.
    pub typ: Option<String>,
    /// `CODE/` — 6-hex-digit ICAO 24-bit aircraft address.
    pub code: Option<String>,
    /// `DLE/` — Enroute delay/holding `<point>HHMM`.
    pub dle: Vec<String>,
    /// `OPR/` — Operating agency designator or name.
    pub opr: Option<String>,
    /// `ORGN/` — Originator 8-letter AFTN address.
    pub orgn: Option<String>,
    /// `PER/` — Aircraft performance category (`A`, `B`, `C`, `D`, `E`, or `H`).
    pub per: Option<String>,
    /// `ALTN/` — Alternate location when Item 16 alternate is `ZZZZ`.
    pub altn: Option<String>,
    /// `RALT/` — En-route alternate aerodromes.
    pub ralt: Option<String>,
    /// `TALT/` — Take-off alternate aerodrome.
    pub talt: Option<String>,
    /// `RIF/` — Route details to revised destination.
    pub rif: Option<String>,
    /// `RMK/` — Plain-language remarks sent to ATC (distinct from Item 19 Supplemental Remarks, G-01/G-02).
    pub rmk: Option<String>,
}

impl Field18 {
    /// Returns `true` when any of `NAV/`, `COM/`, or `DAT/` is populated (requires `Z` in Field 10a).
    #[must_use]
    pub fn requires_equipment_z(&self) -> bool {
        has_text(&self.nav) || has_text(&self.com) || has_text(&self.dat)
    }

    /// Returns `true` when `PBN/` has at least one entry (requires `R` in Field 10a).
    #[must_use]
    pub fn requires_equipment_r(&self) -> bool {
        !self.pbn.is_empty()
    }

    /// Sets or appends ATC-facing `RMK/` without touching or reordering any other Field 18 entry (G-02).
    pub fn append_rmk(&mut self, remark: &str) {
        let clean = remark.trim();
        if clean.is_empty() {
            return;
        }
        match self.rmk.as_mut() {
            Some(existing) if !existing.trim().is_empty() => {
                existing.push(' ');
                existing.push_str(clean);
            }
            _ => self.rmk = Some(clean.to_owned()),
        }
    }

    /// Formats Field 18 in the exact ICAO canonical sequence (`"0"` if completely empty, A-16).
    #[must_use]
    pub fn format_canonical(&self) -> String {
        let mut tokens: Vec<String> = Vec::new();
        push_joined(&mut tokens, "STS/", &self.sts);
        push_concat(&mut tokens, "PBN/", &self.pbn);
        push_opt(&mut tokens, "NAV/", &self.nav);
        push_opt(&mut tokens, "COM/", &self.com);
        push_opt(&mut tokens, "DAT/", &self.dat);
        push_opt(&mut tokens, "SUR/", &self.sur);
        push_opt(&mut tokens, "DEP/", &self.dep);
        push_opt(&mut tokens, "DEST/", &self.dest);
        push_opt(&mut tokens, "DOF/", &self.dof);
        push_opt(&mut tokens, "REG/", &self.reg);
        push_joined(&mut tokens, "EET/", &self.eet);
        push_opt(&mut tokens, "SEL/", &self.sel);
        push_opt(&mut tokens, "TYP/", &self.typ);
        push_opt(&mut tokens, "CODE/", &self.code);
        push_joined(&mut tokens, "DLE/", &self.dle);
        push_opt(&mut tokens, "OPR/", &self.opr);
        push_opt(&mut tokens, "ORGN/", &self.orgn);
        push_opt(&mut tokens, "PER/", &self.per);
        push_opt(&mut tokens, "ALTN/", &self.altn);
        push_opt(&mut tokens, "RALT/", &self.ralt);
        push_opt(&mut tokens, "TALT/", &self.talt);
        push_opt(&mut tokens, "RIF/", &self.rif);
        push_opt(&mut tokens, "RMK/", &self.rmk);
        if tokens.is_empty() {
            "0".to_owned()
        } else {
            tokens.join(" ")
        }
    }

    /// Parses a Field 18 string (in any input order) into a structured [`Field18`].
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "0" {
            return Self::default();
        }
        let mut out = Self::default();
        let pairs = split_indicators(trimmed);
        for (tag, val) in pairs {
            out.apply_tag(&tag, val.trim());
        }
        out
    }

    /// Validates Field 18 syntax, lengths, `PBN/` limit, `CODE/`, `PER/`, `DOF/`, `ORGN/`, `DLE/`, `EET/`, `RALT/`, `TALT/`, and `RIF/`.
    #[must_use]
    pub fn validate(&self, total_eet: Option<DurationHm>) -> Vec<ValidationIssue> {
        validate::validate_field18(self, total_eet)
    }

    fn apply_tag(&mut self, tag: &str, val: &str) {
        if val.is_empty() {
            return;
        }
        match tag {
            "STS/" => self.sts = split_words(val),
            "PBN/" => self.pbn = split_pbn(val),
            "NAV/" => self.nav = Some(val.to_owned()),
            "COM/" => self.com = Some(val.to_owned()),
            "DAT/" => self.dat = Some(val.to_owned()),
            "SUR/" => self.sur = Some(val.to_owned()),
            "DEP/" => self.dep = Some(val.to_owned()),
            "DEST/" => self.dest = Some(val.to_owned()),
            "DOF/" => self.dof = Some(val.to_owned()),
            "REG/" => self.reg = Some(val.to_owned()),
            "EET/" => self.eet = split_words(val),
            "SEL/" => self.sel = Some(val.to_owned()),
            "TYP/" => self.typ = Some(val.to_owned()),
            "CODE/" => self.code = Some(val.to_ascii_uppercase()),
            "DLE/" => self.dle = split_words(val),
            "OPR/" => self.opr = Some(val.to_owned()),
            "ORGN/" => self.orgn = Some(val.to_owned()),
            "PER/" => self.per = Some(val.to_ascii_uppercase()),
            "ALTN/" => self.altn = Some(val.to_owned()),
            "RALT/" => self.ralt = Some(val.to_owned()),
            "TALT/" => self.talt = Some(val.to_owned()),
            "RIF/" => self.rif = Some(val.to_owned()),
            "RMK/" => self.rmk = Some(val.to_owned()),
            _ => {}
        }
    }
}

fn has_text(opt: &Option<String>) -> bool {
    opt.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn push_opt(out: &mut Vec<String>, prefix: &str, val: &Option<String>) {
    if let Some(text) = val.as_deref() {
        let clean = text.trim();
        if !clean.is_empty() {
            out.push(format!("{prefix}{clean}"));
        }
    }
}

fn push_joined(out: &mut Vec<String>, prefix: &str, vals: &[String]) {
    let items: Vec<&str> = vals
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !items.is_empty() {
        out.push(format!("{prefix}{}", items.join(" ")));
    }
}

fn push_concat(out: &mut Vec<String>, prefix: &str, vals: &[String]) {
    let joined: String = vals
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !joined.is_empty() {
        out.push(format!("{prefix}{joined}"));
    }
}

fn split_words(val: &str) -> Vec<String> {
    val.split_whitespace().map(str::to_owned).collect()
}

pub(crate) fn split_pbn(val: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in val.trim().to_ascii_uppercase().split_whitespace() {
        let chars: Vec<char> = word.chars().collect();
        for pair in chars.chunks(2) {
            let token: String = pair.iter().collect();
            if !token.is_empty() {
                out.push(token);
            }
        }
    }
    out
}

fn split_indicators(raw: &str) -> Vec<(String, String)> {
    let mut positions: Vec<(usize, &'static str)> = Vec::new();
    let upper = raw.to_ascii_uppercase();
    for tag in CANONICAL_FIELD18_ORDER {
        let mut search_from = 0usize;
        while let Some(sub) = upper.get(search_from..) {
            let Some(found) = sub.find(tag) else {
                break;
            };
            let abs = search_from.saturating_add(found);
            let boundary_ok = abs == 0
                || upper
                    .as_bytes()
                    .get(abs.saturating_sub(1))
                    .is_some_and(|b| b.is_ascii_whitespace());
            if boundary_ok {
                positions.push((abs, tag));
            }
            search_from = abs.saturating_add(tag.len());
        }
    }
    positions.sort_by_key(|(pos, _)| *pos);
    let mut result = Vec::with_capacity(positions.len());
    for (idx, (pos, tag)) in positions.iter().enumerate() {
        let start = pos.saturating_add(tag.len());
        let end = positions
            .get(idx.saturating_add(1))
            .map_or(raw.len(), |(next_pos, _)| *next_pos);
        if let Some(slice) = raw.get(start..end) {
            result.push(((*tag).to_owned(), slice.trim().to_owned()));
        }
    }
    result
}
