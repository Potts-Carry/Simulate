//! C-ABI entry points for ICAO Item 15 route tokenization/validation and standby-slot staging.

use core::ffi::c_char;

use icao_fpl::{
    FiledPlanMeta, FlightPlanRecord, IcaoFlightPlan, RouteField, RouteToken, ValidationIssue,
};
use serde::Serialize;

use super::super::FlightDeckByteBuffer;
use super::{json_err, json_ok, read_str};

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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use core::slice;
    use std::ffi::CString;

    fn take_json(buf: FlightDeckByteBuffer) -> serde_json::Value {
        let v = if buf.ptr.is_null() {
            serde_json::Value::Null
        } else {
            // SAFETY: Buffer created by `json_ok` / `json_err` in this module.
            serde_json::from_slice(unsafe { slice::from_raw_parts(buf.ptr, buf.len) }).unwrap()
        };
        // SAFETY: Freeing buffer once.
        unsafe { super::super::super::flightdeck_byte_buffer_free(buf) };
        v
    }

    #[test]
    fn parse_route_returns_tokens_even_on_mtr_issue() {
        let raw = CString::new("JFK180020/N0120A055 DCT VR105 VFR STAY1/0030").unwrap();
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
}
