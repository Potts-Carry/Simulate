//! The filing page for a plan that the DC FRZ keeps out of online filing.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::error::{ValidationField, ValidationIssue, ValidationSeverity};
use crate::icao::{AerodromeLocation, CruisingLevel, FlightRules};
use crate::plan::dc_frz_call::DcFrzCall;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};
use crate::policy::dc_frz::contacts;
use crate::policy::{DcFrzRoute, DcFrzUse};

/// What the page shows about the DC FRZ, in words that are ready to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzFilingView {
    /// What stands in the way.
    pub title: String,
    /// Why, and what to do about it.
    pub detail: String,
    /// The steps with the Flight Data Unit. `None` when the unit does not take the flight.
    pub unit: Option<DcFrzUnitView>,
    /// The rules of the zone.
    pub notice: DcFrzLink,
    /// Replaces "Not filed" once the pilot has given the plan to the unit.
    pub headline: Option<DcFrzHeadline>,
}

/// State of a plan that Flight Service does not know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzHeadline {
    /// The state.
    pub title: String,
    /// What it means.
    pub detail: String,
}

/// A page on the web.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzLink {
    /// Name of the page.
    pub label: String,
    /// Address of the page.
    pub url: String,
}

/// Filing by phone, step by step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzUnitView {
    /// Call that files the plan.
    pub call: DcFrzPhone,
    /// Mail that saves dictating the plan.
    pub mail: DcFrzMail,
    /// Call for the clearance and the squawk.
    pub clearance: DcFrzPhone,
    /// What to know before the call.
    pub checklist: Vec<String>,
    /// How far the pilot is.
    pub step: DcFrzStep,
    /// The step in words. `None` before the first one.
    pub step_text: Option<String>,
    /// When the pilot took that step (UTC UNIX seconds).
    pub step_at_unix: Option<i64>,
}

/// A number to call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzPhone {
    /// Whom the button calls.
    pub label: String,
    /// The number, for a device that cannot call.
    pub number: String,
    /// `tel:` address.
    pub url: String,
}

/// The mail with the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DcFrzMail {
    /// Address of the unit.
    pub to: String,
    /// Subject line.
    pub subject: String,
    /// The flight plan message.
    pub body: String,
    /// `mailto:` address with all of the above.
    pub url: String,
    /// What the pilot has to know about the mail.
    pub note: String,
    /// What is still missing in the message. `None` when it is complete.
    pub blocked_reason: Option<String>,
}

/// How far the pilot is with the Flight Data Unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DcFrzStep {
    /// Nothing was done.
    NotStarted,
    /// The text of this plan went out by mail or was copied.
    Prepared,
    /// The pilot confirmed that the unit has this plan.
    Confirmed,
    /// The plan is another one than the unit was given.
    Changed,
}

/// Builds the view, or returns `None` when the zone does not concern the plan. `issues` are the
/// problems of the plan.
pub(super) fn dc_frz_view(
    record: &FlightPlanRecord,
    route: DcFrzRoute,
    issues: &[ValidationIssue],
) -> Option<DcFrzFilingView> {
    let notice = DcFrzLink {
        label: contacts::NOTICE_NAME.to_owned(),
        url: contacts::NOTICE_URL.to_owned(),
    };
    Some(match DcFrzUse::of(&record.plan, route)? {
        DcFrzUse::PassingThrough => DcFrzFilingView {
            title: "Route crosses the DC Flight Restricted Zone".to_owned(),
            detail: format!(
                "Flights may not pass through it below FL180. Route around it. Operators with an authorization of the FAA or TSA file with Washington Center by phone, {}.",
                contacts::FLIGHT_DATA_UNIT.number
            ),
            unit: None,
            notice,
            headline: None,
        },
        DcFrzUse::Airport => {
            let unit = unit_view(record, issues);
            DcFrzFilingView {
                title: "File by phone with Washington Center".to_owned(),
                detail: "This flight goes into the DC Flight Restricted Zone. Its plan cannot be filed, changed or activated online.".to_owned(),
                headline: headline(record, unit.step),
                unit: Some(unit),
                notice,
            }
        }
    })
}

fn unit_view(record: &FlightPlanRecord, issues: &[ValidationIssue]) -> DcFrzUnitView {
    let message = record.plan.dc_frz_message();
    let (step, step_text, step_at_unix) = step_of(record.dc_frz_call.as_ref(), &message);
    DcFrzUnitView {
        call: phone("Call Washington Center", contacts::FLIGHT_DATA_UNIT),
        mail: mail(&record.plan, message, issues),
        clearance: phone("Call Potomac Approach", contacts::POTOMAC_CLEARANCE),
        checklist: checklist(&record.plan),
        step,
        step_text: step_text.map(str::to_owned),
        step_at_unix,
    }
}

