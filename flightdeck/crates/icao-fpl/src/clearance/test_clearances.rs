//! Clearances and desks shared by the clearance unit tests.

use super::{
    ClearanceAvailability, ClearanceDesk, ClearanceError, ClearanceEvent, ClearanceFlight,
    ClearanceLimit, ClearedRoute, DepartureClearance, ExpectAltitude, FrequencyKhz, InitialClimb,
    ReleaseRestrictions, RequestWindowPolicy, SquawkCode,
};
use crate::plan::test_records::{DEPARTURE, T0, ifr_filed};
use crate::plan::{FlightPlanRecord, no_airways};

/// Inside the request window of [`ifr_filed`], which opens 30 minutes before [`DEPARTURE`].
pub(crate) const IN_WINDOW: i64 = DEPARTURE - 20 * 60;

/// "Cleared to KPNE as filed, maintain 3000, expect 6000 ten minutes after departure" for
/// [`ifr_filed`].
pub(crate) fn as_filed(revision: u32) -> DepartureClearance {
    DepartureClearance {
        callsign: "N918SK".to_owned(),
        departure: "KDOV".to_owned(),
        clearance_limit: ClearanceLimit::Airport {
            ident: "KPNE".to_owned(),
        },
        route: ClearedRoute::AsFiled,
        sid: None,
        initial_climb: InitialClimb::Maintain { altitude_ft: 3000 },
        expect_altitude: Some(ExpectAltitude {
            altitude_ft: 6000,
            minutes_after_departure: 10,
        }),
        departure_frequency_khz: Some(FrequencyKhz::new(132_425).unwrap()),
        squawk: SquawkCode::new("4271").unwrap(),
        release: ReleaseRestrictions::default(),
        issuing_facility: "Dover Approach".to_owned(),
        issued_at_unix: IN_WINDOW,
        revision,
        remarks: None,
        raw_text: "CLEARED TO KPNE AS FILED".to_owned(),
        is_simulated: false,
    }
}

/// [`as_filed`] with a full route instead.
pub(crate) fn rerouted(revision: u32, route_text: &str) -> DepartureClearance {
    DepartureClearance {
        route: ClearedRoute::FullRoute {
            route_text: route_text.to_owned(),
        },
        ..as_filed(revision)
    }
}

impl ClearanceDesk {
    /// [`Self::apply`] without airway data.
    pub(crate) fn after(&self, event: ClearanceEvent, now: i64) -> Result<Self, ClearanceError> {
        self.apply(event, now, &no_airways)
    }
}

pub(crate) fn received(clearance: DepartureClearance) -> ClearanceEvent {
    ClearanceEvent::ClearanceReceived {
        clearance: Box::new(clearance),
    }
}

pub(crate) fn offered() -> ClearanceEvent {
    ClearanceEvent::AvailabilityChanged {
        departure: "KDOV".to_owned(),
        availability: ClearanceAvailability::Offered { voice: None },
    }
}

pub(crate) fn replanned(record: &FlightPlanRecord) -> ClearanceEvent {
    ClearanceEvent::FlightPlanChanged {
        record: Box::new(record.clone()),
    }
}

/// Desk for [`ifr_filed`] at an airport that offers the service.
pub(crate) fn offered_desk() -> ClearanceDesk {
    ClearanceDesk::new(
        ClearanceFlight::from_record(&ifr_filed()),
        RequestWindowPolicy::default(),
    )
    .after(offered(), T0)
    .unwrap()
}

/// [`offered_desk`] after `clearance` was requested, received, and accepted.
pub(crate) fn accepted_desk(clearance: DepartureClearance) -> ClearanceDesk {
    let revision = clearance.revision;
    [
        ClearanceEvent::Requested,
        received(clearance),
        ClearanceEvent::Acknowledged { revision },
    ]
    .into_iter()
    .fold(offered_desk(), |desk, event| {
        desk.after(event, IN_WINDOW).unwrap()
    })
}
