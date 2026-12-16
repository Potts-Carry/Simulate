//! ICAO Item 15 Route of Flight parser, validator, and formatter (A-09..A-14).

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::location::{is_valid_frd_with_min_fix, valid_lat_lon_parts};
use crate::icao::speed_level::{CruisingLevel, CruisingSpeed};

/// One parsed element of an ICAO Item 15 Route of Flight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum RouteToken {
    /// Direct routing token (`DCT`).
    Direct,
    /// Airport, heliport, NAVAID, waypoint, or SID/STAR identifier (`2..=7` alnum).
    Identifier(String),
    /// 8–12 char degrees-and-minutes lat/lon (`aabb(A)(/)(c)ccdd(B)`), defaulting omitted hemispheres to `N`/`W` (A-09).
    LatLonDegMin {
        /// Canonical stored & outbound string with N/W defaults applied consistently.
        canonical: String,
    },
    /// 7–11 char degrees-with-optional-minutes lat/lon (`aa(bb)Accc(dd)B`), preserving presence/absence of minutes (A-10).
    LatLonOptMin {
        /// Exact uppercase representation preserving optional minutes.
        raw: String,
    },
    /// 8–11 char fix-radial-distance (`(A)(A)(A)AAaaabbb`, A-11).
    Frd(String),
    /// Victor or Jet airway (`Vd(d)(d)` or `Jd(d)(d)`, A-12).
    Airway(String),
    /// Military Training Route (`AR`/`IR`/`VR`/`SR` + 2..=4 alnum).
    Mtr(String),
    /// Combined speed and level change at a point (`<point>/<speed><level>`, A-14).
    SpeedLevelChange {
        /// Point token (identifier, 8–12 lat/lon, or 7–11 lat/lon).
        point: Box<RouteToken>,
        /// Cruising speed for the segment.
        speed: CruisingSpeed,
        /// Cruising level for the segment.
        level: CruisingLevel,
    },
}

impl RouteToken {
    /// Parses a single whitespace-delimited Item 15 route token.
    ///
    /// # Errors
    ///
    /// Returns a [`ValidationIssue`] describing why the token is invalid.
    pub fn parse(raw: &str) -> Result<Self, ValidationIssue> {
        let s = raw.trim().to_ascii_uppercase();
        if s.is_empty() {
            return Err(ValidationIssue::error(
                ValidationField::Route,
                "empty_route_token",
                "Route token cannot be empty.",
            ));
        }
        if s == "DCT" {
            return Ok(Self::Direct);
        }
        if let Some(change) = try_parse_speed_level_change(&s)? {
            return Ok(change);
        }
        if let Some(canonical) = parse_deg_min_latlon(&s) {
            return Ok(Self::LatLonDegMin { canonical });
        }
        if parse_opt_min_latlon(&s).is_some() {
            return Ok(Self::LatLonOptMin { raw: s });
        }
        if is_valid_frd_with_min_fix(&s, 2, 5) {
            return Ok(Self::Frd(s));
        }
        if is_vj_airway(&s) {
            return Ok(Self::Airway(s));
        }
        if is_mtr(&s) {
            return Ok(Self::Mtr(s));
        }
        if is_identifier_or_proc(&s) {
            return Ok(Self::Identifier(s));
        }
        Err(ValidationIssue::error(
            ValidationField::Route,
            "invalid_route_token",
            format!(
                "Route element '{s}' is not a valid ICAO waypoint, airway, procedure, coordinate, FRD, or speed/level change."
            ),
        ))
    }

    /// Canonical ICAO outbound token string.
    #[must_use]
    pub fn to_icao(&self) -> String {
        match self {
            Self::Direct => "DCT".to_owned(),
            Self::Identifier(s) | Self::Frd(s) | Self::Airway(s) | Self::Mtr(s) => s.clone(),
            Self::LatLonDegMin { canonical } => canonical.clone(),
            Self::LatLonOptMin { raw } => raw.clone(),
            Self::SpeedLevelChange {
                point,
                speed,
                level,
            } => format!("{}/{}{}", point.to_icao(), speed.to_icao(), level.to_icao()),
        }
    }

