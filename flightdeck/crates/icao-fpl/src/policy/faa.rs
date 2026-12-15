//! US FAA / FS21 ICAO filing policy (DC FRZ/SFRA rules, ZZZZ linkages, color, pilotData).

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::{FlightRules, RouteField, validate_item9};
use crate::plan::IcaoFlightPlan;
use crate::policy::FilingPolicy;

/// Standard US FAA Flight Service (`FS21`) validation policy.
#[derive(Clone, Copy, Debug)]
pub struct FaaFssPolicy {
    /// When `true` (default), flight plans touching the Washington, DC FRZ are blocked with instructions to contact Flight Service directly.
    pub enforce_dc_frz_block: bool,
    /// Optional geometric intersection flag provided by an airspace spatial engine when route geometry crosses the DC FRZ.
    pub route_intersects_dc_frz: bool,
}

impl Default for FaaFssPolicy {
    fn default() -> Self {
        Self {
            enforce_dc_frz_block: true,
            route_intersects_dc_frz: false,
        }
    }
}

impl FilingPolicy for FaaFssPolicy {
    fn requires_aircraft_color(&self) -> bool {
        true
    }

    fn requires_pilot_contact(&self) -> bool {
        true
    }

    fn validate(&self, plan: &IcaoFlightPlan, now_unix: i64) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        let effective_f18 = plan.effective_field18(now_unix);

        issues.extend(plan.aircraft_id.validate(effective_f18.reg.as_deref()));
        issues.extend(validate_item9(
            plan.aircraft_count,
            &plan.aircraft_type,
            plan.wake_turbulence,
            effective_f18.typ.as_deref(),
        ));
        issues.extend(plan.equipment_10a.validate());
        if let Err(err_issues) =
            crate::vehicle::SurveillanceEquipment::parse_strict(&plan.encoded_field_10b())
        {
            issues.extend(err_issues);
        }
        validate_locations_and_times(plan, &effective_f18, &mut issues);
        validate_item15(plan, &mut issues);
        issues.extend(effective_f18.validate(plan.total_eet));
        issues.extend(plan.supplementary.validate(self.requires_aircraft_color()));
        if self.requires_pilot_contact() {
            issues.extend(plan.pilot_data.validate_for_filing());
        }
        if self.enforce_dc_frz_block && (self.route_intersects_dc_frz || touches_dc_frz(plan)) {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "dc_frz_restricted",
                "Flight plans intersecting the Washington, DC Flight Restricted Zone (DC FRZ) cannot be filed online; contact Flight Service directly.",
            ));
        }
        issues
    }
}

fn validate_locations_and_times(
    plan: &IcaoFlightPlan,
    effective_f18: &crate::icao::Field18,
    issues: &mut Vec<ValidationIssue>,
) {
    match &plan.departure {
        None => issues.push(ValidationIssue::error(
            ValidationField::Departure,
            "missing_departure",
            "Departure aerodrome or point (Item 13) is required.",
        )),
        Some(dep) => issues.extend(dep.validate_with_detail(
            ValidationField::Departure,
            ValidationField::Field18Dep,
            "DEP/",
            effective_f18.dep.as_deref(),
        )),
    }
    if plan.departure_schedule.departure_utc_unix.is_none() {
        issues.push(ValidationIssue::error(
            ValidationField::DepartureTime,
            "missing_departure_time",
            "Departure date and time (Item 13) are required.",
        ));
    }
    match &plan.destination {
        None => issues.push(ValidationIssue::error(
            ValidationField::Destination,
            "missing_destination",
            "Destination aerodrome or point (Item 16) is required.",
        )),
        Some(dest) => issues.extend(dest.validate_with_detail(
            ValidationField::Destination,
            ValidationField::Field18Dest,
            "DEST/",
            effective_f18.dest.as_deref(),
        )),
    }
    if let Some(alt1) = &plan.alternate_1 {
        issues.extend(alt1.validate_with_detail(
            ValidationField::Alternate1,
            ValidationField::Field18Altn,
            "ALTN/",
            effective_f18.altn.as_deref(),
        ));
    }
    if let Some(alt2) = &plan.alternate_2 {
        issues.extend(alt2.validate_with_detail(
            ValidationField::Alternate2,
            ValidationField::Field18Altn,
            "ALTN/",
            effective_f18.altn.as_deref(),
        ));
    }
    match plan.total_eet {
        None => issues.push(ValidationIssue::error(
            ValidationField::TotalEet,
            "missing_total_eet",
            "Total Estimated Elapsed Time (Item 16, HHMM) is required.",
        )),
        Some(eet) if eet.total_minutes == 0 && plan.eta_utc_unix.is_none() => {
            issues.push(ValidationIssue::error(
                ValidationField::TotalEet,
                "zero_eet_requires_eta",
                "Total EET of 0000 requires an explicit ETA.",
            ));
        }
        Some(_) => {}
    }
}

fn validate_item15(plan: &IcaoFlightPlan, issues: &mut Vec<ValidationIssue>) {
    if let Some(level_issue) = plan.cruising_level.validate_for_rules(plan.flight_rules) {
        issues.push(level_issue);
    }
    match RouteField::parse(&plan.route_raw) {
        Ok(route) => {
            if plan.flight_rules == FlightRules::Ifr
                && plan.is_round_robin()
                && route.fix_count() == 0
            {
                issues.push(ValidationIssue::error(
                    ValidationField::Route,
                    "round_robin_ifr_needs_fix",
                    "IFR round-robin flight plans require at least one fix in the Route of Flight.",
                ));
            }
        }
        Err(route_issues) => issues.extend(route_issues),
    }
}

fn touches_dc_frz(plan: &IcaoFlightPlan) -> bool {
    const DC_FRZ_FIELDS: [&str; 8] = ["KDCA", "KVKX", "KCGS", "KW32", "DCA", "VKX", "CGS", "W32"];
    let locs = [
        plan.departure.as_ref(),
        plan.destination.as_ref(),
        plan.alternate_1.as_ref(),
        plan.alternate_2.as_ref(),
    ];
    if locs
        .into_iter()
        .flatten()
        .any(|d| DC_FRZ_FIELDS.contains(&d.as_str()))
    {
        return true;
    }
    plan.route_raw
        .split_whitespace()
        .map(|tok| tok.trim().to_ascii_uppercase())
        .any(|tok| DC_FRZ_FIELDS.iter().any(|f| tok == *f))
}
