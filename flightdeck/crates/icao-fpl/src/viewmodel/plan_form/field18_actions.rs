//! Field 18, Item 19 supplementary, and pilot-contact action reducer for [`super::FlightPlanFormState`].

use crate::icao::{DurationHm, Field18, Item7AircraftId, normalize_colors};
use crate::plan::IcaoFlightPlan;
use crate::viewmodel::plan_form::actions::FlightPlanFormAction;

pub(super) fn apply_field18_and_supp(plan: &mut IcaoFlightPlan, action: FlightPlanFormAction) {
    match action {
        FlightPlanFormAction::SetField18Subfield { tag, value } => {
            set_f18_tag(&mut plan.field18, &tag, &value);
            if tag.trim().trim_end_matches('/').eq_ignore_ascii_case("REG")
                && let Item7AircraftId::Callsign { registration, .. } = &mut plan.aircraft_id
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
            let colors = normalize_colors(&value);
            plan.supplementary.color_and_markings = colors.clone();
            plan.supplementary.sar.color_and_markings = colors;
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

fn set_f18_tag(f18: &mut Field18, tag: &str, value: &str) {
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
