//! ICAO Item 15 Route of Flight parser, validator, and formatter (A-09..A-14, Doc 4444).

mod airway;
mod direct_legs;
mod parse;

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::location::is_valid_frd_with_min_fix;
use crate::icao::speed_level::{CruisingLevel, CruisingSpeed};

use airway::{is_ats_airway, is_identifier_or_proc, is_mtr};
pub(crate) use direct_legs::is_procedure_name;
use parse::{
    parse_crossing_radials, try_parse_cruise_climb, try_parse_speed_level_change, try_parse_stay,
};
pub use parse::{parse_deg_min_latlon, parse_dms_latlon, parse_opt_min_latlon};

/// ICAO Doc 4444 Item 15 flight-rule / traffic-type change indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RouteRuleIndicator {
    /// Switch to Visual Flight Rules (`VFR`).
    #[serde(rename = "VFR")]
    Vfr,
    /// Switch to Instrument Flight Rules (`IFR`).
    #[serde(rename = "IFR")]
    Ifr,
    /// General Air Traffic (`GAT`).
    #[serde(rename = "GAT")]
    Gat,
    /// Operational Air Traffic (`OAT`).
    #[serde(rename = "OAT")]
    Oat,
    /// IFPS re-route / flight-plan processing start (`IFPSTART`).
    #[serde(rename = "IFPSTART")]
    IfpStart,
    /// IFPS re-route / flight-plan processing stop (`IFPSTOP`).
    #[serde(rename = "IFPSTOP")]
    IfpStop,
}

impl RouteRuleIndicator {
    /// Canonical uppercase ICAO indicator string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vfr => "VFR",
            Self::Ifr => "IFR",
            Self::Gat => "GAT",
            Self::Oat => "OAT",
            Self::IfpStart => "IFPSTART",
            Self::IfpStop => "IFPSTOP",
        }
    }

    /// Parses an ICAO Item 15 rule indicator case-insensitively.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "VFR" => Some(Self::Vfr),
            "IFR" => Some(Self::Ifr),
            "GAT" => Some(Self::Gat),
            "OAT" => Some(Self::Oat),
            "IFPSTART" => Some(Self::IfpStart),
            "IFPSTOP" => Some(Self::IfpStop),
            _ => None,
        }
    }
}

