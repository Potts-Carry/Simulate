//! Unified single-source-of-truth route slots, alternate route plans, and navigation extensions on [`FlightPlanRecord`].

use serde::{Deserialize, Serialize};

use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed};
use crate::plan::{FlightPlanRecord, StandbySlotSource};

/// Identifies which route slot inside a [`FlightPlanRecord`] is being resolved or edited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanSlotId {
    /// Active filed or draft flight-plan route.
    #[default]
    Active,
    /// Staged standby / preview route slot.
    Standby,
    /// First alternate route plan (`plan.destination -> plan.alternate_1`).
    Alternate1,
    /// Second alternate route plan (`plan.destination -> plan.alternate_2`).
    Alternate2,
}

/// Optional route details for Item 16 Alternate 1 or Alternate 2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternateRoutePlan {
    /// Alternate aerodrome or point destination.
    pub destination: AerodromeLocation,
    /// Item 15 route text from primary destination to this alternate (empty treated as `DCT`).
    #[serde(default)]
    pub route_raw: String,
    /// Optional cruising level override for the alternate leg.
    #[serde(default)]
    pub cruising_level: Option<CruisingLevel>,
    /// Optional cruising speed override for the alternate leg.
    #[serde(default)]
    pub cruising_speed: Option<CruisingSpeed>,
}

impl AlternateRoutePlan {
    /// A direct flight to `destination` with the cruise of the plan.
    #[must_use]
    pub const fn direct_to(destination: AerodromeLocation) -> Self {
        Self {
            destination,
            route_raw: String::new(),
            cruising_level: None,
            cruising_speed: None,
        }
    }
}

/// Serialized procedure selection intent (SID, STAR, or Approach) stored in [`PlanNavExtensions`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcedureIntent {
    /// Aerodrome identifier hosting the procedure.
    pub airport_ident: String,
    /// Procedure identifier (e.g. `PORTT4`, `LENDY6`, `I22L`).
    pub procedure_ident: String,
    /// Selected runway transition, if any.
    #[serde(default)]
    pub runway_transition: Option<String>,
    /// Selected enroute or approach transition, if any.
    #[serde(default)]
    pub enroute_transition: Option<String>,
    /// True when vectors-to-final mode is active for an approach.
    #[serde(default)]
    pub is_vectors_to_final: bool,
    /// True when missed-approach legs should be included.
    #[serde(default)]
    pub include_missed_approach: bool,
}

/// A position to about a centimetre, for a point whose Item 15 text has whole minutes only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactPosition {
    /// Latitude in units of 1e-7 degrees.
    pub latitude_e7: i32,
    /// East-positive longitude in units of 1e-7 degrees.
    pub longitude_e7: i32,
}

/// What the ICAO route text cannot say about one waypoint, stored alongside the plan.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointNavOverride {
    /// Item 15 text of the waypoint this override attaches to.
    pub ident: String,
    /// Which waypoint of that text it is, counted from zero, when a route returns to a point.
    #[serde(default)]
    pub occurrence: u32,
    /// Optional raw altitude constraint string (e.g. `AT 5000`, `AT_OR_ABOVE 3000`).
    #[serde(default)]
    pub altitude_constraint_raw: Option<String>,
    /// True when the waypoint is treated as a fly-over fix.
    #[serde(default)]
    pub fly_over: bool,
    /// Optional turn direction hint (`"Left"` or `"Right"`).
    #[serde(default)]
    pub turn_direction: Option<String>,
    /// Time the pilot wants to cross the waypoint, in seconds since the Unix epoch.
    #[serde(default)]
    pub tot_utc_s: Option<i64>,
    /// Position of a coordinate waypoint before it was rounded for Item 15.
    #[serde(default)]
    pub exact_position: Option<ExactPosition>,
    /// Identifier shown for a coordinate waypoint.
    #[serde(default)]
    pub label: Option<String>,
    /// Description shown for a coordinate waypoint.
    #[serde(default)]
    pub name: Option<String>,
}

/// Non-ICAO FMS/navigation metadata persisted alongside a [`FlightPlanRecord`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanNavExtensions {
    /// Selected destination runway identifier, if any.
    #[serde(default)]
    pub destination_runway: Option<String>,
    /// Selected SID procedure intent, if any.
    #[serde(default)]
    pub sid: Option<ProcedureIntent>,
    /// Selected STAR procedure intent, if any.
    #[serde(default)]
    pub star: Option<ProcedureIntent>,
    /// Selected instrument approach procedure intent, if any.
    #[serde(default)]
    pub approach: Option<ProcedureIntent>,
    /// Per-waypoint altitude, fly-over, and turn overrides.
    #[serde(default)]
    pub waypoint_overrides: Vec<WaypointNavOverride>,
}

/// Resolved route specification for one [`PlanSlotId`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteSlotSpec {
    /// Slot identifier this spec was resolved from.
    pub slot: PlanSlotId,
    /// Departure aerodrome/point for this slot.
    pub departure: Option<AerodromeLocation>,
    /// Item 15 route text for this slot.
    pub route_raw: String,
    /// Destination aerodrome/point for this slot.
    pub destination: Option<AerodromeLocation>,
    /// Effective cruising speed for this slot.
    pub cruising_speed: CruisingSpeed,
    /// Effective cruising level for this slot.
    pub cruising_level: CruisingLevel,
}

