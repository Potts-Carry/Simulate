//! C-ABI entry points wrapping [`icao_fpl::protocol`] for Sans-I/O wire request preparation and response application.

use core::ffi::c_char;

use icao_fpl::{
    AuthSessionGate, FaaFssPolicy, FilingCommand, FlightPlanRecord, FplError, WireResponse,
    apply_wire_response, prepare_wire_request,
};
use serde_json::Value;

use super::frz::policy_for;
use super::{json_err, json_ok, read_optional_json, read_str};
use crate::bridge::FlightDeckByteBuffer;

/// Validates auth (`H-03`), ICAO fields, and lifecycle rules via `icao-fpl`, returning a transport-ready `WireRequest` JSON payload.
///
/// `route_geometry_json` holds the points of the plan that is sent. Without them no plan is filed,
/// amended or activated.
///
/// # Safety
///
/// Pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_prepare_wire_request_json(
    command_json: *const c_char,
    auth_gate_json: *const c_char,
    route_geometry_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    let (Some(cmd_s), Some(gate_s)) = (unsafe { read_str(command_json) }, unsafe {
        read_str(auth_gate_json)
    }) else {
        return json_err(
            "InvalidArgument",
            "command_json or auth_gate_json is null or invalid UTF-8",
        );
    };
    let cmd: FilingCommand = match serde_json::from_str(cmd_s) {
        Ok(c) => c,
        Err(err) => return json_err("InvalidJson", err),
    };
    let auth_gate: AuthSessionGate = match serde_json::from_str(gate_s) {
        Ok(g) => g,
        Err(err) => return json_err("InvalidJson", err),
    };
    // SAFETY: Guaranteed by the caller.
    let geometry = match unsafe { read_optional_json(route_geometry_json, "route_geometry_json") } {
        Ok(geometry) => geometry,
        Err(reply) => return reply,
    };
    let request = policy_for(&cmd, geometry.as_ref())
        .and_then(|policy| prepare_wire_request(&cmd, &auth_gate, &policy, now_unix));
    match request {
        Ok(req) => json_ok(&req),
        Err(FplError::Auth(auth_err)) => json_err("AuthError", auth_err),
        Err(err) => json_err("ProtocolError", err),
    }
}

/// Applies a relay [`WireResponse`] JSON payload onto a local [`FlightPlanRecord`], driving state transitions and 3-way merge.
///
/// If the relay response omits the `"kind"` tag, it is inferred deterministically from `command_json`.
///
/// # Safety
///
/// All pointers must be null or valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_apply_wire_response_json(
    record_json: *const c_char,
    command_json: *const c_char,
    response_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    let (Some(rec_s), Some(cmd_s), Some(res_s)) = (
        unsafe { read_str(record_json) },
        unsafe { read_str(command_json) },
        unsafe { read_str(response_json) },
    ) else {
        return json_err("InvalidArgument", "null or invalid UTF-8 argument");
    };
    let record: FlightPlanRecord = match serde_json::from_str(rec_s) {
        Ok(r) => r,
        Err(err) => return json_err("InvalidJson", err),
    };
    let cmd: FilingCommand = match serde_json::from_str(cmd_s) {
        Ok(c) => c,
        Err(err) => return json_err("InvalidJson", err),
    };
    let response = match parse_wire_response(res_s, &cmd) {
        Ok(r) => r,
        Err(err) => return json_err("InvalidJson", err),
    };
    match apply_wire_response(&record, &cmd, response, &FaaFssPolicy::default(), now_unix) {
        Ok(updated) => json_ok(&updated),
        Err(err) => json_err("ProtocolError", err),
    }
}

