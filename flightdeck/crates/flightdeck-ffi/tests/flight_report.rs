//! Staging recording report does not need a simulator session.
#![cfg(feature = "staging-env")]
#[test]
fn report_json_for_legacy_recording() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../flightdeck-link/fixtures/connext")
        .read_dir()?
        .flatten()
        .map(|v| v.path())
        .find(|p| p.extension().is_some_and(|v| v == "tsv"))
        .ok_or("fixture")?;
    let name = std::ffi::CString::new(path.to_string_lossy().as_bytes())?;
    // SAFETY: Live string and owned FFI allocation, released after decoding.
    let value = unsafe {
        let buf = flightdeck_ffi::flightdeck_flight_report_json(name.as_ptr());
        assert!(!buf.ptr.is_null());
        let result = serde_json::from_slice::<serde_json::Value>(std::slice::from_raw_parts(
            buf.ptr, buf.len,
        ));
        flightdeck_ffi::flightdeck_byte_buffer_free(buf);
        result?
    };
    assert!(
        value
            .get("entries")
            .and_then(|v| v.as_array())
            .is_some_and(|a| a.len() >= 30)
    );
    Ok(())
}

#[test]
fn combined_report_honours_takeoff() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../flightdeck-link/fixtures/connext");
    let paths = dir
        .read_dir()?
        .flatten()
        .map(|v| v.path())
        .filter(|p| p.extension().is_some_and(|v| v == "tsv"))
        .take(2)
        .collect::<Vec<_>>();
    assert_eq!(paths.len(), 2);
    let request = std::ffi::CString::new(serde_json::to_string(&paths)?)?;
    let token = flightdeck_ffi::flightdeck_flight_report_begin();
    // SAFETY: The live request owns its bytes until both calls return.
    unsafe {
        let buf = flightdeck_ffi::flightdeck_flight_reports_json(request.as_ptr(), false, token);
        assert!(!buf.ptr.is_null());
        let result = serde_json::from_slice::<serde_json::Value>(std::slice::from_raw_parts(
            buf.ptr, buf.len,
        ));
        flightdeck_ffi::flightdeck_byte_buffer_free(buf);
        assert_eq!(
            result?
                .get("flights")
                .and_then(|v| v.as_array())
                .map(Vec::len),
            Some(2)
        );
        flightdeck_ffi::flightdeck_flight_report_cancel(token);
        let canceled =
            flightdeck_ffi::flightdeck_flight_reports_json(request.as_ptr(), false, token);
        assert_eq!(canceled.len, 0);
    }
    Ok(())
}
