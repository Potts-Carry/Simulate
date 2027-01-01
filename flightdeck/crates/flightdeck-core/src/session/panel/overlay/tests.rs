use crate::{
    DeviceGnssSample, FlightDeckSession, PlanetaryReference, TelemetrySourceMode,
    connext::encode_data_record,
};
type Test = Result<(), Box<dyn std::error::Error>>;
fn live() -> Result<FlightDeckSession, flightdeck_ownship::error::FlightDeckError> {
    let mut s = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96())?;
    s.set_source_mode(TelemetrySourceMode::ConnextLive);
    Ok(s)
}
#[test]
fn only_obs_suppresses_highway() -> Test {
    let mut s = live()?;
    s.set_active_approach_runway(Some(("N51", "22")));
    assert!(s.effective_active_approach().is_some());
    for (src, msg) in [
        (16, "FPN/RP:ON:N00000W008.3184..FIX,N00000E000000"),
        (
            2,
            "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0",
        ),
        (16, "FPN/RP"),
    ] {
        s.ingest_connext_bytes(&encode_data_record(12, src, 80, 4096, msg.as_bytes()), 0);
        assert_eq!(s.effective_active_approach().is_some(), msg == "FPN/RP");
    }
    Ok(())
}

#[test]
fn unchanged_frames_build_each_path_once() -> Test {
    let mut s = live()?;
    s.ingest_device_gnss(
        DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: 100.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: Some(120.),
            ground_track_true_deg: Some(90.),
        },
        0,
    );
    for (src, msg) in [
        (16, "FPN/RP:ON:N00000W008.3184..FIX,N00000E000000"),
        (
            2,
            "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0",
        ),
    ] {
        s.ingest_connext_bytes(&encode_data_record(12, src, 80, 4096, msg.as_bytes()), 0);
    }
    s.panel_state.panel_variation_deg_east = Some(2.);
    for t in 1..=60 {
        s.render_pad_frame(t)?;
        assert!(!s.surveillance_and_panel_status_json_at(t).is_empty());
    }
    assert_eq!(s.guidance_cache.borrow().builds, (1, 1));
    assert_eq!(s.guidance_cache.borrow().projections, 1);
    assert_eq!(s.guidance_cache.borrow().entry.evaluations, 1);
    Ok(())
}
#[test]
fn entry_pairs_include_the_boundary_and_hold_through_jitter() {
    for (angle, pair) in [
        (64., "Teardrop / Parallel"),
        (174., "Parallel / Direct"),
        (354., "Direct / Teardrop"),
    ] {
        let mut entry = super::geometry::Entry::default();
        for shift in [-5., 0., 5., 5.3, 4.9] {
            assert_eq!(entry.update(244., None, angle + shift), pair);
        }
        assert!(!entry.update(244., None, angle + 6.1).contains('/'));
    }
}

#[test]
fn active_hold_preserves_loaded_approach() -> Test {
    let mut s = live()?;
    s.set_active_approach_runway(Some(("N51", "22")));
    for (src, msg) in [
        (
            2,
            "FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0:AP:TEST",
        ),
        (16, "FPN/RP:ON:N00000W000010..FIX,N00000E000000"),
    ] {
        s.ingest_connext_bytes(&encode_data_record(12, src, 80, 4096, msg.as_bytes()), 0);
    }
    assert_eq!(s.effective_active_approach(), Some(("N51", "22")));
    assert!(s.has_active_approach(&s.ownship));
    assert_eq!(
        s.terrain_ownship(&s.ownship).route.approach_tag.as_deref(),
        Some("TEST")
    );
    Ok(())
}
#[test]
fn fifteen_tenths_at_120_knots_draws_a_three_mile_leg() -> Test {
    use geographiclib_rs::{Geodesic, InverseGeodesic};
    let mut s = live()?;
    s.ingest_device_gnss(
        DeviceGnssSample {
            latitude_deg: 0.,
            longitude_deg: 0.,
            gnss_altitude_m: 100.,
            pressure_altitude_ft: None,
            vertical_speed_fpm: None,
            ground_speed_kt: Some(120.),
            ground_track_true_deg: Some(60.),
        },
        0,
    );
    s.ingest_connext_bytes(
        &encode_data_record(
            12,
            2,
            80,
            4096,
            b"FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0051,15,0",
        ),
        0,
    );
    s.panel_state.panel_variation_deg_east = Some(3.);
    let state = s.panel_display(0);
    let track = state["hold"]["track"]
        .as_array()
        .ok_or("no track at 3 degrees")?;
    let a = track.get(24).ok_or("turn")?;
    let b = track.get(25).ok_or("leg")?;
    let m: f64 = Geodesic::wgs84().inverse(
        a["lat"].as_f64().ok_or("lat")?,
        a["lon"].as_f64().ok_or("lon")?,
        b["lat"].as_f64().ok_or("lat")?,
        b["lon"].as_f64().ok_or("lon")?,
    );
    assert!((m - 3. * 1852.).abs() < 0.1);
    s.panel_state.panel_variation_deg_east = Some(-3.01);
    assert!(s.panel_display(1)["hold"]["track"].is_null());
    Ok(())
}

#[test]
fn all_course_references_obey_the_three_degree_limit() {
    use super::reference::Reference::{Magnetic, True, Unknown};
    for (reference, variation, draw, entries) in [
        (Unknown, None, None, None),
        (Unknown, Some(-12.), None, Some((244., Some(232.)))),
        (Unknown, Some(3.), Some(244.), Some((244., Some(247.)))),
        (Unknown, Some(-3.01), None, Some((244., Some(240.99)))),
        (True, None, Some(244.), Some((244., None))),
        (True, Some(12.), Some(244.), Some((244., None))),
        (Magnetic, Some(12.), Some(256.), Some((256., None))),
        (Magnetic, None, None, None),
    ] {
        let resolved = reference.resolve(244., variation);
        assert_eq!(resolved.draw, draw);
        assert_eq!(resolved.entries, entries);
    }
}