impl FlightPlanRecord {
    /// Resolves the effective [`RouteSlotSpec`] for `slot` without mutating the record.
    #[must_use]
    pub fn route_spec_for_slot(&self, slot: PlanSlotId) -> Option<RouteSlotSpec> {
        match slot {
            PlanSlotId::Active => Some(RouteSlotSpec {
                slot,
                departure: self.plan.departure.clone(),
                route_raw: self.plan.route_raw.clone(),
                destination: self.plan.destination.clone(),
                cruising_speed: self.plan.cruising_speed,
                cruising_level: self.plan.cruising_level,
            }),
            PlanSlotId::Standby => self.standby.as_ref().map(|s| RouteSlotSpec {
                slot,
                departure: s.plan.departure.clone(),
                route_raw: s.plan.route_raw.clone(),
                destination: s.plan.destination.clone(),
                cruising_speed: s.plan.cruising_speed,
                cruising_level: s.plan.cruising_level,
            }),
            PlanSlotId::Alternate1 => self.resolve_alternate_slot(
                slot,
                self.alternate_1_route.as_ref(),
                self.plan.alternate_1.as_ref(),
            ),
            PlanSlotId::Alternate2 => self.resolve_alternate_slot(
                slot,
                self.alternate_2_route.as_ref(),
                self.plan.alternate_2.as_ref(),
            ),
        }
    }

    fn resolve_alternate_slot(
        &self,
        slot: PlanSlotId,
        route: Option<&AlternateRoutePlan>,
        fallback_dest: Option<&AerodromeLocation>,
    ) -> Option<RouteSlotSpec> {
        if let Some(alt) = route {
            let trimmed = alt.route_raw.trim();
            let route_raw = if trimmed.is_empty() {
                "DCT".to_owned()
            } else {
                trimmed.to_owned()
            };
            return Some(RouteSlotSpec {
                slot,
                departure: self.plan.destination.clone(),
                route_raw,
                destination: Some(alt.destination.clone()),
                cruising_speed: alt.cruising_speed.unwrap_or(self.plan.cruising_speed),
                cruising_level: alt.cruising_level.unwrap_or(self.plan.cruising_level),
            });
        }
        fallback_dest.map(|dest| RouteSlotSpec {
            slot,
            departure: self.plan.destination.clone(),
            route_raw: "DCT".to_owned(),
            destination: Some(dest.clone()),
            cruising_speed: self.plan.cruising_speed,
            cruising_level: self.plan.cruising_level,
        })
    }

    /// Stages a diversion to `Alternate1` or `Alternate2` in `self.standby` WITHOUT overwriting `self.plan`.
    ///
    /// Defaults to a ground preflight diversion (`Destination → Alternate`).
    #[must_use]
    pub fn divert_to_alternate(&self, slot: PlanSlotId, now_unix: i64) -> Self {
        self.divert_to_alternate_from(slot, None, now_unix)
    }

    /// Stages a diversion to `Alternate1` or `Alternate2` in `self.standby` WITHOUT overwriting `self.plan`.
    ///
    /// When `from_ppos` is `Some(coord)` (airborne), parses the ICAO coordinate (`DDMMNDDDMMW`)
    /// into `standby_plan.departure`, sets label `"Divert PPOS → {dest}"`, and attaches an
    /// airborne diversion note. When `None` (ground preflight), sets `standby_plan.departure` to
    /// `self.plan.destination` (never the original departure) with label `"Divert Dest → {dest}"`.
    #[must_use]
    pub fn divert_to_alternate_from(
        &self,
        slot: PlanSlotId,
        from_ppos: Option<&str>,
        now_unix: i64,
    ) -> Self {
        if !matches!(slot, PlanSlotId::Alternate1 | PlanSlotId::Alternate2) {
            return self.clone();
        }
        let Some(spec) = self.route_spec_for_slot(slot) else {
            return self.clone();
        };
        let mut standby_plan = self.plan.clone();
        let dest_label = spec
            .destination
            .as_ref()
            .map_or("—", AerodromeLocation::as_str);
        standby_plan.destination = spec.destination.clone();
        let trimmed = spec.route_raw.trim();
        standby_plan.route_raw = if trimmed.is_empty() {
            "DCT".to_owned()
        } else {
            trimmed.to_owned()
        };
        standby_plan.cruising_speed = spec.cruising_speed;
        standby_plan.cruising_level = spec.cruising_level;
        let trimmed_ppos = from_ppos.map(str::trim).filter(|s| !s.is_empty());
        let (label, note) = if let Some(coord) = trimmed_ppos {
            standby_plan.departure = AerodromeLocation::parse(coord).ok();
            (
                format!("Divert PPOS → {dest_label}"),
                Some("Airborne diversion from present position".to_owned()),
            )
        } else {
            standby_plan.departure = self.plan.destination.clone();
            (format!("Divert Dest → {dest_label}"), None)
        };
        self.stage_standby_plan(
            standby_plan,
            StandbySlotSource::PilotDraft,
            label,
            note,
            now_unix,
        )
    }
}
