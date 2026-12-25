//! Routes near Washington, from the points of the app to the answer of the bridge.

use icao_fpl::{
    AerodromeLocation, CruisingLevel, DcFrzRoute, FilingCommand, FlightPlanRecord, IcaoFlightPlan,
};
use serde_json::{Value, json};

use super::super::test_records::{T0, draft, filed, json_arg, take_json};
use super::super::{
    flightdeck_fpl_plan_form_reduce_json, flightdeck_fpl_prepare_wire_request_json,
};
use super::{RouteGeometry, policy_for};

const RIC: Value3 = ("KRIC", 37.505, -77.320);
const DOV: Value3 = ("KDOV", 39.130, -75.466);
const PNE: Value3 = ("KPNE", 40.082, -75.011);
const IAD: Value3 = ("KIAD", 38.944, -77.456);
const BWI: Value3 = ("KBWI", 39.175, -76.668);
const CGS: Value3 = ("KCGS", 38.981, -76.922);
type Value3 = (&'static str, f64, f64);

fn points(list: &[Value3]) -> Value {
    list.iter()
        .map(|(ident, lat, lon)| {
            json!({ "ident": ident, "latDeg": lat, "lonDeg": lon, "isMissedApproach": false })
        })
        .collect()
}

fn geometry_json(plan: &IcaoFlightPlan, via: &[Value3]) -> Value {
    json!({
        "departure": plan.departure.as_ref().map(AerodromeLocation::as_str),
        "routeRaw": plan.route_raw,
        "destination": plan.destination.as_ref().map(AerodromeLocation::as_str),
        "points": points(via),
        "alternates": [],
        "unresolved": [],
    })
}

fn flight(from: &str, to: &str) -> FlightPlanRecord {
    let mut record = draft();
    record.plan.departure = Some(AerodromeLocation::parse(from).unwrap());
    record.plan.destination = Some(AerodromeLocation::parse(to).unwrap());
    record.plan.route_raw = "DCT".to_owned();
    record
}

fn measure(plan: &IcaoFlightPlan, geometry: Value) -> Option<DcFrzRoute> {
    serde_json::from_value::<RouteGeometry>(geometry)
        .unwrap()
        .measure(plan)
}

fn signed_in() -> Value {
    json!({ "state": "authenticated", "user_id": "u-918", "expires_at_unix": T0 + 3600 })
}

fn request(command: &FilingCommand, geometry: Option<Value>) -> Value {
    let command = json_arg(command);
    let gate = json_arg(&signed_in());
    let geometry = geometry.map(|geometry| json_arg(&geometry));
    let geometry = geometry
        .as_ref()
        .map_or(core::ptr::null(), |text| text.as_ptr());
    // SAFETY: Valid C strings or null.
    take_json(unsafe {
        flightdeck_fpl_prepare_wire_request_json(command.as_ptr(), gate.as_ptr(), geometry, T0)
    })
}

fn file(record: &FlightPlanRecord) -> FilingCommand {
    FilingCommand::File {
        record: Box::new(record.clone()),
    }
}

#[test]
fn a_plan_goes_out_only_with_its_own_route() {
    let record = draft();
    let own = geometry_json(&record.plan, &[DOV, PNE]);
    assert_eq!(request(&file(&record), Some(own.clone()))["method"], "POST");

    let refusal = "could not be checked against the DC Flight Restricted Zone";
    for geometry in [
        None,
        Some(geometry_json(&flight("KRIC", "KPNE").plan, &[RIC, PNE])),
    ] {
        let reply = request(&file(&record), geometry);
        let message = reply["error"]["message"].as_str().unwrap().to_owned();
        assert!(message.contains(refusal), "{message}");
    }
    let mut rerouted = own;
    rerouted["routeRaw"] = json!("ENO");
    assert!(measure(&record.plan, rerouted).is_none());

    let cancel = FilingCommand::Cancel {
        record: Box::new(filed()),
    };
    assert_eq!(request(&cancel, None)["method"], "POST");
}

#[test]
fn a_leg_across_the_zone_is_not_filed() {
    let low = flight("KIAD", "KBWI");
    let geometry = geometry_json(&low.plan, &[IAD, BWI]);
    let reply = request(&file(&low), Some(geometry.clone()));
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains("Route around it"), "{message}");

    let mut high = low;
    high.plan.cruising_level = CruisingLevel::FlightLevel(240);
    assert_eq!(request(&file(&high), Some(geometry))["method"], "POST");
}