fn step_of(
    call: Option<&DcFrzCall>,
    message: &str,
) -> (DcFrzStep, Option<&'static str>, Option<i64>) {
    let Some(call) = call else {
        return (DcFrzStep::NotStarted, None, None);
    };
    let at = call.confirmed_at_unix.or(call.prepared_at_unix);
    let (step, text) = match (call.message == message, call.confirmed_at_unix.is_some()) {
        (true, true) => (
            DcFrzStep::Confirmed,
            "You confirmed that Washington Center has this plan.",
        ),
        (true, false) => (
            DcFrzStep::Prepared,
            "The text went to your mail or was copied. Washington Center has the plan only after your call.",
        ),
        (false, true) => (
            DcFrzStep::Changed,
            "The plan changed after your call. Call Washington Center again.",
        ),
        (false, false) => (
            DcFrzStep::Changed,
            "The plan changed after the mail. Send the new text, or read it out on the phone.",
        ),
    };
    (step, Some(text), at)
}

fn headline(record: &FlightPlanRecord, step: DcFrzStep) -> Option<DcFrzHeadline> {
    let was_confirmed = record
        .dc_frz_call
        .as_ref()
        .is_some_and(|call| call.confirmed_at_unix.is_some());
    // A plan that Flight Service has keeps the state that Flight Service gives it.
    if !was_confirmed || record.filing.remote_status().is_some() {
        return None;
    }
    let (title, detail) = if step == DcFrzStep::Confirmed {
        (
            "With Washington Center",
            "You gave it by phone. Flight Service does not have this plan.",
        )
    } else {
        (
            "Changed since your call",
            "Washington Center has an older version of this plan.",
        )
    };
    Some(DcFrzHeadline {
        title: title.to_owned(),
        detail: detail.to_owned(),
    })
}

fn phone(label: &str, line: contacts::PhoneLine) -> DcFrzPhone {
    DcFrzPhone {
        label: label.to_owned(),
        number: line.number.to_owned(),
        url: format!("tel:{}", line.dial),
    }
}

fn mail(plan: &IcaoFlightPlan, body: String, issues: &[ValidationIssue]) -> DcFrzMail {
    let to = contacts::FLIGHT_DATA_UNIT_MAIL;
    let subject = format!("{} ICAO FRZ flight plan", plan.flight_rules.as_str());
    DcFrzMail {
        url: mailto(to, &subject, &body),
        to: to.to_owned(),
        subject,
        body,
        note: "The mail can go out up to 21 hours before the flight, and you still have to call. The address is from AOPA, not from the FAA. Ask on your first call whether it is right.".to_owned(),
        blocked_reason: issues
            .iter()
            .find(|issue| issue.severity == ValidationSeverity::Error && is_in_message(&issue.field))
            .map(|issue| issue.message.clone()),
    }
}

/// The message holds Items 7 to 18. Flight Service alone asks for the rest.
fn is_in_message(field: &ValidationField) -> bool {
    !matches!(
        field,
        ValidationField::FuelEndurance
            | ValidationField::PersonsOnBoard
            | ValidationField::AircraftColor
            | ValidationField::SupplementalRemarks
            | ValidationField::SurvivalEquipment
            | ValidationField::PilotData
            | ValidationField::PilotName
            | ValidationField::PilotPhone
            | ValidationField::PilotHomeBase
            | ValidationField::ArrivalLocation
            | ValidationField::Authentication
    )
}

fn checklist(plan: &IcaoFlightPlan) -> Vec<String> {
    let mut lines = vec![
        "Have your PIN ready. Say it only on the phone, and never write it in the mail.".to_owned(),
        "Call before takeoff. The unit takes no plans from aircraft in flight.".to_owned(),
    ];
    if plan.cruising_level == CruisingLevel::Vfr {
        lines.push(
            "The plan names no altitude. Add it to the ATC remarks, for example VFR 030."
                .to_owned(),
        );
    }
    for gate in contacts::ZONE_GATES {
        if is_airport(plan.departure.as_ref(), gate.airport)
            || is_airport(plan.destination.as_ref(), gate.airport)
        {
            lines.push(gate.sector.to_owned());
        }
    }
    if plan.flight_rules == FlightRules::Vfr {
        lines.push(format!(
            "A VFR plan with the unit ends at an SFRA gate or at an airport in the SFRA. File the rest of the flight with Flight Service, {}, which also searches for you if you are overdue.",
            contacts::FLIGHT_SERVICE.number
        ));
    }
    lines.push(
        "Get the clearance and the squawk by phone from Potomac Approach right before takeoff."
            .to_owned(),
    );
    lines
}

/// Whether `place` is the airport known as `code`, with or without the leading `K`.
fn is_airport(place: Option<&AerodromeLocation>, code: &str) -> bool {
    place.is_some_and(|place| {
        let name = place.as_str();
        name == code || name.strip_prefix('K') == Some(code)
    })
}

/// Everything but unreserved characters is escaped, so that text from the plan cannot add a
/// recipient or another header.
fn mailto(to: &str, subject: &str, body: &str) -> String {
    format!(
        "mailto:{to}?subject={}&body={}",
        percent_encoded(subject),
        percent_encoded(&body.replace('\n', "\r\n"))
    )
}

fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
