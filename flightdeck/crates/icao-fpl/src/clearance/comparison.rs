//! What a clearance changes, compared with the filed plan and with the revision before it.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::clearance::message::{feet_text, zulu_text};
use crate::clearance::route::diff_routes;
use crate::clearance::{
    ClearanceLimit, DepartureClearance, ElementChange, HeldClearance, InitialClimb, RouteElement,
    SidAssignment, SquawkCode,
};
use crate::plan::AirwayPoints;

/// The cleared cruise altitude against the filed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AltitudeComparison {
    /// The clearance gives no altitude of its own ("climb via SID").
    NotStated,
    /// Same as filed.
    AsFiled {
        /// Altitude in feet.
        altitude_ft: u32,
    },
    /// Different from the filed altitude.
    Changed {
        /// Filed altitude in feet, if one was filed.
        filed_ft: Option<u32>,
        /// Cleared or expected altitude in feet.
        cleared_ft: u32,
    },
}

/// A clearance against the plan it was issued for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiledPlanComparison {
    /// True when route, altitude, and clearance limit are all as filed and every word was read. An
    /// assigned procedure that was not filed counts as a route change, even if ATC worded the rest
    /// "as filed".
    pub is_as_filed: bool,
    /// The two routes merged in flying order.
    pub route: Vec<RouteElement>,
    /// Altitude comparison.
    pub altitude: AltitudeComparison,
    /// The clearance limit, when it is not the filed destination.
    pub changed_limit: Option<ClearanceLimit>,
    /// Words of the route clearance that were not understood, so [`Self::route`] lacks them.
    pub unread: Vec<String>,
}

/// Clearance element that differs between two revisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClearanceField {
    /// Clearance limit.
    ClearanceLimit,
    /// Assigned departure procedure.
    Sid,
    /// First altitude instruction.
    InitialClimb,
    /// Altitude to expect.
    ExpectAltitude,
    /// Departure frequency.
    DepartureFrequency,
    /// Transponder code.
    Squawk,
    /// Hold for release.
    HoldForRelease,
    /// Release time.
    ReleaseTime,
    /// Void time.
    VoidTime,
    /// Expect Departure Clearance Time.
    Edct,
    /// Remarks.
    Remarks,
}

/// One changed element, as display text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceFieldChange {
    /// The element.
    pub field: ClearanceField,
    /// Text in the earlier revision; `None` when it had none.
    pub before: Option<String>,
    /// Text in the newer revision; `None` when it was withdrawn.
    pub after: Option<String>,
}

/// What changed between two revisions of a clearance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionDiff {
    /// Earlier revision number.
    pub from_revision: u32,
    /// Newer revision number.
    pub to_revision: u32,
    /// True when the pilot had accepted the earlier revision.
    pub was_acknowledged: bool,
    /// True when the route differs.
    pub route_changed: bool,
    /// The two routes merged in flying order.
    pub route: Vec<RouteElement>,
    /// Every other element that differs.
    pub changes: Vec<ClearanceFieldChange>,
}

impl HeldClearance {
    /// Compares the clearance with the filed plan. `airways` tells when an airway and a list of
    /// points are the same way.
    #[must_use]
    pub fn against_filed_plan(&self, airways: &AirwayPoints<'_>) -> FiledPlanComparison {
        let filed = &self.issued_for.filed;
        let route = diff_routes(&filed.route, &self.route.text, airways);
        let altitude = match self.clearance.cleared_altitude_ft() {
            None => AltitudeComparison::NotStated,
            Some(altitude_ft) if filed.cruise_altitude_ft == Some(altitude_ft) => {
                AltitudeComparison::AsFiled { altitude_ft }
            }
            Some(cleared_ft) => AltitudeComparison::Changed {
                filed_ft: filed.cruise_altitude_ft,
                cleared_ft,
            },
        };
        let limit = &self.clearance.clearance_limit;
        let limit_is_destination = matches!(limit, ClearanceLimit::Airport { ident }
            if filed.destination.as_deref().is_some_and(|d| super::flight::same_ident(d, ident)));
        let changed_limit = (!limit_is_destination).then(|| limit.clone());
        FiledPlanComparison {
            is_as_filed: !has_changes(&route)
                && !matches!(altitude, AltitudeComparison::Changed { .. })
                && changed_limit.is_none()
                && self.route.unread.is_empty(),
            route,
            altitude,
            changed_limit,
            unread: self.route.unread.clone(),
        }
    }

