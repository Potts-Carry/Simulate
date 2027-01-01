//! Complete ICAO flight plan model, draft provenance (A-15), and external sync reconciliation (D-01..D-03).

mod aircraft;
pub mod airways;
pub mod ats_message;
mod changes;
pub mod cruise;
pub mod dc_frz_call;
pub mod extensions;
pub mod imported_flight;
pub mod merge;
pub mod standby;
#[cfg(test)]
pub(crate) mod test_records;
pub mod time_util;

use serde::{Deserialize, Serialize};

use crate::error::FplError;
use crate::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, Field18, FlightRules, FlightType,
    Item7AircraftId, RouteField, SupplementaryInfo,
};
use crate::identity::{PilotContact, PilotProfile, UserId};
use crate::lifecycle::{ArtccCutoffGroup, FiledPlanMeta, FilingState};
use crate::traits::FlightPlanAircraft;
use crate::vehicle::{
    AircraftTypeDesignator, ComNavEquipment, SurveillanceEquipment, VehicleId,
    WakeTurbulenceCategory,
};

pub use airways::{RouteData, no_airways};
pub use ats_message::AtsFlightPlanMessage;
pub use cruise::{PlannedCruise, WrittenCruise};
pub use dc_frz_call::DcFrzCall;
pub use extensions::{
    AlternateRoutePlan, ExactPosition, PlanNavExtensions, PlanSlotId, ProcedureIntent,
    RouteSlotSpec, WaypointNavOverride,
};
pub use imported_flight::{ImportedAlternates, ImportedFlight};
use merge::merge_local_on_remote;
pub use standby::{StandbyPlanSlot, StandbySlotSource};
use time_util::{DOF_LEAD_THRESHOLD_SECS, parse_local_mmddyyyy_hhmm, unix_to_civil};

/// Unique flight-plan record identifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlanId(String);

impl PlanId {
    /// Creates a validated [`PlanId`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `raw` trims to empty.
    pub fn new(raw: impl Into<String>) -> Result<Self, String> {
        let trimmed = raw.into().trim().to_owned();
        if trimmed.is_empty() {
            return Err("Flight plan identifier must not be empty.".to_owned());
        }
        Ok(Self(trimmed))
    }

    /// Returns the raw identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn unchecked(raw: &str) -> Self {
        Self(raw.to_owned())
    }
}

/// Departure date/time stored in UTC along with the user's selected departure time zone (B-06).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureSchedule {
    /// Canonical UTC UNIX epoch seconds (`None` until the pilot enters or selects a departure time).
    pub departure_utc_unix: Option<i64>,
    /// Selected time zone offset from UTC in minutes (e.g. `-300` for EST, `0` for UTC/Zulu).
    pub tz_offset_minutes: i32,
    /// Human-readable time zone identifier (`"UTC"`, `"America/New_York"`, etc.).
    pub tz_label: String,
}

impl DepartureSchedule {
    /// Populates from `MM/DD/YYYY` + `HHMM` in the selected local time zone (audit B-06).
    ///
    /// # Errors
    ///
    /// Returns an error if the date/time strings are malformed.
    pub fn from_local(
        date_mmddyyyy: &str,
        hhmm: &str,
        tz_offset_minutes: i32,
        tz_label: impl Into<String>,
    ) -> Result<Self, FplError> {
        let utc = parse_local_mmddyyyy_hhmm(date_mmddyyyy, hhmm, tz_offset_minutes)
            .map_err(|issue| FplError::from_issues(vec![issue]))?;
        Ok(Self {
            departure_utc_unix: Some(utc),
            tz_offset_minutes,
            tz_label: tz_label.into(),
        })
    }

    /// Populates departure `minutes` (1..=120) from `now_unix` ("Apply Minutes From Now").
    #[must_use]
    pub fn from_minutes_from_now(
        now_unix: i64,
        minutes: u16,
        tz_offset_minutes: i32,
        tz_label: impl Into<String>,
    ) -> Self {
        let clamped = i64::from(minutes.clamp(1, 120));
        Self {
            departure_utc_unix: Some(now_unix.saturating_add(clamped * 60)),
            tz_offset_minutes,
            tz_label: tz_label.into(),
        }
    }

