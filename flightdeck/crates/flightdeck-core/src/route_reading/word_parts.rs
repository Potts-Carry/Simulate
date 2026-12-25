//! Takes one word of a route apart: the name in it, and what changes there.

use flightdeck_map::flight_plan::{
    FlightPlanWaypoint, WaypointAltitudeConstraint, parse_altitude_constraint,
};
use icao_fpl::icao::{CruisingLevel, RouteToken};

/// A word that tells how to fly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Instruction {
    /// `DCT`: fly straight to the next point.
    Direct,
    /// A change of rules or a stay at the point before.
    Change(String),
    /// `T`: the text stops at the point before.
    End,
}

/// One word of a route.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WordParts {
    /// Name of a point, an airway or a procedure.
    pub(super) name: String,
    /// The instruction, for a word that is one.
    pub(super) instruction: Option<Instruction>,
    /// Speed and level from the point on (`N0150A095`, or `C/M082F290F350` for a cruise climb).
    speed_level_change: Option<String>,
    /// Altitude at which the point is crossed.
    altitude: Option<WaypointAltitudeConstraint>,
    /// Whether the name is a position, which the route keeps as it is written.
    is_position: bool,
}

impl WordParts {
    /// Returns `None` when the altitude in the word cannot be read.
    pub(super) fn read(word: &str) -> Option<Self> {
        let word = word.trim().to_ascii_uppercase();
        let (body, altitude) = match word.split_once('@') {
            Some((body, "")) if !body.is_empty() => (body.trim(), None),
            Some((body, altitude)) if !body.trim().is_empty() => {
                (body.trim(), Some(parse_altitude_constraint(altitude)?))
            }
            _ => (word.as_str(), None),
        };
        let mut parts = Self {
            name: body.to_owned(),
            instruction: None,
            speed_level_change: None,
            altitude,
            is_position: false,
        };
        if let Ok(token) = RouteToken::parse(body) {
            parts.take(&token);
        }
        Some(parts)
    }

    fn take(&mut self, token: &RouteToken) {
        self.name = token.to_icao();
        match token {
            RouteToken::Direct => self.instruction = Some(Instruction::Direct),
            RouteToken::Truncated => self.instruction = Some(Instruction::End),
            RouteToken::FlightRuleChange(_) | RouteToken::Stay { .. } => {
                self.instruction = Some(Instruction::Change(token.to_icao()));
            }
            RouteToken::SpeedLevelChange {
                point,
                speed,
                level,
            } => {
                self.take(point);
                self.speed_level_change = Some(format!("{}{}", speed.to_icao(), level.to_icao()));
            }
            RouteToken::CruiseClimb {
                point,
                speed,
                lower_level,
                upper_level,
            } => {
                self.take(point);
                let upper = upper_level
                    .as_ref()
                    .map_or_else(|| "PLUS".to_owned(), CruisingLevel::to_icao);
                let (speed, lower) = (speed.to_icao(), lower_level.to_icao());
                self.speed_level_change = Some(format!("C/{speed}{lower}{upper}"));
            }
            RouteToken::Frd(_)
            | RouteToken::CrossingRadials { .. }
            | RouteToken::LatLonDegMin { .. }
            | RouteToken::LatLonOptMin { .. }
            | RouteToken::LatLonDms { .. } => self.is_position = true,
            RouteToken::Identifier(_) | RouteToken::Airway(_) | RouteToken::Mtr(_) => {}
        }
    }

    /// Whether the word is a name and nothing else. Only a point can have a speed, a level or an
    /// altitude.
    pub(super) const fn is_only_name(&self) -> bool {
        self.speed_level_change.is_none() && self.altitude.is_none()
    }

    /// Whether the name is a position, which the route keeps as it is written.
    pub(super) const fn is_position(&self) -> bool {
        self.is_position
    }

    /// Sets what changes at the point.
    pub(super) fn change(&self, point: &mut FlightPlanWaypoint) {
        if let Some(change) = &self.speed_level_change {
            point.speed_level_change = Some(change.clone());
        }
        if let Some(altitude) = self.altitude {
            point.altitude_constraint = altitude;
            point.altitude_constraint_tag = altitude.concise_label();
        }
    }
}