fn parse_wire_response(raw: &str, cmd: &FilingCommand) -> Result<WireResponse, serde_json::Error> {
    let mut val: Value = serde_json::from_str(raw)?;
    if let Value::Object(ref mut obj) = val
        && !obj.contains_key("kind")
    {
        let inferred = match cmd {
            FilingCommand::File { .. } => "filed",
            FilingCommand::Fetch { .. } => "fetched",
            FilingCommand::Amend { .. }
            | FilingCommand::Activate { .. }
            | FilingCommand::Cancel { .. }
            | FilingCommand::Close { .. } => "transitioned",
        };
        obj.insert("kind".to_owned(), Value::String(inferred.to_owned()));
    }
    serde_json::from_value(val)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use core::slice;
    use icao_fpl::{
        AerodromeLocation, AircraftTypeDesignator, AvionicsEquipment, DepartureSchedule,
        DurationHm, Field18Defaults, PilotContact, PilotProfile, PlanId, SurvivalAndAppearance,
        UserId, UserVehicle, VehicleId, VehicleIdentity, VehiclePerformance,
        WakeTurbulenceCategory,
    };
    use serde_json::json;
    use std::ffi::CString;

    const T0: i64 = 1_780_000_000;

    fn take_json(buf: FlightDeckByteBuffer) -> Value {
        let v = if buf.ptr.is_null() {
            Value::Null
        } else {
            // SAFETY: Buffer allocated in this crate by `FlightDeckByteBuffer::from_vec`.
            serde_json::from_slice(unsafe { slice::from_raw_parts(buf.ptr, buf.len) }).unwrap()
        };
        // SAFETY: Freeing buffer once.
        unsafe { super::super::super::flightdeck_byte_buffer_free(buf) };
        v
    }

    fn sample_draft() -> FlightPlanRecord {
        let uid = UserId::new("u-ffi-proto").unwrap();
        let vehicle = UserVehicle {
            id: VehicleId::new("v-ffi-proto").unwrap(),
            owner_user_id: uid.clone(),
            display_name: "Skyhawk".to_owned(),
            is_default: true,
            identity: VehicleIdentity {
                registration: "N172SP".to_owned(),
                default_callsign: None,
                aircraft_type: AircraftTypeDesignator::Icao("C172".to_owned()),
                wake_turbulence: WakeTurbulenceCategory::Light,
                icao24_hex: None,
                home_base: None,
            },
            avionics: AvionicsEquipment::default(),
            field18_defaults: Field18Defaults::default(),
            sar: SurvivalAndAppearance {
                color_and_markings: "WHITE:BLUE".to_owned(),
                ..SurvivalAndAppearance::default()
            },
            performance: VehiclePerformance::default(),
        };
        let mut pilot = PilotProfile::new(uid.clone());
        pilot.contact = PilotContact {
            full_name: "Alice Flyer".to_owned(),
            phone: "555-1234".to_owned(),
            home_base: "N51".to_owned(),
            home_base_phone: None,
        };
        let mut rec =
            FlightPlanRecord::new_draft(PlanId::new("ffi-p1").unwrap(), uid, &vehicle, &pilot, T0);
        rec.plan.departure = Some(AerodromeLocation::parse("N51").unwrap());
        rec.plan.destination = Some(AerodromeLocation::parse("KDOV").unwrap());
        rec.plan.departure_schedule = DepartureSchedule::from_minutes_from_now(T0, 30, 0, "UTC");
        rec.plan.route_raw = "DCT".to_owned();
        rec.plan.total_eet = Some(DurationHm::from_hm(1, 0));
        rec.plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 0));
        rec.plan.supplementary.persons_on_board = "2".to_owned();
        rec
    }

    #[test]
    fn protocol_c_abi_blocks_signed_out_and_handles_untagged_responses() {
        let draft = sample_draft();
        let file_cmd = FilingCommand::File {
            record: Box::new(draft.clone()),
        };
        let cmd_c = CString::new(serde_json::to_string(&file_cmd).unwrap()).unwrap();
        let signed_out_c =
            CString::new(serde_json::to_string(&AuthSessionGate::SignedOut).unwrap()).unwrap();
        let geometry = json!({
            "departure": "N51", "routeRaw": "DCT", "destination": "KDOV",
            "points": [], "alternates": [], "unresolved": []
        });
        let geometry_c = CString::new(geometry.to_string()).unwrap();
        // SAFETY: Valid C strings.
        let blocked = take_json(unsafe {
            flightdeck_fpl_prepare_wire_request_json(
                cmd_c.as_ptr(),
                signed_out_c.as_ptr(),
                geometry_c.as_ptr(),
                T0,
            )
        });
        assert_eq!(blocked["error"]["code"], "AuthError");

        let gate = AuthSessionGate::Authenticated {
            user_id: draft.owner_user_id.clone(),
            expires_at_unix: Some(T0 + 3600),
        };
        let gate_c = CString::new(serde_json::to_string(&gate).unwrap()).unwrap();
        // SAFETY: Valid C strings.
        let wire_req = take_json(unsafe {
            flightdeck_fpl_prepare_wire_request_json(
                cmd_c.as_ptr(),
                gate_c.as_ptr(),
                geometry_c.as_ptr(),
                T0,
            )
        });
        assert_eq!(wire_req["method"], "POST");
        assert_eq!(wire_req["path"], "v1/fpl/file");
        assert_eq!(
            wire_req["body"]["icaoFlightPlan"]["aircraftEquipment"],
            "SG"
        );

        let rec_c = CString::new(serde_json::to_string(&draft).unwrap()).unwrap();
        let raw_resp_c = CString::new(
            json!({
                "flightIdentifier": "101_202_303",
                "beaconCode": "1207",
                "versionStamp": "20261215120000000",
                "status": "PROPOSED"
            })
            .to_string(),
        )
        .unwrap();
        // SAFETY: Valid C strings.
        let filed_json = take_json(unsafe {
            flightdeck_fpl_apply_wire_response_json(
                rec_c.as_ptr(),
                cmd_c.as_ptr(),
                raw_resp_c.as_ptr(),
                T0,
            )
        });
        assert_eq!(filed_json["filing"]["kind"], "filed");
        assert_eq!(
            filed_json["filing"]["meta"]["provider_plan_id"],
            "101_202_303"
        );
        assert_eq!(
            filed_json["filing"]["meta"]["version_stamp"],
            "20261215120000000"
        );
        assert_eq!(filed_json["filing"]["meta"]["beacon_code"], "1207");
    }
}
