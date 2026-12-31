//! A delayed receiver poll cannot rejuvenate height.
use flightdeck_link::connext::{
    ConnextIngestor, apply_connext_event, telemetry_encode::encode_nmea_gga_record,
};
use flightdeck_ownship::{OwnshipState, TelemetryGroup};

#[test]
fn join_preserves_gga_time() {
    let mut rx = ConnextIngestor::new();
    let mut own = OwnshipState::default();
    rx.ingest(&encode_nmea_gga_record(0., 0., 100., 10, 1234), 111);
    for e in rx.due_gps(3200).events {
        apply_connext_event(&mut own, &e, 3200);
    }
    assert_eq!(
        own.clock.timestamp_ms(TelemetryGroup::GeometricAltitude),
        Some(111)
    );
}

#[test]
fn queued_gga_cannot_overwrite_a_newer_height() {
    let mut rx = ConnextIngestor::new();
    let mut own = OwnshipState::default();
    rx.ingest(&encode_nmea_gga_record(0., 0., 100., 10, 1234), 111);
    own.set_geometric_altitude(Some(350.), 3100);
    for e in rx.due_gps(3200).events {
        apply_connext_event(&mut own, &e, 3200);
    }
    assert_eq!(own.gnss_altitude_m, Some(350.));
    assert_eq!(
        own.clock.timestamp_ms(TelemetryGroup::GeometricAltitude),
        Some(3100)
    );
}
