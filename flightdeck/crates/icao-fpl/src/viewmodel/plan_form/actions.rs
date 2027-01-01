//! Headless form action definitions and reducers for [`super::FlightPlanFormState`].

use serde::{Deserialize, Serialize};

use crate::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules, FlightType,
    Item7AircraftId,
};
use crate::identity::AuthSessionGate;
use crate::lifecycle::{ArtccCutoffGroup, FilingState};
use crate::plan::{
    AlternateRoutePlan, DepartureSchedule, FlightPlanRecord, IcaoFlightPlan, ImportedFlight,
    PlanSlotId, StandbySlotSource,
};
use crate::vehicle::{
    AircraftTypeDesignator, ComNavEquipment, Dinghies, SurveillanceEquipment, UserVehicle,
    WakeTurbulenceCategory,
};

/// Actions dispatched by thin UIs to edit or transition [`super::FlightPlanFormState`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum FlightPlanFormAction {
    /// Updates authentication state (H-03).
    SetAuthGate {
        /// Current auth gate.
        auth_gate: AuthSessionGate,
    },
    /// Plans a draft with another saved aircraft.
    UseAircraft {
        /// The aircraft.
        vehicle: Box<UserVehicle>,
    },
    /// Replaces Item 7 identification (registration or callsign + tail).
    SetAircraftId {
        /// Item 7 ID.
        aircraft_id: Item7AircraftId,
    },
    /// Attempts to change VFR/IFR flight rules (refused once filed per C-18).
    SetFlightRules {
        /// Target flight rules.
        rules: FlightRules,
    },
    /// Sets optional Item 8 flight type.
    SetFlightType {
        /// `None` clears flight type.
        flight_type: Option<FlightType>,
    },
    /// Sets Item 9 aircraft count (`1..=99`).
    SetAircraftCount {
        /// Number of aircraft.
        count: u8,
    },
    /// Sets Item 9 aircraft type (`C172` or `ZZZZ`).
    SetAircraftType {
        /// Type code.
        code: String,
        /// Optional `TYP/` text when `ZZZZ`.
        typ_description: Option<String>,
    },
    /// Sets Item 9 wake turbulence (`L`, `M`, `H`).
    SetWakeTurbulence {
        /// Wake category.
        wake: WakeTurbulenceCategory,
    },
    /// Replaces Item 10. Equipment that may not be filed is kept and reported as an issue.
    SetEquipment {
        /// Item 10a communication and navigation equipment.
        com_nav: ComNavEquipment,
        /// Item 10b surveillance equipment.
        surveillance: SurveillanceEquipment,
    },
    /// Sets departure location (`KDOV`, `ZZZZ`, `AFIL`, `4035N07425W`, `SBJ090015`).
    SetDeparture {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets destination location.
    SetDestination {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets alternate 1 location.
    SetAlternate1 {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets alternate 2 location.
    SetAlternate2 {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets departure time from local `MM/DD/YYYY` + `HHMM` + timezone offset (B-06).
    SetLocalDeparture {
        /// `MM/DD/YYYY`.
        date_mmddyyyy: String,
        /// `HHMM`.
        hhmm: String,
        /// Timezone offset in minutes from UTC.
        tz_offset_minutes: i32,
        /// Timezone label.
        tz_label: String,
    },
    /// Sets departure `minutes` (1..=120) from now.
    ApplyMinutesFromNow {
        /// Minutes from now (`1..=120`).
        minutes: u16,
        /// Timezone offset in minutes from UTC.
        tz_offset_minutes: i32,
        /// Timezone label.
        tz_label: String,
    },
    /// Sets cruising speed (`N0115`, `M084`).
    SetCruisingSpeed {
        /// Speed string.
        value: String,
    },
    /// Sets cruising level (`A055`, `F240`, `M0230`, `S1230`, `VFR`, `VFR/012`).
    SetCruisingLevel {
        /// Level string.
        value: String,
    },
    /// Sets Item 15 route text.
    SetRoute {
        /// Route text.
        value: String,
    },
    /// Sets Total EET (`HHMM`).
    SetTotalEet {
        /// 4-digit `HHMM`.
        hhmm: String,
    },
    /// Sets explicit ETA (`utc_unix`), required when `total_eet` is `0000`.
    SetEta {
        /// ETA timestamp in UTC UNIX seconds, or `None` to clear.
        eta_utc_unix: Option<i64>,
    },
    /// Sets explicit ARTCC cutoff group override (from NASR facility data).
    SetArtccGroup {
        /// Explicit ARTCC cutoff group, or `None` to infer from departure.
        group: Option<ArtccCutoffGroup>,
    },
    /// Sets any of the 23 ICAO Item 18 subfields (`DEP/`, `DEST/`, `EET/`, `DLE/`, `SEL/`, `RALT/`, `TALT/`, `RIF/`, `RMK/`, etc.).
    SetField18Subfield {
        /// Subfield tag (with or without trailing `/`).
        tag: String,
        /// Value (empty clears).
        value: String,
    },
    /// Appends to Item 18 `RMK/` without touching other entries (G-02).
    AppendField18Rmk {
        /// Remark text to append.
        value: String,
    },
    /// Sets Item 19 Fuel Endurance (`HHMM`).
    SetFuelEndurance {
        /// `HHMM`.
        hhmm: String,
    },
    /// Sets Item 19 Persons on Board (`1..=30` chars).
    SetPersonsOnBoard {
        /// POB string.
        value: String,
    },
    /// Sets Item 19 Aircraft Color & Marking (H-04).
    SetAircraftColor {
        /// Color scheme.
        value: String,
    },
    /// Sets Item 19 Supplemental Remarks (Flight Service only, never sent to ATC, G-01).
    SetSupplementalRemarks {
        /// Remarks text.
        value: String,
    },
    /// Sets Item 19 Pilot in Command string (`1..=201` chars, space/colon/alnum).
    SetPilotInCommand {
        /// Pilot in Command display string (empty clears).
        value: String,
    },
    /// Sets Item 19 Emergency Radios capabilities (`VHF`, `UHF`, `ELBA`).
    SetEmergencyRadios {
        /// VHF emergency radio carried.
        vhf: bool,
        /// UHF emergency radio carried.
        uhf: bool,
        /// ELBA / ELT emergency beacon carried.
        elba: bool,
    },
    /// Sets Item 19 Survival Equipment capabilities.
    SetSurvivalEquipment {
        /// Polar survival equipment.
        polar: bool,
        /// Desert survival equipment.
        desert: bool,
        /// Maritime survival equipment.
        maritime: bool,
        /// Jungle survival equipment.
        jungle: bool,
    },
    /// Sets Item 19 Life Jackets capabilities.
    SetLifeJackets {
        /// Lights fitted.
        light: bool,
        /// Fluorescein dye fitted.
        fluorescent: bool,
        /// UHF radio fitted.
        uhf: bool,
        /// VHF radio fitted.
        vhf: bool,
    },
    /// Updates Item 19 dinghies specification (D-03).
    SetDinghies {
        /// `None` clears dinghies.
        dinghies: Option<Dinghies>,
    },
    /// Updates `pilotData` contact fields (H-01).
    SetPilotContact {
        /// Full name.
        full_name: String,
        /// Phone.
        phone: String,
        /// Home base.
        home_base: String,
        /// Optional base phone.
        home_base_phone: Option<String>,
    },
    /// Stages a plan in the standby slot.
    StageStandby {
        /// Plan to stage.
        plan: Box<IcaoFlightPlan>,
        /// Origin of the staged plan.
        source: StandbySlotSource,
        /// Display label.
        label: String,
        /// Optional note.
        note: Option<String>,
    },
    /// Copies the active plan into the standby slot.
    DuplicateActiveToStandby {
        /// Optional display label.
        label: Option<String>,
    },
    /// Sets standby departure location.
    SetStandbyDeparture {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets standby destination location.
    SetStandbyDestination {
        /// Location string (empty clears).
        value: String,
    },
    /// Sets standby Item 15 route text.
    SetStandbyRoute {
        /// Route text.
        value: String,
    },
    /// Sets standby cruising speed.
    SetStandbyCruisingSpeed {
        /// Speed string.
        value: String,
    },
    /// Sets standby cruising level.
    SetStandbyCruisingLevel {
        /// Level string.
        value: String,
    },
    /// Sets standby total EET (`HHMM`).
    SetStandbyTotalEet {
        /// 4-digit `HHMM`.
        hhmm: String,
    },
    /// Promotes standby into active and clears standby.
    PromoteStandbyToActive,
    /// Swaps active and standby plans.
    SwapActiveAndStandby,
    /// Discards the standby plan.
    DiscardStandby,
    /// Sets Item 16 Alternate 1 route text.
    SetAlternate1Route {
        /// Route text.
        value: String,
    },
    /// Sets Item 16 Alternate 2 route text.
    SetAlternate2Route {
        /// Route text.
        value: String,
    },
    /// Stages a diversion to Alternate 1 or 2 in the standby slot.
    DivertToAlternate {
        /// Target alternate slot (`alternate1` or `alternate2`).
        slot: PlanSlotId,
        /// Optional airborne present-position ICAO coordinate (`DDMM[N|S]DDDMM[E|W]`).
        #[serde(default)]
        from_ppos: Option<String>,
    },
    /// Takes over what the text of a flight plan says besides its route.
    TakeImportedFlight {
        /// What the text says.
        flight: ImportedFlight,
    },
    /// Notes that the text of this plan went to Washington Center by mail or was copied.
    MarkDcFrzTextSent,
    /// Notes that Washington Center has this plan, as the pilot heard on the phone.
    ConfirmDcFrzCall,
    /// Takes both notes back.
    ClearDcFrzCall,
}

pub(super) fn apply_form_action(
    record: &mut FlightPlanRecord,
    auth_gate: &mut AuthSessionGate,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    match action {
        FlightPlanFormAction::SetAuthGate { auth_gate: gate } => *auth_gate = gate,
        FlightPlanFormAction::UseAircraft { vehicle } => record.use_aircraft(vehicle.as_ref()),
        FlightPlanFormAction::SetAircraftId { .. }
        | FlightPlanFormAction::SetFlightRules { .. }
        | FlightPlanFormAction::SetFlightType { .. }
        | FlightPlanFormAction::SetAircraftCount { .. }
        | FlightPlanFormAction::SetAircraftType { .. }
        | FlightPlanFormAction::SetWakeTurbulence { .. }
        | FlightPlanFormAction::SetEquipment { .. }
        | FlightPlanFormAction::SetDeparture { .. }
        | FlightPlanFormAction::SetDestination { .. }
        | FlightPlanFormAction::SetAlternate1 { .. }
        | FlightPlanFormAction::SetAlternate2 { .. } => {
            apply_header_and_loc(record, action);
        }
        FlightPlanFormAction::SetLocalDeparture { .. }
        | FlightPlanFormAction::ApplyMinutesFromNow { .. }
        | FlightPlanFormAction::SetCruisingSpeed { .. }
        | FlightPlanFormAction::SetCruisingLevel { .. }
        | FlightPlanFormAction::SetRoute { .. }
        | FlightPlanFormAction::SetTotalEet { .. }
        | FlightPlanFormAction::SetEta { .. }
        | FlightPlanFormAction::SetArtccGroup { .. } => {
            apply_route_and_schedule(&mut record.plan, action, now_unix);
        }
        FlightPlanFormAction::StageStandby { .. }
        | FlightPlanFormAction::DuplicateActiveToStandby { .. }
        | FlightPlanFormAction::SetStandbyDeparture { .. }
        | FlightPlanFormAction::SetStandbyDestination { .. }
        | FlightPlanFormAction::SetStandbyRoute { .. }
        | FlightPlanFormAction::SetStandbyCruisingSpeed { .. }
        | FlightPlanFormAction::SetStandbyCruisingLevel { .. }
        | FlightPlanFormAction::SetStandbyTotalEet { .. }
        | FlightPlanFormAction::PromoteStandbyToActive
        | FlightPlanFormAction::SwapActiveAndStandby
        | FlightPlanFormAction::DiscardStandby
        | FlightPlanFormAction::SetAlternate1Route { .. }
        | FlightPlanFormAction::SetAlternate2Route { .. }
        | FlightPlanFormAction::DivertToAlternate { .. } => {
            super::standby::apply_standby_action(record, action, now_unix);
        }
        FlightPlanFormAction::TakeImportedFlight { flight } => flight.apply_to(record),
        FlightPlanFormAction::MarkDcFrzTextSent => record.mark_dc_frz_text_sent(now_unix),
        FlightPlanFormAction::ConfirmDcFrzCall => record.confirm_dc_frz_call(now_unix),
        FlightPlanFormAction::ClearDcFrzCall => record.dc_frz_call = None,
        other => super::field18_actions::apply_field18_and_supp(&mut record.plan, other),
    }
    record.updated_at_unix = now_unix;
}

fn apply_header_and_loc(record: &mut FlightPlanRecord, action: FlightPlanFormAction) {
    let is_draft = matches!(record.filing, FilingState::Draft);
    let plan = &mut record.plan;
    match action {
        FlightPlanFormAction::SetAircraftId { aircraft_id } => plan.aircraft_id = aircraft_id,
        FlightPlanFormAction::SetFlightRules { rules } if is_draft => plan.flight_rules = rules,
        FlightPlanFormAction::SetFlightType { flight_type } => plan.flight_type = flight_type,
        FlightPlanFormAction::SetAircraftCount { count } => plan.aircraft_count = count,
        FlightPlanFormAction::SetAircraftType {
            code,
            typ_description,
        } => {
            plan.aircraft_type = AircraftTypeDesignator::parse(&code, typ_description.as_deref());
            if let Some(desc) = typ_description.filter(|d| !d.trim().is_empty()) {
                plan.field18.typ = Some(desc);
            }
        }
        FlightPlanFormAction::SetWakeTurbulence { wake } => plan.wake_turbulence = wake,
        FlightPlanFormAction::SetEquipment {
            com_nav,
            surveillance,
        } => {
            plan.equipment_10a = com_nav;
            plan.surveillance_10b = surveillance;
        }
        FlightPlanFormAction::SetDeparture { value } => plan.departure = parse_optional_loc(&value),
        FlightPlanFormAction::SetDestination { value } => {
            plan.destination = parse_optional_loc(&value)
        }
        FlightPlanFormAction::SetAlternate1 { value } => {
            let loc = parse_optional_loc(&value);
            plan.alternate_1 = loc.clone();
            sync_alternate_route(&mut record.alternate_1_route, loc);
        }
        FlightPlanFormAction::SetAlternate2 { value } => {
            let loc = parse_optional_loc(&value);
            plan.alternate_2 = loc.clone();
            sync_alternate_route(&mut record.alternate_2_route, loc);
        }
        _ => {}
    }
}

fn apply_route_and_schedule(
    plan: &mut IcaoFlightPlan,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    match action {
        FlightPlanFormAction::SetLocalDeparture {
            date_mmddyyyy,
            hhmm,
            tz_offset_minutes,
            tz_label,
        } => {
            if let Ok(sched) =
                DepartureSchedule::from_local(&date_mmddyyyy, &hhmm, tz_offset_minutes, tz_label)
            {
                plan.departure_schedule = sched;
            }
        }
        FlightPlanFormAction::ApplyMinutesFromNow {
            minutes,
            tz_offset_minutes,
            tz_label,
        } => {
            plan.departure_schedule = DepartureSchedule::from_minutes_from_now(
                now_unix,
                minutes,
                tz_offset_minutes,
                tz_label,
            );
        }
        FlightPlanFormAction::SetCruisingSpeed { value } => {
            if let Ok(sp) = CruisingSpeed::parse(&value) {
                plan.cruising_speed = sp;
            }
        }
        FlightPlanFormAction::SetCruisingLevel { value } => {
            if let Ok(lvl) = CruisingLevel::parse(&value) {
                plan.cruising_level = lvl;
            }
        }
        FlightPlanFormAction::SetRoute { value } => plan.route_raw = value.to_ascii_uppercase(),
        FlightPlanFormAction::SetTotalEet { hhmm } => {
            plan.total_eet = DurationHm::parse_hhmm(&hhmm)
        }
        FlightPlanFormAction::SetEta { eta_utc_unix } => plan.eta_utc_unix = eta_utc_unix,
        FlightPlanFormAction::SetArtccGroup { group } => plan.artcc_cutoff_override = group,
        _ => {}
    }
}

fn parse_optional_loc(raw: &str) -> Option<AerodromeLocation> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        AerodromeLocation::parse(trimmed).ok()
    }
}

fn sync_alternate_route(
    route_slot: &mut Option<AlternateRoutePlan>,
    loc: Option<AerodromeLocation>,
) {
    match loc {
        Some(destination) => {
            if let Some(existing) = route_slot.as_mut() {
                existing.destination = destination;
            } else {
                *route_slot = Some(AlternateRoutePlan::direct_to(destination));
            }
        }
        None => *route_slot = None,
    }
}
