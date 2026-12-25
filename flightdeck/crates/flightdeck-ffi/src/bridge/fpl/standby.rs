//! C-ABI entry points for ICAO Item 15 route tokenization/validation and standby-slot staging.

use core::ffi::c_char;
use core::{slice, str};

use flightdeck_core::FlightDeckSession;
use icao_fpl::{
    FiledFlight, FiledPlanMeta, FlightPlanRecord, IcaoFlightPlan, ParsedAtcAmendment, RouteField,
    RouteToken, ValidationIssue, read_atc_amendment,
};
use serde::Serialize;

use super::super::FlightDeckByteBuffer;
use super::super::cifp::FlightDeckCifpDb;
use super::{json_err, json_ok, read_json, read_str, route_data};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ParsedIcaoRouteResult {
    valid: bool,
    tokens: Vec<RouteToken>,
    issues: Vec<ValidationIssue>,
    canonical: String,
}

/// Parses and validates an ICAO Doc 4444 Item 15 route string, returning per-token classifications
/// even when whole-route validation reports issues (e.g. an unbracketed MTR or a single invalid token).
///
/// # Safety
///
/// `raw_route_utf8` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_parse_route_json(
    raw_route_utf8: *const c_char,
) -> FlightDeckByteBuffer {
    let Some(raw) = (unsafe { read_str(raw_route_utf8) }) else {
        return json_err("InvalidArgument", "raw_route_utf8 is null or invalid UTF-8");
    };
    let result = match RouteField::parse(raw) {
        Ok(field) => {
            let canonical = field.to_icao();
            ParsedIcaoRouteResult {
                valid: true,
                tokens: field.tokens,
                issues: Vec::new(),
                canonical,
            }
        }
        Err(issues) => {
            let mut tokens = Vec::new();
            for part in raw.split_whitespace() {
                if let Ok(tok) = RouteToken::parse(part) {
                    tokens.push(tok);
                }
            }
            let canonical = RouteField {
                tokens: tokens.clone(),
            }
            .to_icao();
            ParsedIcaoRouteResult {
                valid: false,
                tokens,
                issues,
                canonical,
            }
        }
    };
    json_ok(&result)
}

/// Updates filing metadata from an external sync snapshot while staging operational changes into
/// `record.standby` (`StandbySlotSource::AtcAmendment`) instead of overwriting `record.plan`.
///
/// # Safety
///
/// All pointers must be null or valid NUL-terminated UTF-8 C strings (`remote_meta_json`,
/// `label_utf8`, and `note_utf8` may be null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_stage_external_amendment_standby_json(
    record_json: *const c_char,
    remote_plan_json: *const c_char,
    remote_meta_json: *const c_char,
    label_utf8: *const c_char,
    note_utf8: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    let (Some(rec_s), Some(rp_s)) = (unsafe { read_str(record_json) }, unsafe {
        read_str(remote_plan_json)
    }) else {
        return json_err("InvalidArgument", "null or non-UTF8 argument");
    };
    let record: FlightPlanRecord = match serde_json::from_str(rec_s) {
        Ok(r) => r,
        Err(err) => return json_err("InvalidJson", err),
    };
    let remote_plan: IcaoFlightPlan = match serde_json::from_str(rp_s) {
        Ok(p) => p,
        Err(err) => return json_err("InvalidJson", err),
    };
    let remote_meta: Option<FiledPlanMeta> = match unsafe { read_str(remote_meta_json) } {
        Some(m) if !m.trim().is_empty() => match serde_json::from_str(m) {
            Ok(parsed) => Some(parsed),
            Err(err) => return json_err("InvalidJson", err),
        },
        _ => None,
    };
    let label = unsafe { read_str(label_utf8) }
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("ATC Amendment");
    let note = unsafe { read_str(note_utf8) }
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    json_ok(&record.stage_external_amendment_in_standby(
        remote_plan,
        remote_meta,
        label,
        note,
        now_unix,
    ))
}

unsafe fn read_utf8_slice<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    if len == 0 {
        return Some("");
    }
    // SAFETY: Caller guarantees `ptr` is valid for `len` bytes.
    str::from_utf8(unsafe { slice::from_raw_parts(ptr, len) }).ok()
}

/// An amendment, and the plan of the record with it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadAmendment {
    amendment: ParsedAtcAmendment,
    plan: IcaoFlightPlan,
    note: String,
}

