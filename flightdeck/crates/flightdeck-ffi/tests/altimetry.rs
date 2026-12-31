//! The dial has no implicit default and unknown commands do nothing.
use flightdeck_core::{FlightDeckSession, PlanetaryReference};
use flightdeck_ffi::{
    flightdeck_byte_buffer_free, flightdeck_session_altimetry_json,
    flightdeck_session_dial_altimeter,
};

#[test]
fn dial_rejects_unknown_units_and_publishes_on_render() -> Result<(), Box<dyn std::error::Error>> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.render_pad_frame(0)?;
    // SAFETY: Exclusive access to a live session. Copy before releasing the owned buffer.
    unsafe {
        assert!(flightdeck_session_dial_altimeter(&mut s, 1, 3012));
        assert!(!flightdeck_session_dial_altimeter(&mut s, 255, 3012));
        assert!(!flightdeck_session_dial_altimeter(&mut s, 2, 0));
        for time in [0, 1] {
            if time > 0 {
                s.render_pad_frame(time)?;
            }
            let buf = flightdeck_session_altimetry_json(&s);
            assert!(!buf.ptr.is_null());
            let out = serde_json::from_slice::<serde_json::Value>(std::slice::from_raw_parts(
                buf.ptr, buf.len,
            ));
            flightdeck_byte_buffer_free(buf);
            assert_eq!(
                out?.pointer("/setting/in_hg").and_then(|v| v.as_f64()),
                (time > 0).then_some(30.12)
            );
        }
    }
    Ok(())
}

#[test]
fn frame_revision_and_relative_steps() -> Result<(), Box<dyn std::error::Error>> {
    use flightdeck_ffi::flightdeck_session_altimetry_revision;
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.render_pad_frame(0)?;
    // SAFETY: All calls use the same exclusively borrowed, live session.
    unsafe {
        let rev = flightdeck_session_altimetry_revision(&s);
        assert!(flightdeck_session_dial_altimeter(&mut s, 4, 1));
        assert!(flightdeck_session_dial_altimeter(&mut s, 4, 1));
        assert_eq!(flightdeck_session_altimetry_revision(&s), rev);
        s.render_pad_frame(10)?;
        let next = flightdeck_session_altimetry_revision(&s);
        assert_ne!(next, rev);
        assert_eq!(s.altimetry().ok_or("frame")?.dial.in_hg, 29.94);
        s.render_pad_frame(10)?;
        assert_eq!(flightdeck_session_altimetry_revision(&s), next);
        assert!(flightdeck_session_dial_altimeter(&mut s, 5, -1));
        s.render_pad_frame(20)?;
        assert_eq!(s.altimetry().ok_or("frame")?.dial.hpa, 1013.);
    }
    Ok(())
}

#[test]
fn use_gps_clears_only_the_selection_and_resumes_automatic_std()
-> Result<(), Box<dyn std::error::Error>> {
    use flightdeck_core::connext::telemetry_encode::encode_pressure_altitude_record;
    use flightdeck_ownship::altimetry::Class;
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    for (t, pa, action, value, class) in [
        (0, 3000., 1, 3012, Class::Msl),
        (100, 3000., 3, 0, Class::Msl),
        (200, 18100., 2, 1020, Class::Std),
    ] {
        s.ingest_connext_bytes(&encode_pressure_altitude_record(pa), t);
        // SAFETY: the live session is exclusively borrowed for each synchronous call.
        unsafe {
            assert!(flightdeck_session_dial_altimeter(&mut s, action, value));
            s.render_pad_frame(t)?;
            assert!(s.altimetry().and_then(|out| out.setting).is_some());
            assert!(!flightdeck_session_dial_altimeter(&mut s, 6, 1));
            assert!(flightdeck_session_dial_altimeter(&mut s, 6, 0));
        }
        s.render_pad_frame(t + 1)?;
        let out = s.altimetry().ok_or("frame")?;
        assert_eq!(out.setting, None);
        assert_eq!(out.class, class);
        assert!(!out.offer_std);
    }
    Ok(())
}