    /// Formats the local `MM/DD/YYYY` date and `HHMM` time in `tz_offset_minutes`.
    #[must_use]
    pub fn local_mmddyyyy_hhmm(&self) -> Option<(String, String)> {
        let utc = self.departure_utc_unix?;
        let dt = unix_to_civil(utc, self.tz_offset_minutes);
        Some((dt.format_mm_dd_yyyy(), dt.format_hhmm()))
    }

    /// Formats Zulu `HHMM` and `YYYY-MM-DDTHH:MM:SSZ` strings.
    #[must_use]
    pub fn zulu_hhmm_and_iso(&self) -> Option<(String, String)> {
        let utc = self.departure_utc_unix?;
        let dt = unix_to_civil(utc, 0);
        Some((dt.format_hhmm(), dt.format_iso_utc()))
    }

    /// Derives `DOF/YYMMDD` automatically when departure is > 22.5 hours ahead of `now_unix`.
    #[must_use]
    pub fn derived_dof_if_needed(&self, now_unix: i64) -> Option<String> {
        let utc = self.departure_utc_unix?;
        if utc.saturating_sub(now_unix) > DOF_LEAD_THRESHOLD_SECS {
            Some(unix_to_civil(utc, 0).format_yymmdd())
        } else {
            None
        }
    }
}

/// Complete ICAO flight plan payload (Items 7–19 + `pilotData`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IcaoFlightPlan {
    /// Item 7 Aircraft ID (registration or callsign + registration).
    pub aircraft_id: Item7AircraftId,
    /// Item 8 Flight Rules (`VFR` or `IFR`).
    pub flight_rules: FlightRules,
    /// Item 8 optional Flight Type (`S`, `N`, `G`, `M`, `D`, `X`).
    pub flight_type: Option<FlightType>,
    /// Item 9 Number of Aircraft (`1..=99`, default `1`).
    pub aircraft_count: u8,
    /// Item 9 Aircraft Type (`C172` or `ZZZZ` + `TYP/`).
    pub aircraft_type: AircraftTypeDesignator,
    /// Item 9 Wake Turbulence (`L`, `M`, `H`).
    pub wake_turbulence: WakeTurbulenceCategory,
    /// Item 10a Com/Nav Equipment.
    pub equipment_10a: ComNavEquipment,
    /// Item 10b Surveillance Equipment.
    pub surveillance_10b: SurveillanceEquipment,
    /// Item 13 Departure Aerodrome/Point (`None` until pilot specifies — no silent default, A-15).
    pub departure: Option<AerodromeLocation>,
    /// Item 13 Departure Date & Time.
    pub departure_schedule: DepartureSchedule,
    /// Item 15 Cruising Speed.
    pub cruising_speed: CruisingSpeed,
    /// Item 15 Cruising Level.
    pub cruising_level: CruisingLevel,
    /// Item 15 Route of Flight raw text (preserved cleanly for all A-09..A-14 formats).
    pub route_raw: String,
    /// Item 16 Destination Aerodrome/Point (`None` until pilot specifies).
    pub destination: Option<AerodromeLocation>,
    /// Item 16 Total Estimated Elapsed Time (`HHMM`).
    pub total_eet: Option<DurationHm>,
    /// Optional ETA (`HHMM` or UNIX seconds) required if `total_eet == 0000`.
    pub eta_utc_unix: Option<i64>,
    /// Item 16 Alternate 1.
    pub alternate_1: Option<AerodromeLocation>,
    /// Item 16 Alternate 2.
    pub alternate_2: Option<AerodromeLocation>,
    /// Item 18 Other Information.
    pub field18: Field18,
    /// Item 19 Supplementary Information & SAR gear.
    pub supplementary: SupplementaryInfo,
    /// Pilot Contact Information (`pilotData`, H-01).
    pub pilot_data: PilotContact,
    /// Optional explicit ARTCC cutoff group (populated from NASR facility metadata or relay).
    #[serde(default)]
    pub artcc_cutoff_override: Option<ArtccCutoffGroup>,
}

