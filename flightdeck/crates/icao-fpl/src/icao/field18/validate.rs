//! Field 18 deep semantic and format validation (`DOF/`, `ORGN/`, `DLE/`, `EET/`, `RALT/`, `TALT/`, `RIF/`).

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::field18::Field18;
use crate::icao::field19::DurationHm;
use crate::icao::location::{AerodromeLocation, is_valid_11char_latlon, is_valid_aerodrome_frd};
use crate::icao::route::{RouteField, parse_deg_min_latlon};

pub(super) fn validate_field18(
    f18: &Field18,
    total_eet: Option<DurationHm>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    validate_pbn_codes(&f18.pbn, &mut issues);
    validate_dof(f18.dof.as_deref(), &mut issues);
    validate_orgn(f18.orgn.as_deref(), &mut issues);
    validate_code_and_per(f18.code.as_deref(), f18.per.as_deref(), &mut issues);
    validate_eet_entries(&f18.eet, total_eet, &mut issues);
    validate_dle_entries(&f18.dle, &mut issues);
    validate_alternates_and_rif(f18, &mut issues);
    let canonical = f18.format_canonical();
    if let Some(bad) = canonical
        .chars()
        .find(|ch| !ch.is_ascii_alphanumeric() && *ch != ' ' && *ch != '/')
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_field18_charset",
            format!(
                "Field 18 Other Information contains unsupported character '{bad}'; only letters, digits, spaces, and '/' are permitted."
            ),
        ));
    }
    if canonical.len() > 325 {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "field18_too_long",
            "Field 18 Other Information exceeds the 325-character maximum.",
        ));
    }
    issues
}

fn validate_pbn_codes(pbn: &[String], issues: &mut Vec<ValidationIssue>) {
    if pbn.len() > 8 {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "too_many_pbn_codes",
            "Field 18 PBN/ accepts at most 8 capability codes.",
        ));
    }
    for code in pbn {
        let up = code.trim().to_ascii_uppercase();
        if !matches!(
            up.as_str(),
            "A1" | "B1"
                | "B2"
                | "B3"
                | "B4"
                | "B5"
                | "B6"
                | "C1"
                | "C2"
                | "C3"
                | "C4"
                | "D1"
                | "D2"
                | "D3"
                | "D4"
                | "L1"
                | "O1"
                | "O2"
                | "O3"
                | "O4"
                | "S1"
                | "S2"
                | "T1"
                | "T2"
        ) {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_pbn_code",
                format!(
                    "Field 18 PBN/ code '{code}' is not a recognized ICAO Doc 4444 / FAA PBN capability code."
                ),
            ));
        }
    }
}

fn validate_code_and_per(code: Option<&str>, per: Option<&str>, issues: &mut Vec<ValidationIssue>) {
    if let Some(code) = code.map(str::trim).filter(|s| !s.is_empty())
        && (code.len() != 6 || !code.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_icao24_code",
            "Field 18 CODE/ must be exactly 6 hexadecimal characters.",
        ));
    }
    if let Some(per) = per.map(str::trim).filter(|s| !s.is_empty())
        && !matches!(
            per.to_ascii_uppercase().as_str(),
            "A" | "B" | "C" | "D" | "E" | "H"
        )
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_per_category",
            "Field 18 PER/ must be one of A, B, C, D, E, or H.",
        ));
    }
}

fn validate_dof(dof: Option<&str>, issues: &mut Vec<ValidationIssue>) {
    let Some(raw) = dof.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    let ok = raw.len() == 6
        && raw.bytes().all(|b| b.is_ascii_digit())
        && raw
            .get(2..4)
            .and_then(|m| m.parse::<u8>().ok())
            .is_some_and(|m| (1..=12).contains(&m))
        && raw
            .get(4..6)
            .and_then(|d| d.parse::<u8>().ok())
            .is_some_and(|d| (1..=31).contains(&d));
    if !ok {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_field18_dof",
            "Field 18 DOF/ must be formatted as YYMMDD (e.g. 261215).",
        ));
    }
}

fn validate_orgn(orgn: Option<&str>, issues: &mut Vec<ValidationIssue>) {
    let Some(raw) = orgn.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if raw.len() != 8 || !raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_field18_orgn",
            "Field 18 ORGN/ must be an 8-letter AFTN originator address.",
        ));
    }
}

fn validate_dle_entries(entries: &[String], issues: &mut Vec<ValidationIssue>) {
    for entry in entries {
        let up = entry.trim().to_ascii_uppercase();
        let Some(split) = up.len().checked_sub(4) else {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_field18_dle",
                format!("Field 18 DLE/ entry '{entry}' must be <point>HHMM."),
            ));
            continue;
        };
        let (Some(point), Some(hhmm)) = (up.get(..split), up.get(split..)) else {
            continue;
        };
        let point_ok = !point.is_empty()
            && (is_valid_11char_latlon(point)
                || parse_deg_min_latlon(point).is_some()
                || is_valid_aerodrome_frd(point)
                || ((2..=5).contains(&point.len())
                    && point.bytes().all(|b| b.is_ascii_alphanumeric())));
        if !point_ok || DurationHm::parse_hhmm(hhmm).is_none() {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_field18_dle",
                format!("Field 18 DLE/ entry '{entry}' must pair a valid point with a 4-digit HHMM duration."),
            ));
        }
    }
}

fn validate_alternates_and_rif(f18: &Field18, issues: &mut Vec<ValidationIssue>) {
    if let Some(ralt) = f18.ralt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for tok in ralt.split_whitespace() {
            if let Err(err) = AerodromeLocation::parse_detail(tok) {
                issues.push(ValidationIssue::error(
                    ValidationField::Field18,
                    "invalid_field18_ralt",
                    format!("Field 18 RALT/ entry '{tok}' is invalid: {err}"),
                ));
            }
        }
    }
    if let Some(talt) = f18.talt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let tokens: Vec<&str> = talt.split_whitespace().collect();
        if tokens.len() != 1
            || tokens
                .first()
                .is_none_or(|tok| AerodromeLocation::parse_detail(tok).is_err())
        {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_field18_talt",
                "Field 18 TALT/ must name a single valid take-off alternate aerodrome.",
            ));
        }
    }
    if let Some(rif) = f18.rif.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && RouteField::parse(rif).is_err()
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "invalid_field18_rif",
            "Field 18 RIF/ revised route details must follow Item 15 Route of Flight syntax.",
        ));
    }
}

fn validate_eet_entries(
    entries: &[String],
    total_eet: Option<DurationHm>,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut prev: Option<DurationHm> = None;
    for entry in entries {
        let Some(tail) = entry.len().checked_sub(4).and_then(|i| entry.get(i..)) else {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_eet_entry",
                format!("Field 18 EET/ entry '{entry}' must end with a 4-digit HHMM time."),
            ));
            continue;
        };
        let Some(dur) = DurationHm::parse_hhmm(tail) else {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "invalid_eet_time",
                format!("Field 18 EET/ entry '{entry}' has an invalid HHMM time."),
            ));
            continue;
        };
        if let Some(p) = prev
            && dur <= p
        {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "non_increasing_eet",
                "Field 18 EET/ times must be strictly increasing from left to right.",
            ));
        }
        if let Some(total) = total_eet
            && total.total_minutes > 0
            && dur >= total
        {
            issues.push(ValidationIssue::error(
                ValidationField::Field18,
                "eet_exceeds_total",
                "Field 18 EET/ times must be strictly less than Total Estimated Elapsed Time.",
            ));
        }
        prev = Some(dur);
    }
}
