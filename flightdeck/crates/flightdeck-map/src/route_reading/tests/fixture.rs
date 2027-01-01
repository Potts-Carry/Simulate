//! A small world with airports, fixes, airways and procedures.

use crate::cifp::CifpDatabase;
use crate::flight_plan::{
    FlightPlanAction, FlightPlanState, FlightPlanWaypoint, format_icao_route, reduce,
};
use crate::navdata::{NavdataCycleWindow, NavdataStore};
use flightdeck_ownship::planet::PlanetaryReference;

use super::packs::{points_pack, procedures_pack};
use crate::route_reading::{PointIds, RouteReadRequest, RouteReading, RouteSources, RouteText};

fn navdata() -> NavdataStore {
    let mut store = NavdataStore::default();
    let cycle = NavdataCycleWindow {
        airac_code: "2613".to_owned(),
        effective_date: "2026-12-24".to_owned(),
        effective_from_utc_s: 0.0,
        effective_until_utc_s: 1e12,
    };
    assert!(
        store.load_simwpt(&points_pack(), cycle),
        "the fixture is a pack"
    );
    store
}

pub(super) fn procedures() -> CifpDatabase {
    CifpDatabase::from_bytes(procedures_pack()).unwrap()
}

/// Reads `text` in this world.
pub(super) fn read(text: RouteText) -> RouteReading {
    read_request(&RouteReadRequest {
        text,
        point_ids: PointIds::starting_at("00000000-0000-4000-8000-0000000000FF").unwrap(),
        user_points: Vec::new(),
        near: Some((40.0, -75.0)),
        can_use_navdata: true,
        now_utc_s: 1_000.0,
    })
}

pub(super) fn read_request(request: &RouteReadRequest) -> RouteReading {
    let (navdata, procedures) = (navdata(), procedures());
    RouteSources {
        navdata: &navdata,
        procedures: Some(&procedures),
        planet: PlanetaryReference::earth_wgs84_egm96(),
    }
    .read(request)
}

/// Reads the three fields of a flight plan from `KQQA | SBJ V3 MXE | KQQB`, where `-` is nothing.
pub(super) fn plan(fields: &str) -> RouteReading {
    let fields: Vec<&str> = fields.split('|').map(str::trim).collect();
    let end = |place: usize| (fields[place] != "-").then(|| fields[place].to_owned());
    read(RouteText::FlightPlan {
        departure: end(0),
        route: fields[1].to_owned(),
        destination: end(2),
    })
}

pub(super) fn state_of(reading: RouteReading) -> FlightPlanState {
    FlightPlanState {
        waypoints: reading.waypoints,
        active_waypoint_index: 1,
        destination_runway: None,
        active_departure_procedure: None,
        active_arrival_procedure: None,
        active_approach_procedure: None,
        direct_to_origin: None,
        direct_to_intercept_deg: None,
        sequencing_suspended: false,
        active_hold: None,
        parallel_offset_nm: 0.0,
        unread: reading.unread,
        route_revision: 0,
        body_radius_meters: 6_371_000.0,
    }
}

pub(super) fn edited(state: &FlightPlanState, action: FlightPlanAction) -> FlightPlanState {
    reduce(state.clone(), action).state
}

/// The three fields of the flight plan for a route.
pub(super) fn written(state: &FlightPlanState) -> String {
    let text = format_icao_route(&state.waypoints, None, None, &state.unread);
    let end = |name: Option<String>| name.unwrap_or_else(|| "-".to_owned());
    format!(
        "{} | {} | {}",
        end(text.departure),
        text.route_raw,
        end(text.destination)
    )
}

pub(super) fn idents(route: &[FlightPlanWaypoint]) -> String {
    let idents: Vec<&str> = route.iter().map(|point| point.ident.as_str()).collect();
    idents.join(" ")
}