impl IcaoFlightPlan {
    /// Builds an initial plan pre-populated ONLY from `aircraft` and `pilot` (audit A-15).
    /// Departure, destination, route, and EET remain empty until entered by the pilot.
    #[must_use]
    pub fn from_sources(aircraft: &dyn FlightPlanAircraft, pilot: &PilotProfile) -> Self {
        let (speed, level, rules) = aircraft.default_cruise();
        let mut field18 = aircraft
            .field18_defaults()
            .to_field18(aircraft.vehicle_identity());
        let aircraft_id = match aircraft.default_callsign() {
            Some(cs) if !cs.trim().is_empty() => {
                field18.reg = Some(aircraft.registration().to_owned());
                Item7AircraftId::Callsign {
                    callsign: cs.to_owned(),
                    registration: Some(aircraft.registration().to_owned()),
                }
            }
            _ => Item7AircraftId::Registration(aircraft.registration().to_owned()),
        };
        let mut contact = pilot.contact.clone();
        if let Some(ac_base) = aircraft.vehicle_home_base()
            && !ac_base.trim().is_empty()
        {
            contact.home_base = ac_base.to_owned();
        }
        let mut supplementary = SupplementaryInfo::from_vehicle_sar(aircraft.appearance_and_sar());
        supplementary.fuel_endurance = aircraft.estimated_endurance(None);
        supplementary.pilot_in_command = contact.format_pic();

        Self {
            aircraft_id,
            flight_rules: rules,
            flight_type: None,
            aircraft_count: 1,
            aircraft_type: aircraft.aircraft_type().clone(),
            wake_turbulence: aircraft.wake_turbulence(),
            equipment_10a: aircraft.equipment_10a(),
            surveillance_10b: aircraft.surveillance_10b(),
            departure: None,
            departure_schedule: DepartureSchedule {
                departure_utc_unix: None,
                tz_offset_minutes: pilot.preferred_tz_offset_minutes,
                tz_label: pilot.preferred_tz_label.clone(),
            },
            cruising_speed: speed,
            cruising_level: level,
            route_raw: String::new(),
            destination: None,
            total_eet: None,
            eta_utc_unix: None,
            alternate_1: None,
            alternate_2: None,
            field18,
            supplementary,
            pilot_data: contact,
            artcc_cutoff_override: None,
        }
    }

    /// Computes canonical Field 18 including any auto-derived `REG/`, `TYP/`, or `DOF/` (B-03, B-04, B-06).
    #[must_use]
    pub fn effective_field18(&self, now_unix: i64) -> Field18 {
        let mut out = self.field18.clone();
        if let Some(reg) = self.aircraft_id.required_field18_reg()
            && out.reg.as_deref().is_none_or(|s| s.trim().is_empty())
        {
            out.reg = Some(reg);
        }
        if let Some(typ) = self.aircraft_type.field18_typ()
            && out.typ.as_deref().is_none_or(|s| s.trim().is_empty())
        {
            out.typ = Some(typ);
        }
        if out.dof.as_deref().is_none_or(|s| s.trim().is_empty())
            && let Some(dof) = self.departure_schedule.derived_dof_if_needed(now_unix)
        {
            out.dof = Some(dof);
        }
        out
    }

    /// Encodes Field 10a using effective Field 18 (`Z` for `NAV/`/`COM/`/`DAT/`, `R` for `PBN/`).
    #[must_use]
    pub fn encoded_field_10a(&self, now_unix: i64) -> String {
        self.equipment_10a.encode(&self.effective_field18(now_unix))
    }

    /// Encodes Field 10b strictly in canonical Transponder -> ADS-B -> ADS-C order.
    #[must_use]
    pub fn encoded_field_10b(&self) -> String {
        self.surveillance_10b.encode()
    }

    /// Parses Item 15 route text, returning normalized canonical route tokens when valid.
    ///
    /// # Errors
    ///
    /// Returns route validation issues if invalid.
    pub fn parsed_route(&self) -> Result<RouteField, Vec<crate::error::ValidationIssue>> {
        RouteField::parse(&self.route_raw)
    }

