//! US FAA / FS21 ICAO filing policy (DC FRZ, ZZZZ linkages, color, pilotData).

#[cfg(test)]
mod tests;

use crate::error::{ValidationField, ValidationIssue};
use crate::icao::{CruisingLevel, FlightRules, RouteField, RouteToken, validate_item9};
use crate::plan::IcaoFlightPlan;
use crate::policy::FilingPolicy;
use crate::policy::dc_frz::{DcFrzRoute, DcFrzUse, dc_frz_advisories};

/// Standard US FAA Flight Service (`FS21`) validation policy.
#[derive(Clone, Copy, Debug, Default)]
pub struct FaaFssPolicy {
    /// How the route of the plan meets the DC FRZ. The default knows no positions, and then only
    /// the airports named in the plan count.
    pub dc_frz: DcFrzRoute,
}

impl FilingPolicy for FaaFssPolicy {
    fn requires_aircraft_color(&self) -> bool {
        true
    }

    fn requires_pilot_contact(&self) -> bool {
        true
    }

    fn online_refusal(&self, plan: &IcaoFlightPlan) -> Option<String> {
        DcFrzUse::of(plan, self.dc_frz).map(DcFrzUse::refusal)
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
        issues.extend(dc_frz_advisories(plan, self.dc_frz));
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
            "Enter the departure airport.",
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
            "Set the departure time.",
        ));
    }
    match &plan.destination {
        None => issues.push(ValidationIssue::error(
            ValidationField::Destination,
            "missing_destination",
            "Enter the destination.",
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
            "Enter the time en route.",
        )),
        Some(eet) if eet.total_minutes == 0 && plan.eta_utc_unix.is_none() => {
            issues.push(ValidationIssue::error(
                ValidationField::TotalEet,
                "zero_eet_requires_eta",
                "The time en route must be longer than 0:00.",
            ));
        }
        Some(_) => {}
    }
}

fn validate_item15(plan: &IcaoFlightPlan, issues: &mut Vec<ValidationIssue>) {
    if let Some(level_issue) = plan.cruising_level.validate_for_rules(plan.flight_rules) {
        issues.push(level_issue);
    }
    if let Some(problem) = level_problem(plan.cruising_level) {
        issues.push(ValidationIssue::error(
            ValidationField::CruisingLevel,
            problem.code,
            problem.message,
        ));
    }
    match RouteField::parse(&plan.route_raw) {
        Ok(route) => {
            validate_route_for_flight_service(&route, issues);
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

/// Hundreds of feet from which flight levels are used in the United States (14 CFR 91.121).
const FIRST_FLIGHT_LEVEL: u16 = 180;

struct LevelProblem {
    code: &'static str,
    message: String,
}

fn level_problem(level: CruisingLevel) -> Option<LevelProblem> {
    match level {
        CruisingLevel::FlightLevel(val) if val < FIRST_FLIGHT_LEVEL => Some(LevelProblem {
            code: "flight_level_below_18000_ft",
            message: format!(
                "Flight Service takes flight levels from F180 up. Write A{val:03} instead of F{val:03}."
            ),
        }),
        CruisingLevel::AltitudeHundredsFt(val) if val >= FIRST_FLIGHT_LEVEL => Some(LevelProblem {
            code: "altitude_from_18000_ft",
            message: format!(
                "Flight Service takes altitudes below 18,000 ft. Write F{val:03} instead of A{val:03}."
            ),
        }),
        _ => None,
    }
}

/// Longest route that Flight Service takes.
const MAX_ROUTE_CHARACTERS: usize = 558;

/// What ICAO allows in a route and Flight Service does not take.
fn validate_route_for_flight_service(route: &RouteField, issues: &mut Vec<ValidationIssue>) {
    for token in &route.tokens {
        for problem in token.levels().filter_map(level_problem) {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                problem.code,
                format!("{}: {}", token.to_icao(), problem.message),
            ));
        }
        if *token == RouteToken::Truncated {
            issues.push(ValidationIssue::error(
                ValidationField::Route,
                "truncated_route",
                "Flight Service needs the whole route. Write it to the destination instead of ending it with T.",
            ));
        }
    }
    if route.to_filed_text().len() > MAX_ROUTE_CHARACTERS {
        issues.push(ValidationIssue::error(
            ValidationField::Route,
            "filed_route_too_long",
            "The route is too long to file: with DCT between its points it has more than 558 characters.",
        ));
    }
    validate_mtr_brackets(&route.tokens, issues);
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