impl fmt::Display for RouteRuleIndicator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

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
    /// 15-char degrees-minutes-seconds lat/lon (`DDMMSS[N|S]DDDMMSS[E|W]`).
    LatLonDms {
        /// Exact uppercase 15-character DMS representation.
        raw: String,
    },
    /// 8–11 char fix-radial-distance (`(A)(A)(A)AAaaabbb`, A-11).
    Frd(String),
    /// Intersection of two navaid radials (`<fix1><radial1>/<fix2><radial2>` or `*`).
    CrossingRadials {
        /// First fix identifier (`2..=5` alnum, at least one letter).
        fix1: String,
        /// First magnetic radial (`001..=360`).
        radial1: u16,
        /// Second fix identifier (`2..=5` alnum, at least one letter).
        fix2: String,
        /// Second magnetic radial (`001..=360`).
        radial2: u16,
        /// Separator preserved verbatim (`/` or `*`).
        separator: char,
    },
    /// US/FAA, ICAO Annex 11 ATS route, or organized track (`V3`, `J80`, `Q75`, `UL612`, `NATA`, `N480`).
    Airway(String),
    /// Military Training Route (`AR`/`IR`/`VR`/`SR` + 2..=4 alnum from a digit on), or an airway with
    /// such a name, as `AR11`.
    Mtr(String),
    /// Combined speed and level change at a point (`<point>/<speed><level>`, A-14).
    SpeedLevelChange {
        /// Point token (identifier, coordinate, FRD, or crossing radials).
        point: Box<RouteToken>,
        /// Cruising speed for the segment.
        speed: CruisingSpeed,
        /// Cruising level for the segment.
        level: CruisingLevel,
    },
    /// Cruise climb (`C/<point>/<speed><lower><upper|PLUS>`).
    CruiseClimb {
        /// Point token where cruise climb commences.
        point: Box<RouteToken>,
        /// Cruising speed during cruise climb.
        speed: CruisingSpeed,
        /// Lower cruising level bound.
        lower_level: CruisingLevel,
        /// Optional upper cruising level (`None` formats as `PLUS`).
        upper_level: Option<CruisingLevel>,
    },
    /// Flight rule or traffic type change indicator (`VFR`, `IFR`, `GAT`, `OAT`, `IFPSTART`, `IFPSTOP`).
    FlightRuleChange(RouteRuleIndicator),
    /// Enroute stay / delay indicator (`STAY1/0030`..`STAY9/2359`).
    Stay {
        /// Stay index (`1..=9`).
        index: u8,
        /// Stay duration formatted as 4-digit `HHMM` (`0001..=2359`).
        duration_hhmm: String,
    },
    /// The route is truncated at the point before (`T`, Doc 4444 Appendix 3, field 15 c5).
    Truncated,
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
        match s.as_str() {
            "DCT" => return Ok(Self::Direct),
            "T" => return Ok(Self::Truncated),
            _ => {}
        }
        if let Some(climb) = try_parse_cruise_climb(&s)? {
            return Ok(climb);
        }
        if let Some(stay) = try_parse_stay(&s)? {
            return Ok(stay);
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
        if parse_dms_latlon(&s).is_some() {
            return Ok(Self::LatLonDms { raw: s });
        }
        if let Some((fix1, radial1, fix2, radial2, separator)) = parse_crossing_radials(&s) {
            return Ok(Self::CrossingRadials {
                fix1,
                radial1,
                fix2,
                radial2,
                separator,
            });
        }
        if is_valid_frd_with_min_fix(&s, 2, 5) {
            return Ok(Self::Frd(s));
        }
        if let Some(ind) = RouteRuleIndicator::parse(&s) {
            return Ok(Self::FlightRuleChange(ind));
        }
        if is_mtr(&s) {
            return Ok(Self::Mtr(s));
        }
        if is_ats_airway(&s) {
            return Ok(Self::Airway(s));
        }
        if is_identifier_or_proc(&s) {
            return Ok(Self::Identifier(s));
        }
        Err(ValidationIssue::error(
            ValidationField::Route,
            "invalid_route_token",
            format!(
                "'{s}' is not a fix, airway, procedure or coordinate, nor a change of speed, altitude or rules."
            ),
        ))
    }

    /// Canonical ICAO outbound token string.
    #[must_use]
    pub fn to_icao(&self) -> String {
        match self {
            Self::Direct => "DCT".to_owned(),
            Self::Truncated => "T".to_owned(),
            Self::Identifier(s) | Self::Frd(s) | Self::Airway(s) | Self::Mtr(s) => s.clone(),
            Self::LatLonDegMin { canonical } => canonical.clone(),
            Self::LatLonOptMin { raw } | Self::LatLonDms { raw } => raw.clone(),
            Self::CrossingRadials {
                fix1,
                radial1,
                fix2,
                radial2,
                separator,
            } => format!("{fix1}{radial1:03}{separator}{fix2}{radial2:03}"),
            Self::SpeedLevelChange {
                point,
                speed,
                level,
            } => format!("{}/{}{}", point.to_icao(), speed.to_icao(), level.to_icao()),
            Self::CruiseClimb {
                point,
                speed,
                lower_level,
                upper_level,
            } => {
                let upper = upper_level
                    .as_ref()
                    .map_or_else(|| "PLUS".to_owned(), CruisingLevel::to_icao);
                format!(
                    "C/{}/{}{}{}",
                    point.to_icao(),
                    speed.to_icao(),
                    lower_level.to_icao(),
                    upper
                )
            }
            Self::FlightRuleChange(ind) => ind.as_str().to_owned(),
            Self::Stay {
                index,
                duration_hhmm,
            } => format!("STAY{index}/{duration_hhmm}"),
        }
    }

    /// Token string with `/<speed><level>` and cruise-climb envelopes stripped for NavLog and Briefings (A-14).
    #[must_use]
    pub fn point_only_for_navlog(&self) -> String {
        match self {
            Self::SpeedLevelChange { point, .. } | Self::CruiseClimb { point, .. } => {
                point.to_icao()
            }
            _ => self.to_icao(),
        }
    }

    /// Every level the token asks for.
    pub fn levels(&self) -> impl Iterator<Item = CruisingLevel> {
        let (first, second) = match self {
            Self::SpeedLevelChange { level, .. } => (Some(*level), None),
            Self::CruiseClimb {
                lower_level,
                upper_level,
                ..
            } => (Some(*lower_level), *upper_level),
            _ => (None, None),
        };
        first.into_iter().chain(second)
    }

    /// Returns `true` if the token is a fix/point (not `DCT`, airway, MTR, rule indicator, or `STAY`).
    #[must_use]
    pub const fn is_fix_or_point(&self) -> bool {
        matches!(
            self,
            Self::Identifier(_)
                | Self::LatLonDegMin { .. }
                | Self::LatLonOptMin { .. }
                | Self::LatLonDms { .. }
                | Self::Frd(_)
                | Self::CrossingRadials { .. }
                | Self::SpeedLevelChange { .. }
                | Self::CruiseClimb { .. }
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
        if trimmed.is_empty() {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "missing_route",
                "Enter the route, or DCT to fly direct.",
            ));
        } else if trimmed.len() < 2 || trimmed.len() > 558 {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "invalid_route_length",
                "The route must have 2 to 558 characters.",
            ));
        }
        let mut tokens = Vec::new();
        for part in trimmed.split_whitespace() {
            match RouteToken::parse(part) {
                Ok(tok) => tokens.push(tok),
                Err(err) => issues.push(err),
            }
        }
        validate_truncation(&tokens, &mut issues);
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

    /// Canonical spelling of the route as it is written.
    #[must_use]
    pub fn to_icao(&self) -> String {
        self.tokens
            .iter()
            .map(RouteToken::to_icao)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Route string with `/speed+level`, cruise climbs, rule indicators, and `STAY` stripped for NavLog/Briefing use (A-14).
    #[must_use]
    pub fn for_navlog_or_briefing(&self) -> String {
        let s = self
            .tokens
            .iter()
            .filter(|t| {
                !matches!(
                    t,
                    RouteToken::FlightRuleChange(_)
                        | RouteToken::Stay { .. }
                        | RouteToken::Truncated
                )
            })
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

/// `T` ends the route at the point it follows.
fn validate_truncation(tokens: &[RouteToken], issues: &mut Vec<ValidationIssue>) {
    let Some(at) = tokens.iter().position(|t| *t == RouteToken::Truncated) else {
        return;
    };
    let follows_a_point = at
        .checked_sub(1)
        .and_then(|before| tokens.get(before))
        .is_some_and(RouteToken::is_fix_or_point);
    if !follows_a_point || at.saturating_add(1) != tokens.len() {
        issues.push(ValidationIssue::error(
            ValidationField::Route,
            "misplaced_truncation",
            "T ends a route that is cut off at the point before it, so nothing may follow it.",
        ));
    }
}