    /// Token string with `/<speed><level>` stripped for NavLog, Optimize, Evaluate, and Briefings (A-14).
    #[must_use]
    pub fn point_only_for_navlog(&self) -> String {
        match self {
            Self::SpeedLevelChange { point, .. } => point.to_icao(),
            _ => self.to_icao(),
        }
    }

    /// Returns `true` if the token is a fix/point (not `DCT`, airway, or MTR).
    #[must_use]
    pub const fn is_fix_or_point(&self) -> bool {
        matches!(
            self,
            Self::Identifier(_)
                | Self::LatLonDegMin { .. }
                | Self::LatLonOptMin { .. }
                | Self::Frd(_)
                | Self::SpeedLevelChange { .. }
        )
    }
}

impl fmt::Display for RouteToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_icao())
    }
}

/// Complete ICAO Item 15 Route of Flight (`2..=558` characters).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteField {
    /// Ordered sequence of validated route elements.
    pub tokens: Vec<RouteToken>,
}

impl RouteField {
    /// Parses and validates a space-separated ICAO Item 15 route string.
    ///
    /// # Errors
    ///
    /// Returns all validation issues discovered in the route.
    pub fn parse(raw: &str) -> Result<Self, Vec<ValidationIssue>> {
        let trimmed = raw.trim();
        let mut issues = Vec::new();
        if trimmed.len() < 2 || trimmed.len() > 558 {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "invalid_route_length",
                "Route of Flight (Item 15) must be between 2 and 558 characters.",
            ));
        }
        let mut tokens = Vec::new();
        for part in trimmed.split_whitespace() {
            match RouteToken::parse(part) {
                Ok(tok) => tokens.push(tok),
                Err(err) => issues.push(err),
            }
        }
        validate_mtr_brackets(&tokens, &mut issues);
        let field = Self { tokens };
        if field.to_icao().len() > 558 {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "route_exceeds_558_chars",
                "Normalized Route of Flight exceeds 558 characters.",
            ));
        }
        if issues.is_empty() {
            Ok(field)
        } else {
            Err(issues)
        }
    }

    /// Canonical outbound ICAO Item 15 route string.
    #[must_use]
    pub fn to_icao(&self) -> String {
        self.tokens
            .iter()
            .map(RouteToken::to_icao)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Route string with `/speed+level` changes stripped for NavLog/Briefing use (A-14).
    #[must_use]
    pub fn for_navlog_or_briefing(&self) -> String {
        let s = self
            .tokens
            .iter()
            .map(RouteToken::point_only_for_navlog)
            .collect::<Vec<_>>()
            .join(" ");
        if s.is_empty() { "DCT".to_owned() } else { s }
    }

    /// Number of non-`DCT` fix/point tokens in the route.
    #[must_use]
    pub fn fix_count(&self) -> usize {
        self.tokens.iter().filter(|t| t.is_fix_or_point()).count()
    }
}

fn validate_mtr_brackets(tokens: &[RouteToken], issues: &mut Vec<ValidationIssue>) {
    for (idx, tok) in tokens.iter().enumerate() {
        if let RouteToken::Mtr(mtr) = tok {
            let has_entry = idx > 0
                && tokens
                    .get(idx.saturating_sub(1))
                    .is_some_and(RouteToken::is_fix_or_point);
            let has_exit = tokens
                .get(idx.saturating_add(1))
                .is_some_and(RouteToken::is_fix_or_point);
            if !has_entry || !has_exit {
                issues.push(ValidationIssue::error(
                    ValidationField::Route,
                    "mtr_missing_entry_or_exit",
                    format!(
                        "Military Training Route '{mtr}' must have an entry fix before it and an exit fix after it."
                    ),
                ));
            }
        }
    }
}

