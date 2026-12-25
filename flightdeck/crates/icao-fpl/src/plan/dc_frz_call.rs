//! What the pilot has told Washington Center about a plan that enters the DC FRZ.
//!
//! This is the pilot's own note. Nothing in it comes from the FAA or from Flight Service, so it
//! never turns a plan into a filed one.

use serde::{Deserialize, Serialize};

use crate::plan::time_util::unix_to_civil;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan};

/// The version of a plan that was mailed to or read to the Flight Data Unit, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DcFrzCall {
    /// The `(FPL-…)` text as it was then. A plan that reads differently now has changed since.
    pub message: String,
    /// When the pilot mailed or copied the text (UTC UNIX seconds).
    #[serde(default)]
    pub prepared_at_unix: Option<i64>,
    /// When the pilot confirmed that the unit has the plan (UTC UNIX seconds).
    #[serde(default)]
    pub confirmed_at_unix: Option<i64>,
}

impl IcaoFlightPlan {
    /// The `(FPL-…)` text for the Flight Data Unit. It always names the date of flight, because
    /// the text is read on another day than the flight, and does not change with the clock.
    #[must_use]
    pub fn dc_frz_message(&self) -> String {
        let mut dated = self.clone();
        if dated
            .field18
            .dof
            .as_deref()
            .is_none_or(|dof| dof.trim().is_empty())
        {
            dated.field18.dof = self
                .departure_schedule
                .departure_utc_unix
                .map(|utc| unix_to_civil(utc, 0).format_yymmdd());
        }
        let now = self.departure_schedule.departure_utc_unix.unwrap_or(0);
        dated.to_ats_message(now).text
    }
}

impl FlightPlanRecord {
    /// Notes that the pilot mailed or copied the text of the plan as it is now.
    pub fn mark_dc_frz_text_sent(&mut self, now_unix: i64) {
        self.dc_frz_call = Some(DcFrzCall {
            message: self.plan.dc_frz_message(),
            prepared_at_unix: Some(now_unix),
            confirmed_at_unix: None,
        });
    }

    /// Notes that the pilot heard on the phone that Washington Center has the plan as it is now.
    pub fn confirm_dc_frz_call(&mut self, now_unix: i64) {
        let message = self.plan.dc_frz_message();
        let prepared_at_unix = self
            .dc_frz_call
            .take()
            .filter(|call| call.message == message)
            .and_then(|call| call.prepared_at_unix);
        self.dc_frz_call = Some(DcFrzCall {
            message,
            prepared_at_unix,
            confirmed_at_unix: Some(now_unix),
        });
    }
}