#[test]
fn an_amendment_is_checked_with_the_new_plan() {
    let record = filed();
    let mut proposed = record.plan.clone();
    proposed.destination = Some(AerodromeLocation::parse("KCGS").unwrap());
    let amend = FilingCommand::Amend {
        record: Box::new(record.clone()),
        proposed_plan: Box::new(proposed.clone()),
    };
    let reply = request(&amend, Some(geometry_json(&proposed, &[DOV, CGS])));
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains("703-771-3476"), "{message}");
    let old = serde_json::from_value(geometry_json(&record.plan, &[DOV, PNE])).unwrap();
    assert!(policy_for(&amend, Some(&old)).is_err());
}

#[test]
fn ends_and_alternates_inside_are_found_without_a_known_name() {
    let pad = ("DC99", 38.90, -77.00);
    let record = flight("KRIC", "DC99");
    let arriving = measure(&record.plan, geometry_json(&record.plan, &[RIC, pad])).unwrap();
    assert!(arriving.arrives_inside && !arriving.departs_inside);
    let record = flight("DC99", "KRIC");
    let leaving = measure(&record.plan, geometry_json(&record.plan, &[pad, RIC])).unwrap();
    assert!(leaving.departs_inside && !leaving.arrives_inside);

    let mut record = draft();
    record.plan.alternate_1 = Some(AerodromeLocation::parse("DC99").unwrap());
    let mut geometry = geometry_json(&record.plan, &[DOV, PNE]);
    geometry["alternates"] = points(&[pad]);
    assert!(measure(&record.plan, geometry).unwrap().alternate_inside);
}

#[test]
fn a_missed_approach_is_not_part_of_the_route() {
    let record = flight("KRIC", "KIAD");
    let mut geometry = geometry_json(&record.plan, &[RIC, ("CSN", 38.641, -77.866), IAD, CGS]);
    geometry["points"][3]["isMissedApproach"] = json!(true);
    let route = measure(&record.plan, geometry).unwrap();
    assert_eq!(route, DcFrzRoute::default());
}

#[test]
fn a_gap_near_the_zone_is_said_and_not_guessed() {
    let record = flight("KIAD", "KBWI");
    let mut geometry = geometry_json(&record.plan, &[IAD, BWI]);
    geometry["unresolved"] = json!(["XXXXX"]);
    let route = measure(&record.plan, geometry).unwrap();
    assert!(route.incomplete);
    assert_eq!(route.crossing_nm_from_end, None);

    // A point inside is flown, whatever is missing around it.
    let mut geometry = geometry_json(&record.plan, &[IAD, ("DCA", 38.859, -77.036), BWI]);
    geometry["unresolved"] = json!(["XXXXX"]);
    let route = measure(&record.plan, geometry).unwrap();
    assert!(route.crossing_nm_from_end.is_some());

    let west = flight("KSFO", "KLAX");
    let far = [("KSFO", 37.619, -122.375), ("KLAX", 33.943, -118.408)];
    let mut geometry = geometry_json(&west.plan, &far);
    geometry["unresolved"] = json!(["XXXXX"]);
    assert!(!measure(&west.plan, geometry).unwrap().incomplete);
}

#[test]
fn a_place_that_only_item_18_names_is_a_gap() {
    let record = flight("KRIC", "ZZZZ");
    let route = measure(&record.plan, geometry_json(&record.plan, &[RIC])).unwrap();
    assert!(route.incomplete);
    // Without navigation data no point is known at all.
    let record = flight("KRIC", "KBWI");
    let route = measure(&record.plan, geometry_json(&record.plan, &[])).unwrap();
    assert!(route.incomplete);
}

#[test]
fn an_empty_form_says_nothing_about_the_zone() {
    let mut record = draft();
    record.plan.departure = None;
    record.plan.destination = None;
    record.plan.route_raw = String::new();
    let route = measure(&record.plan, geometry_json(&record.plan, &[])).unwrap();
    assert_eq!(route, DcFrzRoute::default());
}

#[test]
fn the_form_shows_what_the_route_does() {
    let record = flight("KIAD", "KBWI");
    let form = |geometry: Value| {
        let init = json_arg(&json!({
            "record": record, "authGate": signed_in(), "routeGeometry": geometry
        }));
        // SAFETY: Valid C string and null.
        take_json(unsafe {
            flightdeck_fpl_plan_form_reduce_json(init.as_ptr(), core::ptr::null(), T0)
        })
    };
    let crossing = form(geometry_json(&record.plan, &[IAD, BWI]));
    assert_eq!(
        crossing["dcFrz"]["title"],
        "Route crosses the DC Flight Restricted Zone"
    );
    assert_eq!(crossing["dcFrz"]["unit"], Value::Null);
    let around = [IAD, ("MRB", 39.386, -77.848), BWI];
    assert_eq!(
        form(geometry_json(&record.plan, &around))["dcFrz"],
        Value::Null
    );
    assert_eq!(form(Value::Null)["dcFrz"], Value::Null);
}
