//! The empty recording list opens the catalogue in staging only.
#[test]
fn next_session_without_a_panel() -> Result<(), Box<dyn std::error::Error>> {
    let token = flightdeck_ffi::flightdeck_flight_report_begin();
    // SAFETY: The literal outlives the call. Read only a nonempty staging buffer.
    unsafe {
        let buffer = flightdeck_ffi::flightdeck_flight_reports_json(c"[]".as_ptr(), false, token);
        if cfg!(feature = "staging-env") {
            assert!(!buffer.ptr.is_null(), "missing offline catalogue");
            let entries = serde_json::from_slice::<serde_json::Value>(std::slice::from_raw_parts(
                buffer.ptr, buffer.len,
            ));
            flightdeck_ffi::flightdeck_byte_buffer_free(buffer);
            assert!(
                entries?
                    .get("entries")
                    .and_then(|v| v.as_array())
                    .is_some_and(|rows| rows.len() >= 36
                        && rows.iter().all(|r| r.pointer("/test/how").is_some()))
            );
        } else {
            assert_eq!(buffer.len, 0);
            assert_eq!(token, 0, "production reserved a report");
        }
    }
    #[cfg(feature = "staging-env")]
    compare_saved_and_live(token)?;
    Ok(())
}

#[cfg(feature = "staging-env")]
fn compare_saved_and_live(token: u64) -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../flightdeck-link/fixtures/connext");
    let path = dir
        .read_dir()?
        .flatten()
        .map(|v| v.path())
        .find(|p| p.extension().is_some_and(|v| v == "tsv"))
        .ok_or("missing panel fixture")?;
    let offline = flightdeck_flighttest::report(&[&path], None)?;
    let request = std::ffi::CString::new(serde_json::to_string(&[&path])?)?;
    for active in [false, true] {
        // SAFETY: Keep the request alive and copy the JSON before releasing the result.
        let actual = unsafe {
            let buffer =
                flightdeck_ffi::flightdeck_flight_reports_json(request.as_ptr(), active, token);
            assert!(!buffer.ptr.is_null());
            let json = serde_json::from_slice::<serde_json::Value>(std::slice::from_raw_parts(
                buffer.ptr, buffer.len,
            ));
            flightdeck_ffi::flightdeck_byte_buffer_free(buffer);
            json?
        };
        assert!(
            actual == serde_json::to_value(&offline)?,
            "offline and tablet results differ"
        );
    }
    Ok(())
}