    /// Compares the clearance with the revision it replaced, with `airways` as in
    /// [`Self::against_filed_plan`].
    #[must_use]
    pub fn against_previous(&self, airways: &AirwayPoints<'_>) -> Option<RevisionDiff> {
        let previous = self.previous.as_ref()?;
        let route = diff_routes(&previous.route.text, &self.route.text, airways);
        Some(RevisionDiff {
            from_revision: previous.clearance.revision,
            to_revision: self.clearance.revision,
            was_acknowledged: previous.acknowledged_at_unix.is_some(),
            route_changed: has_changes(&route),
            route,
            changes: changed_fields(&previous.clearance, &self.clearance),
        })
    }
}

fn has_changes(route: &[RouteElement]) -> bool {
    route.iter().any(|e| e.change != ElementChange::Unchanged)
}

fn changed_fields(
    before: &DepartureClearance,
    after: &DepartureClearance,
) -> Vec<ClearanceFieldChange> {
    field_texts(before)
        .into_iter()
        .zip(field_texts(after))
        .filter(|((_, before), (_, after))| before != after)
        .map(|((field, before), (_, after))| ClearanceFieldChange {
            field,
            before,
            after,
        })
        .collect()
}

/// Every comparable element as display text, always in the same order.
fn field_texts(clearance: &DepartureClearance) -> [(ClearanceField, Option<String>); 11] {
    let release = &clearance.release;
    [
        (
            ClearanceField::ClearanceLimit,
            Some(clearance.clearance_limit.ident().to_owned()),
        ),
        (
            ClearanceField::Sid,
            clearance.sid.as_ref().map(SidAssignment::text),
        ),
        (
            ClearanceField::InitialClimb,
            Some(clearance.initial_climb.text()),
        ),
        (
            ClearanceField::ExpectAltitude,
            clearance.expect_altitude.map(|expect| {
                format!(
                    "{} {} min after departure",
                    feet_text(expect.altitude_ft),
                    expect.minutes_after_departure
                )
            }),
        ),
        (
            ClearanceField::DepartureFrequency,
            clearance.departure_frequency_khz.map(|f| f.to_string()),
        ),
        (
            ClearanceField::Squawk,
            Some(SquawkCode::as_str(&clearance.squawk).to_owned()),
        ),
        (
            ClearanceField::HoldForRelease,
            release
                .hold_for_release
                .then(|| "Hold for release".to_owned()),
        ),
        (
            ClearanceField::ReleaseTime,
            release.release_time_unix.map(zulu_text),
        ),
        (
            ClearanceField::VoidTime,
            release.void_time_unix.map(zulu_text),
        ),
        (ClearanceField::Edct, release.edct_unix.map(zulu_text)),
        (ClearanceField::Remarks, clearance.remarks.clone()),
    ]
}

impl SidAssignment {
    /// Display text (`PORTT4.DIXIE`).
    #[must_use]
    pub fn text(&self) -> String {
        self.transition.as_ref().map_or_else(
            || self.name.clone(),
            |transition| format!("{}.{transition}", self.name),
        )
    }
}

impl InitialClimb {
    /// Display text (`Maintain 3,000 ft`).
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Maintain { altitude_ft } => format!("Maintain {}", feet_text(*altitude_ft)),
            Self::ClimbViaSid {
                top_altitude_ft: Some(top),
            } => format!("Climb via SID except maintain {}", feet_text(*top)),
            Self::ClimbViaSid {
                top_altitude_ft: None,
            } => "Climb via SID".to_owned(),
        }
    }
}
