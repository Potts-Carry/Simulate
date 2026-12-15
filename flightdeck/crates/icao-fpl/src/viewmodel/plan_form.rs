//! Headless ViewModel & reducer for ICAO Flight Plan filing/amending form (Groups A–H).

use serde::{Deserialize, Serialize};

use crate::error::ValidationIssue;
use crate::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules, FlightType,
    Item7AircraftId,
};
use crate::identity::AuthSessionGate;
use crate::lifecycle::FilingState;
use crate::plan::{DepartureSchedule, FlightPlanRecord};
use crate::policy::{FaaFssPolicy, FilingPolicy};
use crate::vehicle::{AircraftTypeDesignator, Dinghies, WakeTurbulenceCategory};
use crate::viewmodel::plan_form_caps::compute_capabilities;

/// Capability of one lifecycle action button rendered by thin UIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionCapability {
    /// Action identifier (`"file"`, `"amend"`, `"activate"`, `"cancel"`, `"close"`, `"brief"`).
    pub action: String,
    /// Human-readable button label.
    pub label: String,
    /// True when the action is allowed in the current state & auth context.
    pub enabled: bool,
    /// Explanation shown when disabled (C-03, H-03).
    pub disabled_reason: Option<String>,
}

/// Complete headless ViewModel for an ICAO Flight Plan form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightPlanFormState {
    /// Underlying flight-plan record.
    pub record: FlightPlanRecord,
    /// Active authentication state (H-03).
    pub auth_gate: AuthSessionGate,
    /// Non-empty message when signed out/expired, blocking briefing and filing (H-03).
    pub auth_blocked_reason: Option<String>,
    /// True ONLY while the plan is a `Draft` (C-18: locked after filing).
    pub can_edit_flight_rules: bool,
    /// True ONLY when `flight_rules == Ifr` (B-05: allows `VFR/nnn` DC SFRA level).
    pub allow_vfr_nnn_level: bool,
    /// Dynamic Field 18 prompts driven by `ZZZZ`/`AFIL`/callsign entries (B-02, B-03, B-04).
    pub requires_dep_field18: bool,
    /// Dynamic `DEST/` prompt (B-02).
    pub requires_dest_field18: bool,
    /// Dynamic `ALTN/` prompt (B-02).
    pub requires_altn_field18: bool,
    /// Dynamic `TYP/` prompt (B-03).
    pub requires_typ_field18: bool,
    /// Dynamic `REG/` prompt when Item 7 is a callsign (B-04).
    pub requires_reg_field18: bool,
    /// Live encoded Field 10a preview.
    pub encoded_10a: String,
    /// Live encoded Field 10b preview.
    pub encoded_10b: String,
    /// Live canonical Field 18 preview (`"0"` if empty, G-02).
    pub encoded_field18: String,
    /// Zulu `HHMM` & ISO-8601 departure preview (B-06).
    pub zulu_departure_preview: Option<String>,
    /// Local `MM/DD/YYYY HHMM` departure preview.
    pub local_departure_preview: Option<String>,
    /// Clear separation hint for G-01.
    pub field18_rmk_hint: String,
    /// Clear separation hint for G-01.
    pub supplemental_rmk_hint: String,
    /// Action capabilities derived strictly from Rust lifecycle & auth rules.
    pub capabilities: Vec<ActionCapability>,
    /// All active validation issues.
    pub issues: Vec<ValidationIssue>,
}

