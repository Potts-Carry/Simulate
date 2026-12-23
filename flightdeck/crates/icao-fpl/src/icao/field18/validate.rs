//! Item 18 format and content checks. Each finding names the entry it is about, so that an editor
//! can show it there.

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
    validate_charset(f18, &mut issues);
    if f18.format_canonical().len() > 325 {
        issues.push(ValidationIssue::error(
            ValidationField::Field18,
            "field18_too_long",
            "Other information is longer than 325 characters. Shorten an entry.",
        ));
    }
    issues
}

/// One finding per entry. An entry with a finding of its own gets no second one, because
/// correcting that one replaces the text.
fn validate_charset(f18: &Field18, issues: &mut Vec<ValidationIssue>) {
    for (field, text) in entries(f18) {
        let unsupported = text
            .chars()
            .find(|ch| !ch.is_ascii_alphanumeric() && *ch != ' ' && *ch != '/');
        if let Some(bad) = unsupported
            && !issues.iter().any(|issue| issue.field == field)
        {
            issues.push(ValidationIssue::error(
                field,
                "invalid_field18_charset",
                format!("'{bad}' cannot be sent. Use letters, digits, spaces, and '/'."),
            ));
        }
    }
}

fn entries(f18: &Field18) -> [(ValidationField, String); 23] {
    use ValidationField as F;
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_owned();
    [
        (F::Field18Sts, f18.sts.join(" ")),
        (F::Field18Pbn, f18.pbn.join(" ")),
        (F::Field18Nav, text(&f18.nav)),
        (F::Field18Com, text(&f18.com)),
        (F::Field18Dat, text(&f18.dat)),
        (F::Field18Sur, text(&f18.sur)),
        (F::Field18Dep, text(&f18.dep)),
        (F::Field18Dest, text(&f18.dest)),
        (F::Field18Dof, text(&f18.dof)),
        (F::Field18Reg, text(&f18.reg)),
        (F::Field18Eet, f18.eet.join(" ")),
        (F::Field18Sel, text(&f18.sel)),
        (F::Field18Typ, text(&f18.typ)),
        (F::Field18Code, text(&f18.code)),
        (F::Field18Dle, f18.dle.join(" ")),
        (F::Field18Opr, text(&f18.opr)),
        (F::Field18Orgn, text(&f18.orgn)),
        (F::Field18Per, text(&f18.per)),
        (F::Field18Altn, text(&f18.altn)),
        (F::Field18Ralt, text(&f18.ralt)),
        (F::Field18Talt, text(&f18.talt)),
        (F::Field18Rif, text(&f18.rif)),
        (F::Field18Rmk, text(&f18.rmk)),
    ]
}

fn validate_pbn_codes(pbn: &[String], issues: &mut Vec<ValidationIssue>) {
    if pbn.len() > 8 {
        issues.push(ValidationIssue::error(
            ValidationField::Field18Pbn,
            "too_many_pbn_codes",
            "PBN/ takes at most 8 codes.",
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
                ValidationField::Field18Pbn,
                "invalid_pbn_code",
                format!("'{code}' is not a PBN capability code."),
            ));
        }
    }
}

fn validate_code_and_per(code: Option<&str>, per: Option<&str>, issues: &mut Vec<ValidationIssue>) {
    if let Some(code) = code.map(str::trim).filter(|s| !s.is_empty())
        && (code.len() != 6 || !code.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18Code,
            "invalid_icao24_code",
            "The aircraft address must be 6 hexadecimal characters.",
        ));
    }
    if let Some(per) = per.map(str::trim).filter(|s| !s.is_empty())
        && !matches!(
            per.to_ascii_uppercase().as_str(),
            "A" | "B" | "C" | "D" | "E" | "H"
        )
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18Per,
            "invalid_per_category",
            "The performance category must be A, B, C, D, E, or H.",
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
            ValidationField::Field18Dof,
            "invalid_field18_dof",
            "The date of flight must be year, month, day, such as 261215.",
        ));
    }
}

fn validate_orgn(orgn: Option<&str>, issues: &mut Vec<ValidationIssue>) {
    let Some(raw) = orgn.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if raw.len() != 8 || !raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        issues.push(ValidationIssue::error(
            ValidationField::Field18Orgn,
            "invalid_field18_orgn",
            "The originator must be an 8-letter AFTN address.",
        ));
    }
}

fn validate_dle_entries(entries: &[String], issues: &mut Vec<ValidationIssue>) {
    for entry in entries {
        let up = entry.trim().to_ascii_uppercase();
        let Some(split) = up.len().checked_sub(4) else {
            issues.push(ValidationIssue::error(
                ValidationField::Field18Dle,
                "invalid_field18_dle",
                format!("'{entry}' must be a point and a time, such as ARD0015."),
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
                ValidationField::Field18Dle,
                "invalid_field18_dle",
                format!("'{entry}' must be a valid point and a 4-digit time, such as ARD0015."),
            ));
        }
    }
}

fn validate_alternates_and_rif(f18: &Field18, issues: &mut Vec<ValidationIssue>) {
    if let Some(ralt) = f18.ralt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for tok in ralt.split_whitespace() {
            if let Err(err) = AerodromeLocation::parse_detail(tok) {
                issues.push(ValidationIssue::error(
                    ValidationField::Field18Ralt,
                    "invalid_field18_ralt",
                    format!("En-route alternate '{tok}' is not valid: {err}"),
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
                ValidationField::Field18Talt,
                "invalid_field18_talt",
                "Enter one valid take-off alternate.",
            ));
        }
    }
    if let Some(rif) = f18.rif.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && RouteField::parse(rif).is_err()
    {
        issues.push(ValidationIssue::error(
            ValidationField::Field18Rif,
            "invalid_field18_rif",
            "The revised route must be written like the route of flight.",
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
                ValidationField::Field18Eet,
                "invalid_eet_entry",
                format!("'{entry}' must end with a 4-digit time, such as SBJ0020."),
            ));
            continue;
        };
        let Some(dur) = DurationHm::parse_hhmm(tail) else {
            issues.push(ValidationIssue::error(
                ValidationField::Field18Eet,
                "invalid_eet_time",
                format!(
                    "'{entry}' does not end with a valid time. Use hours and minutes, such as 0020."
                ),
            ));
            continue;
        };
        if let Some(p) = prev
            && dur <= p
        {
            issues.push(ValidationIssue::error(
                ValidationField::Field18Eet,
                "non_increasing_eet",
                "Each time must be later than the one before it.",
            ));
        }
        if let Some(total) = total_eet
            && total.total_minutes > 0
            && dur >= total
        {
            issues.push(ValidationIssue::error(
                ValidationField::Field18Eet,
                "eet_exceeds_total",
                "Each time must be shorter than the total time en route.",
            ));
        }
        prev = Some(dur);
    }
}
