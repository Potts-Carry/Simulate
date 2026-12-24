//! Classification helpers for ICAO Annex 11 ATS routes, US/FAA airways, organized tracks, MTRs, and identifiers.

/// Returns `true` for US/FAA airways (`V`/`J`/`Q`/`T`/`TK`), ICAO Annex 11 global ATS routes,
/// and organized tracks (`NAT[A-Z]`, `TRK[A-Z0-9]{1,3}`).
///
/// Bare `K`/`U`/`S` + digits (e.g. `K70`, `K51`) and bare `N` + 1..=2 digits (e.g. `N51`, `N07`)
/// are intentionally excluded so FAA LIDs remain identifiers.
#[must_use]
pub(super) fn is_ats_airway(s: &str) -> bool {
    if !(2..=7).contains(&s.len()) || !s.is_ascii() {
        return false;
    }
    if is_organized_track(s) {
        return true;
    }
    if let Some(rest) = s.strip_prefix("TK") {
        return (1..=3).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit());
    }
    is_annex11_route(s)
}

fn is_organized_track(s: &str) -> bool {
    if s.len() == 4
        && s.starts_with("NAT")
        && s.as_bytes().get(3).is_some_and(u8::is_ascii_alphabetic)
    {
        return true;
    }
    (4..=6).contains(&s.len())
        && s.starts_with("TRK")
        && s.get(3..)
            .is_some_and(|r| r.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn is_annex11_route(s: &str) -> bool {
    let bytes = s.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    let (has_prefix, basic_letter, after_header) = if matches!(first, b'K' | b'U' | b'S')
        && bytes.get(1).is_some_and(|&b| is_basic_route_letter(b))
    {
        (true, *bytes.get(1).unwrap_or(&0), s.get(2..).unwrap_or(""))
    } else if is_basic_route_letter(first) {
        (false, first, s.get(1..).unwrap_or(""))
    } else {
        return false;
    };
    let digit_count = after_header.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&digit_count) {
        return false;
    }
    if !has_prefix && basic_letter == b'N' && digit_count < 3 {
        return false;
    }
    let suffix = after_header.get(digit_count..).unwrap_or("");
    suffix.is_empty()
        || (suffix.len() == 1
            && suffix
                .as_bytes()
                .first()
                .is_some_and(|&b| is_route_suffix(b)))
}

const fn is_basic_route_letter(b: u8) -> bool {
    matches!(
        b,
        b'A' | b'B'
            | b'G'
            | b'R'
            | b'L'
            | b'M'
            | b'N'
            | b'P'
            | b'H'
            | b'J'
            | b'V'
            | b'W'
            | b'Q'
            | b'T'
            | b'Y'
            | b'Z'
    )
}

const fn is_route_suffix(b: u8) -> bool {
    matches!(b, b'F' | b'G' | b'Y' | b'Z' | b'N' | b'S' | b'E' | b'W')
}

/// Returns `true` for Military Training Routes (`AR`/`IR`/`VR`/`SR` + 2..=4 alnum from a digit on).
///
/// The digit tells them from the fixes and procedures that start with the same letters, such as
/// `ARDEN` and `IRONS7`.
#[must_use]
pub(super) fn is_mtr(s: &str) -> bool {
    let Some(prefix) = s.get(0..2) else {
        return false;
    };
    let Some(rest) = s.get(2..) else {
        return false;
    };
    matches!(prefix, "AR" | "IR" | "VR" | "SR")
        && (2..=4).contains(&rest.len())
        && rest.starts_with(|c: char| c.is_ascii_digit())
        && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Returns `true` for 2..=5 alnum fixes/airports/navaids, or 3..=7 alpha-leading SID/STARs.
#[must_use]
pub(super) fn is_identifier_or_proc(s: &str) -> bool {
    if !s.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    let starts_alpha = s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    (2..=5).contains(&s.len()) || (starts_alpha && (3..=7).contains(&s.len()))
}
