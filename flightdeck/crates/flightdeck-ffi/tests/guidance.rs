//! The frame controller must see a guidance change before attempting to sequence.
use flightdeck_core::{FlightDeckSession, PlanetaryReference, connext::encode_data_record};
use flightdeck_ffi::bridge::panel::flightdeck_session_guidance_revision;
#[test]
fn refresh_on_panel_edits_only() -> Result<(), Box<dyn std::error::Error>> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    // SAFETY: All queries borrow the same live session for the duration of the call.
    let revision = |s: &FlightDeckSession| unsafe { flightdeck_session_guidance_revision(s) };
    let before = revision(&s);
    s.ingest_connext_bytes(
        &encode_data_record(12, 0, 34, 0, &500_f32.to_le_bytes()),
        100,
    );
    assert_eq!(revision(&s), before);
    for (source, msg) in [
        (16, "FPN/RP:ON:N00000W008.3184..FIX,N00000E000000"),
        (
            2,
            "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0",
        ),
        (16, "FPN/RP"),
    ] {
        let previous = revision(&s);
        s.ingest_connext_bytes(
            &encode_data_record(12, source, 80, 4096, msg.as_bytes()),
            250,
        );
        assert_ne!(revision(&s), previous);
    }
    Ok(())
}