    /// Returns true if Departure and Destination resolve to the same aerodrome (round-robin flight).
    #[must_use]
    pub fn is_round_robin(&self) -> bool {
        match (&self.departure, &self.destination) {
            (Some(dep), Some(dest)) => dep.as_str() == dest.as_str(),
            _ => false,
        }
    }
}

/// Persisted user-bound flight-plan document combining ICAO payload, filing lifecycle, and sync baseline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightPlanRecord {
    /// Stable local plan identifier.
    pub id: PlanId,
    /// Owning user account identifier.
    pub owner_user_id: UserId,
    /// Selected aircraft profile identifier.
    pub aircraft_id: VehicleId,
    /// Optional identifier linking to a navigation FMS route.
    pub linked_nav_route_id: Option<String>,
    /// Current editable/active ICAO payload.
    pub plan: IcaoFlightPlan,
    /// Optional staged standby / preview plan awaiting review, diffing, or promotion.
    #[serde(default)]
    pub standby: Option<StandbyPlanSlot>,
    /// Optional explicit route plan for Item 16 Alternate 1.
    #[serde(default)]
    pub alternate_1_route: Option<AlternateRoutePlan>,
    /// Optional explicit route plan for Item 16 Alternate 2.
    #[serde(default)]
    pub alternate_2_route: Option<AlternateRoutePlan>,
    /// Non-ICAO FMS/navigation metadata persisted alongside this record.
    #[serde(default)]
    pub nav_extensions: PlanNavExtensions,
    /// What the pilot has told Washington Center about a plan that enters the DC FRZ.
    #[serde(default)]
    pub dc_frz_call: Option<DcFrzCall>,
    /// Filing lifecycle state (`Draft` or `Filed(FiledPlanMeta)`).
    pub filing: FilingState,
    /// Creation timestamp (UTC UNIX seconds).
    pub created_at_unix: i64,
    /// Last modification timestamp (UTC UNIX seconds).
    pub updated_at_unix: i64,
}

impl FlightPlanRecord {
    /// Creates a new `Draft` flight plan pre-populated ONLY from `aircraft` and `pilot` (A-15).
    #[must_use]
    pub fn new_draft(
        id: PlanId,
        owner_user_id: UserId,
        aircraft: &dyn FlightPlanAircraft,
        pilot: &PilotProfile,
        now_unix: i64,
    ) -> Self {
        Self {
            id,
            owner_user_id,
            aircraft_id: aircraft.vehicle_id().clone(),
            linked_nav_route_id: None,
            plan: IcaoFlightPlan::from_sources(aircraft, pilot),
            standby: None,
            alternate_1_route: None,
            alternate_2_route: None,
            nav_extensions: PlanNavExtensions::default(),
            dc_frz_call: None,
            filing: FilingState::Draft,
            created_at_unix: now_unix,
            updated_at_unix: now_unix,
        }
    }

    /// Applies an external amendment snapshot from FS21/relay onto this record (D-01, D-02, D-03).
    ///
    /// If the user has uncommitted local edits relative to `last_synced_snapshot`, those local edits
    /// are preserved via 3-way merge on top of the external amendment; otherwise all fields refresh
    /// cleanly to match `remote_plan` with zero stale values.
    #[must_use]
    pub fn reconcile_external_amendment(
        &self,
        remote_plan: IcaoFlightPlan,
        remote_meta: Option<FiledPlanMeta>,
        now_unix: i64,
    ) -> Self {
        let mut next = self.clone();
        match &self.filing {
            FilingState::Draft => {
                next.plan = remote_plan;
            }
            FilingState::Filed(meta) => {
                let merged =
                    merge_local_on_remote(&meta.last_synced_snapshot, &self.plan, &remote_plan);
                next.plan = merged;
                let mut updated_meta = remote_meta.unwrap_or_else(|| meta.clone());
                updated_meta.last_synced_snapshot = Box::new(remote_plan);
                next.filing = FilingState::Filed(updated_meta);
            }
        }
        next.updated_at_unix = now_unix;
        next
    }

    /// Returns `true` when this plan can be removed from the flight plan list (F-03, F-04).
    #[must_use]
    pub fn can_remove_from_list(&self) -> bool {
        self.filing.can_remove_from_list()
    }
}