fn try_parse_speed_level_change(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    if !s.contains('/') || parse_deg_min_latlon(s).is_some() {
        return Ok(None);
    }
    let mut best_split: Option<(&str, &str)> = None;
    for (idx, _) in s.match_indices('/') {
        let (Some(left), Some(right)) = (s.get(..idx), s.get(idx.saturating_add(1)..)) else {
            continue;
        };
        if looks_like_speed_level_suffix(right) {
            best_split = Some((left, right));
            break;
        }
    }
    if best_split.is_none() {
        return check_incomplete_speed_level(s);
    }
    let Some((left, right)) = best_split else {
        return Ok(None);
    };
    let point = RouteToken::parse(left)?;
    let is_point_kind = matches!(
        point,
        RouteToken::Identifier(_)
            | RouteToken::LatLonDegMin { .. }
            | RouteToken::LatLonOptMin { .. }
    );
    if !is_point_kind {
        return Err(ValidationIssue::error(
            ValidationField::Route,
            "invalid_speed_level_point",
            format!("Speed/level change point '{left}' must be a fix identifier or lat/lon."),
        ));
    }
    let speed_len = speed_prefix_len(right).unwrap_or(5);
    let (Some(speed_str), Some(level_str)) = (right.get(..speed_len), right.get(speed_len..))
    else {
        return Err(ValidationIssue::error(
            ValidationField::Route,
            "incomplete_speed_level_change",
            format!(
                "Speed/level change '{s}' must include both speed and level (e.g. MSN/N0150A095)."
            ),
        ));
    };
    if level_str.is_empty() {
        return Err(ValidationIssue::error(
            ValidationField::Route,
            "missing_level_in_change",
            format!(
                "Speed/level change '{s}' must include both speed and level even when only speed changes."
            ),
        ));
    }
    let speed = CruisingSpeed::parse(speed_str)?;
    let level = CruisingLevel::parse(level_str)?;
    Ok(Some(RouteToken::SpeedLevelChange {
        point: Box::new(point),
        speed,
        level,
    }))
}

fn speed_prefix_len(right: &str) -> Option<usize> {
    if right.starts_with('M')
        && right
            .get(1..4)
            .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(4);
    }
    if right.starts_with('N')
        && right
            .get(1..5)
            .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(5);
    }
    if right
        .get(0..4)
        .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some(4);
    }
    None
}