/// Actions dispatched by thin UIs to edit or transition [`FlightPlanFormState`].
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
    /// Sets Item 18 `DEP/`, `DEST/`, `ALTN/`, `TYP/`, `REG/`, `RMK/`, or raw indicator.
    SetField18Subfield {
        /// Subfield tag (`"DEP/"`, `"DEST/"`, `"ALTN/"`, `"TYP/"`, `"REG/"`, `"RMK/"`, `"STS/"`, `"PBN/"`, `"NAV/"`, `"COM/"`, `"DAT/"`, `"SUR/"`, `"OPR/"`).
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

impl FlightPlanFormState {
    /// Initializes a form view state from `record`, `auth_gate`, and `now_unix`.
    #[must_use]
    pub fn new(record: FlightPlanRecord, auth_gate: AuthSessionGate, now_unix: i64) -> Self {
        let mut state = Self {
            record,
            auth_gate,
            auth_blocked_reason: None,
            can_edit_flight_rules: true,
            allow_vfr_nnn_level: false,
            requires_dep_field18: false,
            requires_dest_field18: false,
            requires_altn_field18: false,
            requires_typ_field18: false,
            requires_reg_field18: false,
            encoded_10a: String::new(),
            encoded_10b: String::new(),
            encoded_field18: String::new(),
            zulu_departure_preview: None,
            local_departure_preview: None,
            field18_rmk_hint: "Sent to ATC in Field 18 RMK/ alongside other Field 18 entries."
                .to_owned(),
            supplemental_rmk_hint: "Retained at Flight Service for SAR only — NOT sent to ATC."
                .to_owned(),
            capabilities: Vec::new(),
            issues: Vec::new(),
        };
        state.recompute(now_unix);
        state
    }

    /// Applies `action` deterministically and recomputes all derived capabilities and validation.
    #[must_use]
    pub fn reduce(mut self, action: FlightPlanFormAction, now_unix: i64) -> Self {
        apply_form_action(&mut self.record, &mut self.auth_gate, action, now_unix);
        self.recompute(now_unix);
        self
    }

    fn recompute(&mut self, now_unix: i64) {
        let plan = &self.record.plan;
        let f18 = plan.effective_field18(now_unix);
        self.auth_blocked_reason = self
            .auth_gate
            .require_authenticated(now_unix)
            .err()
            .map(|e| e.to_string());
        self.can_edit_flight_rules = matches!(self.record.filing, FilingState::Draft);
        self.allow_vfr_nnn_level = plan.flight_rules == FlightRules::Ifr;
        self.requires_dep_field18 = plan
            .departure
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_dest_field18 = plan
            .destination
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_altn_field18 = plan
            .alternate_1
            .as_ref()
            .is_some_and(AerodromeLocation::requires_field18_detail)
            || plan
                .alternate_2
                .as_ref()
                .is_some_and(AerodromeLocation::requires_field18_detail);
        self.requires_typ_field18 =
            matches!(plan.aircraft_type, AircraftTypeDesignator::Zzzz { .. });
        self.requires_reg_field18 = matches!(plan.aircraft_id, Item7AircraftId::Callsign { .. });
        self.encoded_10a = plan.encoded_field_10a(now_unix);
        self.encoded_10b = plan.encoded_field_10b();
        self.encoded_field18 = f18.format_canonical();
        self.zulu_departure_preview = plan
            .departure_schedule
            .zulu_hhmm_and_iso()
            .map(|(h, iso)| format!("{h}Z ({iso})"));
        self.local_departure_preview = plan
            .departure_schedule
            .local_mmddyyyy_hhmm()
            .map(|(d, t)| format!("{d} {t} {}", plan.departure_schedule.tz_label));
        self.issues = FaaFssPolicy::default().validate(plan, now_unix);
        self.capabilities = compute_capabilities(
            &self.record,
            &self.auth_blocked_reason,
            &self.issues,
            now_unix,
        );
    }
}

fn apply_form_action(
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
        _ => apply_route_and_supp(record, action, now_unix),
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

fn apply_route_and_supp(
    record: &mut FlightPlanRecord,
    action: FlightPlanFormAction,
    now_unix: i64,
) {
    let plan = &mut record.plan;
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
        other => apply_field18_and_supp(plan, other),
    }
}

fn apply_field18_and_supp(plan: &mut crate::plan::IcaoFlightPlan, action: FlightPlanFormAction) {
    match action {
        FlightPlanFormAction::SetField18Subfield { tag, value } => {
            set_f18_tag(&mut plan.field18, &tag, &value)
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
    match tag.trim().to_ascii_uppercase().as_str() {
        "STS/" | "STS" => f18.sts = clean.split_whitespace().map(str::to_owned).collect(),
        "PBN/" | "PBN" => f18.pbn = clean.split_whitespace().map(str::to_owned).collect(),
        "NAV/" | "NAV" => f18.nav = opt,
        "COM/" | "COM" => f18.com = opt,
        "DAT/" | "DAT" => f18.dat = opt,
        "SUR/" | "SUR" => f18.sur = opt,
        "DEP/" | "DEP" => f18.dep = opt.map(|s| s.to_ascii_uppercase()),
        "DEST/" | "DEST" => f18.dest = opt.map(|s| s.to_ascii_uppercase()),
        "DOF/" | "DOF" => f18.dof = opt,
        "REG/" | "REG" => f18.reg = opt.map(|s| s.to_ascii_uppercase()),
        "TYP/" | "TYP" => f18.typ = opt,
        "CODE/" | "CODE" => f18.code = opt.map(|s| s.to_ascii_uppercase()),
        "OPR/" | "OPR" => f18.opr = opt,
        "ORGN/" | "ORGN" => f18.orgn = opt.map(|s| s.to_ascii_uppercase()),
        "PER/" | "PER" => f18.per = opt.map(|s| s.to_ascii_uppercase()),
        "ALTN/" | "ALTN" => f18.altn = opt.map(|s| s.to_ascii_uppercase()),
        "RMK/" | "RMK" => f18.rmk = opt,
        _ => {}
    }
}
