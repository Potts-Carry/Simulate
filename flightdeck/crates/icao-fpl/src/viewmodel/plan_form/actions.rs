//! Headless form action definitions and reducers for [`super::FlightPlanFormState`].

use serde::{Deserialize, Serialize};

use crate::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules, FlightType,
    Item7AircraftId,
};
use crate::identity::AuthSessionGate;
use crate::lifecycle::{ArtccCutoffGroup, FilingState};
use crate::plan::{DepartureSchedule, FlightPlanRecord, IcaoFlightPlan};
use crate::vehicle::{AircraftTypeDesignator, Dinghies, WakeTurbulenceCategory};

/// Actions dispatched by thin UIs to edit or transition [`super::FlightPlanFormState`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum FlightPlanFormAction {
    /// Updates authentication state (H-03).
    SetAuthGate {
        /// Current auth gate.
        auth_gate: AuthSessionGate,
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
}

pub(super) fn apply_form_action(
    record: &mut FlightPlanRecord,
    auth_gate: &mut AuthSessionGate,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    match action {
        FlightPlanFormAction::SetAuthGate { auth_gate: gate } => *auth_gate = gate,
        FlightPlanFormAction::SetAircraftId { .. }
        | FlightPlanFormAction::SetFlightRules { .. }
        | FlightPlanFormAction::SetFlightType { .. }
        | FlightPlanFormAction::SetAircraftCount { .. }
        | FlightPlanFormAction::SetAircraftType { .. }
        | FlightPlanFormAction::SetWakeTurbulence { .. }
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
        other => apply_field18_and_supp(&mut record.plan, other),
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
        FlightPlanFormAction::SetDeparture { value } => plan.departure = parse_optional_loc(&value),
        FlightPlanFormAction::SetDestination { value } => {
            plan.destination = parse_optional_loc(&value)
        }
        FlightPlanFormAction::SetAlternate1 { value } => {
            plan.alternate_1 = parse_optional_loc(&value)
        }
        FlightPlanFormAction::SetAlternate2 { value } => {
            plan.alternate_2 = parse_optional_loc(&value)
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

fn apply_field18_and_supp(plan: &mut IcaoFlightPlan, action: FlightPlanFormAction) {
    match action {
        FlightPlanFormAction::SetField18Subfield { tag, value } => {
            set_f18_tag(&mut plan.field18, &tag, &value);
            if tag.trim().trim_end_matches('/').eq_ignore_ascii_case("REG")
                && let crate::icao::Item7AircraftId::Callsign { registration, .. } =
                    &mut plan.aircraft_id
            {
                *registration = plan.field18.reg.clone();
            }
        }
        FlightPlanFormAction::AppendField18Rmk { value } => plan.field18.append_rmk(&value),
        FlightPlanFormAction::SetFuelEndurance { hhmm } => {
            plan.supplementary.fuel_endurance = DurationHm::parse_hhmm(&hhmm)
        }
        FlightPlanFormAction::SetPersonsOnBoard { value } => {
            plan.supplementary.persons_on_board = value
        }
        FlightPlanFormAction::SetAircraftColor { value } => {
            plan.supplementary.color_and_markings = value.clone();
            plan.supplementary.sar.color_and_markings = value;
        }
        FlightPlanFormAction::SetSupplementalRemarks { value } => {
            let clean = value.trim().to_owned();
            plan.supplementary.supplemental_remarks = (!clean.is_empty()).then_some(clean);
        }
        FlightPlanFormAction::SetPilotInCommand { value } => {
            let clean = value.trim().to_owned();
            plan.supplementary.pilot_in_command = (!clean.is_empty()).then_some(clean);
        }
        FlightPlanFormAction::SetEmergencyRadios { vhf, uhf, elba } => {
            plan.supplementary.sar.emergency_radios.vhf = vhf;
            plan.supplementary.sar.emergency_radios.uhf = uhf;
            plan.supplementary.sar.emergency_radios.elba = elba;
        }
        FlightPlanFormAction::SetSurvivalEquipment {
            polar,
            desert,
            maritime,
            jungle,
        } => {
            let gear = &mut plan.supplementary.sar.survival_equipment;
            gear.polar = polar;
            gear.desert = desert;
            gear.maritime = maritime;
            gear.jungle = jungle;
        }
        FlightPlanFormAction::SetLifeJackets {
            light,
            fluorescent,
            uhf,
            vhf,
        } => {
            let j = &mut plan.supplementary.sar.jackets;
            j.light = light;
            j.fluorescent = fluorescent;
            j.uhf = uhf;
            j.vhf = vhf;
        }
        FlightPlanFormAction::SetDinghies { dinghies } => {
            plan.supplementary.sar.dinghies = dinghies
        }
        FlightPlanFormAction::SetPilotContact {
            full_name,
            phone,
            home_base,
            home_base_phone,
        } => {
            plan.pilot_data.full_name = full_name;
            plan.pilot_data.phone = phone;
            plan.pilot_data.home_base = home_base.trim().to_ascii_uppercase();
            plan.pilot_data.home_base_phone = home_base_phone.filter(|s| !s.trim().is_empty());
            plan.supplementary.pilot_in_command = plan.pilot_data.format_pic();
        }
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

fn set_f18_tag(f18: &mut crate::icao::Field18, tag: &str, value: &str) {
    let clean = value.trim();
    let opt = (!clean.is_empty()).then(|| clean.to_owned());
    let key = tag.trim().to_ascii_uppercase();
    let norm = key.trim_end_matches('/');
    match norm {
        "STS" => f18.sts = split_upper_words(clean),
        "PBN" => f18.pbn = crate::icao::field18::split_pbn(clean),
        "NAV" => f18.nav = opt,
        "COM" => f18.com = opt,
        "DAT" => f18.dat = opt,
        "SUR" => f18.sur = opt,
        "DEP" => f18.dep = opt.map(|s| s.to_ascii_uppercase()),
        "DEST" => f18.dest = opt.map(|s| s.to_ascii_uppercase()),
        "DOF" => f18.dof = opt,
        "REG" => f18.reg = opt.map(|s| s.to_ascii_uppercase()),
        "EET" => f18.eet = split_upper_words(clean),
        "SEL" => f18.sel = opt.map(|s| s.to_ascii_uppercase()),
        "TYP" => f18.typ = opt,
        "CODE" => f18.code = opt.map(|s| s.to_ascii_uppercase()),
        "DLE" => f18.dle = split_upper_words(clean),
        "OPR" => f18.opr = opt,
        "ORGN" => f18.orgn = opt.map(|s| s.to_ascii_uppercase()),
        "PER" => f18.per = opt.map(|s| s.to_ascii_uppercase()),
        "ALTN" => f18.altn = opt.map(|s| s.to_ascii_uppercase()),
        "RALT" => f18.ralt = opt.map(|s| s.to_ascii_uppercase()),
        "TALT" => f18.talt = opt.map(|s| s.to_ascii_uppercase()),
        "RIF" => f18.rif = opt.map(|s| s.to_ascii_uppercase()),
        "RMK" => f18.rmk = opt,
        _ => {}
    }
}

fn split_upper_words(clean: &str) -> Vec<String> {
    clean
        .split_whitespace()
        .map(|s| s.to_ascii_uppercase())
        .collect()
}
