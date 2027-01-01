//! Background reception must wake the map on a real restriction change only.
use flightdeck_core::{FlightDeckSession, PlanetaryReference, connext::encode_data_record};
use flightdeck_ffi::bridge::fisb::flightdeck_session_fisb_revision;

#[test]
fn panel_change_wakes_map_only_once() -> Result<(), Box<dyn std::error::Error>> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    // SAFETY: Query borrows this live session only for the duration of the call.
    let revision = |s: &FlightDeckSession| unsafe { flightdeck_session_fisb_revision(s) };
    let before = revision(&s);
    let mut data = vec![
        1, 0, 0, 0, 0, 0, 1, 32, 0, 22, 128, 0, 32, 40, 0, 128, 16, 0, 0, 0, 0, 8, 192, 37, 12, 0,
        0, 0, 0, 15, 3, 3,
    ];
    for bits in [42_u64, (50 << 29) | 42, (25 << 10) | 42, 42] {
        data.extend(bits.to_be_bytes().into_iter().skip(2));
    }
    data.resize(433, 0);
    let packet = encode_data_record(12, 16, 48, 0, &data);
    s.ingest_connext_bytes(&packet, 100);
    let after = revision(&s);
    assert_ne!(before, after);
    s.ingest_connext_bytes(&packet, 500);
    assert_eq!(after, revision(&s));
    Ok(())
}