/// Reads a pasted clearance, PDC, or reroute for the flight plan `record_json`. Returns the
/// `amendment`, the `plan` with it, and the `note` for the standby slot. The record is not changed.
///
/// `session` has the points that tell a point of the route from plain language, and may be null.
/// `airways` finds where the text joins the filed route between two of its points; null when no
/// navigation data is loaded. A text that changes nothing in a flight plan returns an error
/// envelope with code `NothingToAmend`.
///
/// # Safety
///
/// `session` must be null or a valid [`FlightDeckSession`] pointer, and `airways` null or a live
/// pointer returned by `flightdeck_cifp_open_*`. `text_ptr` must be null or valid for `text_len` bytes, and `record_json` null or a NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_fpl_read_atc_amendment_json(
    session: *const FlightDeckSession,
    airways: *const FlightDeckCifpDb,
    text_ptr: *const u8,
    text_len: usize,
    record_json: *const c_char,
    now_unix: i64,
) -> FlightDeckByteBuffer {
    // SAFETY: Guaranteed by the caller.
    let Some(text) = (unsafe { read_utf8_slice(text_ptr, text_len) }) else {
        return json_err("InvalidArgument", "text_ptr is null or invalid UTF-8");
    };
    // SAFETY: Guaranteed by the caller.
    let record: FlightPlanRecord = match unsafe { read_json(record_json, "record_json") } {
        Ok(record) => record,
        Err(reply) => return reply,
    };
    // SAFETY: Guaranteed by the caller.
    let data = unsafe { route_data(session, airways, now_unix) };
    let amendment = read_atc_amendment(text, &FiledFlight::of(&record), &data);
    if amendment.changes_nothing() {
        return json_err(
            "NothingToAmend",
            "The text has no route, altitude or airport that could be read.",
        );
    }
    json_ok(&ReadAmendment {
        plan: amendment.applied_to(&record.plan),
        note: amendment.note(),
        amendment,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::super::test_records::{NOW, delaware, filed, json_arg, take_json, v29_database};
    use super::*;
    use crate::bridge::cifp::{flightdeck_cifp_free, flightdeck_cifp_open_bytes};
    use serde_json::{Value, json};
    use std::ffi::CString;

    #[test]
    fn parse_route_returns_tokens_even_on_an_issue() {
        // Nothing can follow the mark for a route that is cut short.
        let raw = CString::new("JFK180020/N0120A055 DCT SBJ T MXE STAY1/0030").unwrap();
        // SAFETY: Valid C string.
        let out = take_json(unsafe { flightdeck_fpl_parse_route_json(raw.as_ptr()) });
        assert_eq!(out["valid"], false);
        assert!(out["tokens"].as_array().unwrap().len() >= 4);
        assert!(!out["issues"].as_array().unwrap().is_empty());

        let valid_raw = CString::new("SBJ V3 MXE JFK180/DPK270 C/48N050W/M082F290F350").unwrap();
        // SAFETY: Valid C string.
        let valid_out = take_json(unsafe { flightdeck_fpl_parse_route_json(valid_raw.as_ptr()) });
        assert_eq!(valid_out["valid"], true);
        assert_eq!(valid_out["tokens"].as_array().unwrap().len(), 5);
    }

    fn read(airways: *const FlightDeckCifpDb, text: &str, record: &FlightPlanRecord) -> Value {
        read_in(core::ptr::null(), airways, text, record)
    }

    fn read_in(
        session: *const FlightDeckSession,
        airways: *const FlightDeckCifpDb,
        text: &str,
        record: &FlightPlanRecord,
    ) -> Value {
        let record = json_arg(record);
        // SAFETY: Null or live session and database, valid text, and a C string.
        take_json(unsafe {
            flightdeck_fpl_read_atc_amendment_json(
                session,
                airways,
                text.as_ptr(),
                text.len(),
                record.as_ptr(),
                NOW,
            )
        })
    }

    #[test]
    fn an_amendment_comes_back_with_the_plan_and_the_note() {
        let bytes = v29_database();
        // SAFETY: The bytes are valid for their length.
        let airways = unsafe { flightdeck_cifp_open_bytes(bytes.as_ptr(), bytes.len()) };
        assert!(!airways.is_null());
        let text =
            "CLEARED TO KTTN VIA SBY V1 BLARE THEN AS FILED, MAINTAIN 3000, EXPECT 7000. GOODDAY";
        let out = read(airways, text, &filed());
        // SAFETY: Opened above and freed once.
        unsafe { flightdeck_cifp_free(airways) };

        assert_eq!(out["amendment"]["routeRaw"], "SBY V1 BLARE V29 DQO");
        assert_eq!(out["amendment"]["destination"], "KTTN");
        assert_eq!(
            out["amendment"]["initialLevel"],
            json!({ "kind": "altitude_hundreds_ft", "value": 30 })
        );
        assert_eq!(out["amendment"]["unread"], json!(["GOODDAY"]));
        assert_eq!(out["plan"]["route_raw"], "SBY V1 BLARE V29 DQO");
        assert_eq!(
            out["plan"]["cruising_level"],
            json!({ "kind": "altitude_hundreds_ft", "value": 70 })
        );
        assert_eq!(out["plan"]["destination"]["value"], "KTTN");
        assert_eq!(
            out["note"],
            "Pasted from the clipboard · Maintain 3,000 ft at first · Expect 7,000 ft · \
             Not read: GOODDAY"
        );
    }

    #[test]
    fn plain_language_in_a_pasted_text_does_not_enter_its_route() {
        let text = "CLEARED TO KPNE VIA ENO V29 DQO. HAVE A GOOD DAY";
        let session = delaware();
        let out = read_in(&raw const session, core::ptr::null(), text, &filed());
        assert_eq!(out["plan"]["route_raw"], "ENO V29 DQO");
        assert_eq!(out["amendment"]["unread"], json!(["HAVE A GOOD DAY"]));
    }

    #[test]
    fn text_that_amends_nothing_is_refused() {
        let none = core::ptr::null();
        let refused = read(none, "SQUAWK 4321", &filed());
        assert_eq!(refused["error"]["code"], "NothingToAmend");
        // SAFETY: Null is an allowed argument.
        let null = take_json(unsafe {
            flightdeck_fpl_read_atc_amendment_json(
                core::ptr::null(),
                none,
                core::ptr::null(),
                0,
                core::ptr::null(),
                NOW,
            )
        });
        assert_eq!(null["error"]["code"], "InvalidArgument");
    }
}