fn looks_like_speed_level_suffix(right: &str) -> bool {
    let Some(slen) = speed_prefix_len(right) else {
        return false;
    };
    let rest = right.get(slen..).unwrap_or("");
    rest.starts_with(['A', 'F', 'M', 'S', 'V'])
        || (rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn check_incomplete_speed_level(s: &str) -> Result<Option<RouteToken>, ValidationIssue> {
    let Some((_left, right)) = s.rsplit_once('/') else {
        return Ok(None);
    };
    if speed_prefix_len(right).is_some()
        || CruisingLevel::parse(right).is_ok()
        || (right.starts_with(['N', 'M']) && right.len() >= 2)
    {
        return Err(ValidationIssue::error(
            ValidationField::Route,
            "incomplete_speed_level_change",
            format!(
                "Speed/level change '{s}' must include both speed and level (e.g. MSN/N0150A095)."
            ),
        ));
    }
    Ok(None)
}

/// Parses 8–12 character degrees-and-minutes lat/lon `aabb(A)(/)(c)ccdd(B)` (audit A-09).
/// Defaults omitted latitude hemisphere to `N` and omitted longitude hemisphere to `W`.
#[must_use]
pub fn parse_deg_min_latlon(s: &str) -> Option<String> {
    if !(8..=12).contains(&s.len()) || !s.is_ascii() {
        return None;
    }
    let (lat_part, lon_part, has_slash) = if let Some((l, r)) = s.split_once('/') {
        (l, r, true)
    } else {
        let split = if s.get(4..5).is_some_and(|c| c == "N" || c == "S") {
            5
        } else {
            4
        };
        (s.get(..split)?, s.get(split..)?, false)
    };
    let (lat_deg_s, lat_min_s, lat_h) = parse_deg_min_lat(lat_part)?;
    let (lon_deg_s, lon_min_s, lon_h) = parse_deg_min_lon(lon_part)?;
    if !valid_lat_lon_parts(lat_deg_s, lat_min_s, lat_h, lon_deg_s, lon_min_s, lon_h) {
        return None;
    }
    let lat_c = lat_h as char;
    let lon_c = lon_h as char;
    if has_slash {
        Some(format!(
            "{lat_deg_s}{lat_min_s}{lat_c}/{lon_deg_s}{lon_min_s}{lon_c}"
        ))
    } else {
        Some(format!(
            "{lat_deg_s}{lat_min_s}{lat_c}{lon_deg_s}{lon_min_s}{lon_c}"
        ))
    }
}

fn parse_deg_min_lat(part: &str) -> Option<(&str, &str, u8)> {
    match part.len() {
        4 if part.bytes().all(|b| b.is_ascii_digit()) => {
            Some((part.get(0..2)?, part.get(2..4)?, b'N'))
        }
        5 => {
            let h = *part.as_bytes().get(4)?;
            let nums = part.get(0..4)?;
            if nums.bytes().all(|b| b.is_ascii_digit()) && matches!(h, b'N' | b'S') {
                Some((part.get(0..2)?, part.get(2..4)?, h))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_deg_min_lon(part: &str) -> Option<(&str, &str, u8)> {
    let last = *part.as_bytes().last()?;
    let (digits, hemi) = if matches!(last, b'E' | b'W') {
        (part.get(..part.len().saturating_sub(1))?, last)
    } else {
        (part, b'W')
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match digits.len() {
        4 => Some((digits.get(0..2)?, digits.get(2..4)?, hemi)),
        5 => Some((digits.get(0..3)?, digits.get(3..5)?, hemi)),
        _ => None,
    }
}

/// Parses 7–11 character `aa(bb)Accc(dd)B` (audit A-10), preserving presence/absence of minutes.
#[must_use]
pub fn parse_opt_min_latlon(s: &str) -> Option<()> {
    if !(7..=11).contains(&s.len()) || !s.is_ascii() || s.contains('/') {
        return None;
    }
    let lat_hemi_idx = s.find(['N', 'S'])?;
    if lat_hemi_idx != 2 && lat_hemi_idx != 4 {
        return None;
    }
    let lat_hemi = *s.as_bytes().get(lat_hemi_idx)?;
    let lat_digits = s.get(..lat_hemi_idx)?;
    let lon_part = s.get(lat_hemi_idx.saturating_add(1)..)?;
    let lon_hemi = *lon_part.as_bytes().last()?;
    if !matches!(lon_hemi, b'E' | b'W') {
        return None;
    }
    let lon_digits = lon_part.get(..lon_part.len().saturating_sub(1))?;
    if lon_digits.len() != 3 && lon_digits.len() != 5 {
        return None;
    }
    let lat_deg_s = lat_digits.get(0..2)?;
    let lat_min_s = lat_digits.get(2..4).unwrap_or("00");
    let lon_deg_s = lon_digits.get(0..3)?;
    let lon_min_s = lon_digits.get(3..5).unwrap_or("00");
    if valid_lat_lon_parts(
        lat_deg_s, lat_min_s, lat_hemi, lon_deg_s, lon_min_s, lon_hemi,
    ) {
        Some(())
    } else {
        None
    }
}

fn is_vj_airway(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return false;
    };
    let Some(rest) = s.get(1..) else {
        return false;
    };
    matches!(first, 'V' | 'J')
        && (1..=3).contains(&rest.len())
        && rest.bytes().all(|b| b.is_ascii_digit())
}

fn is_mtr(s: &str) -> bool {
    let Some(prefix) = s.get(0..2) else {
        return false;
    };
    let Some(rest) = s.get(2..) else {
        return false;
    };
    matches!(prefix, "AR" | "IR" | "VR" | "SR")
        && (2..=4).contains(&rest.len())
        && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn is_identifier_or_proc(s: &str) -> bool {
    if !s.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    let starts_alpha = s
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic());
    // 2..=5 alnum fixes/airports/navaids, or 3..=7 alnum SID/STAR starting with a letter.
    (2..=5).contains(&s.len()) || (starts_alpha && (3..=7).contains(&s.len()))
}
