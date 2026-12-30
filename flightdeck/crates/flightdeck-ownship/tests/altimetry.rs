//! Dial, source and transition rules on the receiver clock.
use flightdeck_ownship::altimetry::{
    Altimeter, Class, Dial, Inputs, Notice, Station, pressure_altitude_ft,
};
use flightdeck_ownship::flight_phase::FlightPhase;

fn sample(now: u64, pa: f64, gps: f64) -> Inputs {
    Inputs {
        now,
        panel: Some((now, pa)),
        gps: Some((now, gps)),
        station: Some(Station {
            id: "KSMQ".into(),
            elevation_ft: Some(100.),
            in_hg: 30.12,
            observed: 100,
            distance_nm: 1.,
        }),
        ..Default::default()
    }
}

#[test]
fn published_values_and_units() -> Result<(), &'static str> {
    // U.S. Standard Atmosphere 1976, table 4: 1 km geopotential, 898.746 hPa.
    assert!((pressure_altitude_ft(898.746) - 3280.84).abs() < 2.);
    let mut a = Altimeter::default();
    let input = sample(100, 3000., 3090.);
    assert_eq!(a.frame(&input).class, Class::Msl);
    assert!(a.dial(Dial::InHg(3012)));
    let out = a.frame(&input);
    assert_eq!(out.class, Class::Baro);
    assert!((out.feet.ok_or("baro")? - 3183.).abs() <= 1.);
    assert_eq!(out.gps_ft, Some(3090.));
    assert!((out.setting.ok_or("setting")?.hpa - 1020.).abs() < 0.1);
    assert!(a.dial(Dial::Hpa(1013)));
    assert!(!a.dial(Dial::Hpa(0)));
    assert_eq!(a.frame(&input).setting.ok_or("hPa")?.hpa, 1013.);
    Ok(())
}

#[test]
fn one_inch_error_but_not_cold_air() {
    for (dial, gps, elevation, expected) in [
        (2992, 4735., 100., None),
        (3092, 4735., 100., Some(Notice::Check)),
        (2992, 4780., 4500., Some(Notice::Check)),
    ] {
        let mut a = Altimeter::default();
        a.dial(Dial::InHg(dial));
        for ms in [200, 1200, 2200, 3200] {
            let mut input = sample(ms, 5000., gps);
            if let Some(s) = input.station.as_mut() {
                s.elevation_ft = Some(elevation);
            }
            assert_eq!(
                a.frame(&input).notice,
                if ms < 3200 { None } else { expected }
            );
        }
    }
}

#[test]
fn bursts_blank_during_loss_and_recover() {
    let mut a = Altimeter::default();
    a.dial(Dial::InHg(3012));
    let mut input = sample(0, 3000., 3090.);
    for now in [0, 0, 1010, 2200, 2500, 2501, 2501, 3500, 4000, 4000, 5000] {
        input.now = now;
        input.gps = Some((now, 3090.));
        let out = a.frame(&input);
        if now <= 2500 {
            assert_eq!((out.class, out.observed_ms), (Class::Baro, Some(0)));
        } else if now < 4000 {
            assert_eq!((out.class, out.feet, out.notice), (Class::Baro, None, None));
        } else {
            assert_eq!(
                (out.class, out.feet, out.observed_ms),
                (Class::Msl, Some(3090.), Some(now))
            );
            assert_eq!(out.notice, Some(Notice::Lost));
        }
    }
    input.gps = None;
    assert_eq!(a.frame(&input).feet, None);
    assert_ne!(a.frame(&input).notice, Some(Notice::Lost));
    input.panel = Some((5000, 2000.));
    assert_eq!(a.frame(&input).class, Class::Baro);
    assert_eq!(a.frame(&input).notice, None);
    input.now = 8999;
    assert_eq!(a.frame(&input).feet, None);
    input.panel = Some((8999, 3000.));
    assert_eq!(a.frame(&input).class, Class::Baro);
}

#[test]
fn both_crossings_are_offers_only_after_dialing() {
    let mut auto = Altimeter::default();
    let mut manual = Altimeter::default();
    manual.dial(Dial::InHg(3012));
    let mut standard = Altimeter::default();
    standard.dial(Dial::Std);
    for (ft, above) in [
        (17999., false),
        (18000., true),
        (17900., true),
        (17800., true),
        (17799., false),
    ] {
        let input = sample(10, ft, ft);
        let out = auto.frame(&input);
        assert_eq!(out.class, if above { Class::Std } else { Class::Msl });
        assert_eq!(out.setting, None);
        let out = manual.frame(&input);
        assert_eq!(out.class, Class::Baro);
        assert_eq!(out.offer_std, above);
        let out = standard.frame(&input);
        assert_eq!(out.class, Class::Std);
        assert_eq!(out.offer.is_some(), !above);
    }
}

#[test]
fn newer_report_field_and_landing() -> Result<(), &'static str> {
    let mut a = Altimeter::default();
    let mut i = sample(1, -83., 100.);
    i.phase = FlightPhase::OnGround;
    let first = a.frame(&i);
    assert_eq!(first.offer.ok_or("offer")?.id, "KSMQ");
    assert!((first.field.ok_or("field")?.in_hg - 30.12).abs() < 0.005);
    a.dial(Dial::InHg(3012));
    for (observed, in_hg, offer) in [(99, 30.06, true), (110, 30.11, false), (111, 30.10, true)] {
        let station = i.station.as_mut().ok_or("station")?;
        station.observed = observed;
        station.in_hg = in_hg;
        let out = a.frame(&i);
        assert_eq!(out.offer.is_some(), offer);
        assert_eq!(out.setting.ok_or("setting")?.in_hg, 30.12);
    }
    for phase in [
        FlightPhase::Airborne,
        FlightPhase::Unknown,
        FlightPhase::Airborne,
    ] {
        i.phase = phase;
        assert!(a.frame(&i).setting.is_some());
        assert!(a.frame(&i).field.is_none());
    }
    i.phase = FlightPhase::OnGround;
    assert!(a.frame(&i).setting.is_none());
    assert!(Altimeter::default().frame(&i).setting.is_none());
    Ok(())
}

#[test]
fn hpa_reports_must_differ_by_at_least_two_hundredths() -> Result<(), &'static str> {
    let mut a = Altimeter::default();
    a.dial(Dial::Hpa(1013));
    let mut i = sample(1, 100., 100.);
    i.station.as_mut().ok_or("station")?.in_hg = 29.93;
    assert!(a.frame(&i).offer.is_none()); // 1013 hPa is 29.9139 inHg
    i.station.as_mut().ok_or("station")?.in_hg = 29.94;
    assert!(a.frame(&i).offer.is_some());
    Ok(())
}

#[test]
fn station_identity_includes_the_airport_and_issue() -> Result<(), &'static str> {
    let mut a = Altimeter::default();
    let mut i = sample(0, 3000., 3183.);
    i.station.as_mut().ok_or("station")?.observed = 15 * 3600 + 54 * 60;
    a.frame(&i);
    a.dial(Dial::InHg(3012));
    for (id, minute, inches, offer) in [
        ("KEWR", 53, 30.02, true),
        ("KEWR", 54, 30.10, true),
        ("KEWR", 53, 30.11, false),
        ("KSMQ", 54, 30.02, false),
        ("KSMQ", 55, 30.02, true),
    ] {
        let station = i.station.as_mut().ok_or("station")?;
        station.id = id.into();
        station.observed = 15 * 3600 + minute * 60;
        station.in_hg = inches;
        assert_eq!(a.frame(&i).offer.is_some(), offer, "{id} 15:{minute}");
    }
    Ok(())
}

#[test]
fn first_step_starts_at_preview_in_both_units() -> Result<(), &'static str> {
    let mut i = sample(100, 3000., 3090.);
    for step in [Dial::StepInHg(1), Dial::StepHpa(-1)] {
        let mut a = Altimeter::default();
        let initial = a.frame(&i);
        assert_eq!(initial.setting, None);
        assert_eq!(initial.class, Class::Msl);
        assert_eq!(initial.dial.in_hg, 30.12);
        assert!((initial.preview_ft.ok_or("preview")? - 3183.).abs() <= 1.);
        assert!(a.dial(step));
        let dialed = a.frame(&i).setting.ok_or("missing setting")?;
        match step {
            Dial::StepInHg(_) => assert_eq!(dialed.in_hg, 30.13),
            _ => assert_eq!(dialed.hpa, 1019.),
        }
    }
    let mut a = Altimeter::default();
    a.frame(&i);
    i.station = None;
    assert_eq!(a.frame(&i).dial.in_hg, 29.92);
    a.dial(Dial::StepInHg(-1));
    assert_eq!(a.frame(&i).dial.in_hg, 29.91);
    Ok(())
}

#[test]
fn automatic_standard_never_offers_standard() {
    let mut a = Altimeter::default();
    let i = sample(100, 18000., 18000.);
    assert_eq!(a.frame(&i).class, Class::Std);
    assert!(!a.frame(&i).offer_std);
    a.dial(Dial::Std);
    assert!(!a.frame(&i).offer_std);
    a.dial(Dial::Hpa(1020));
    assert!(a.frame(&i).offer_std);
}

#[test]
fn check_requires_three_seconds_then_five_inside_eighty_percent() {
    // GPS at station elevation gives a 150 ft threshold and 120 ft recovery.
    let mut a = Altimeter::default();
    a.dial(Dial::InHg(2992));
    for (t, diff, active) in [
        (0, 160., false),
        (0, 160., false),
        (990, 160., false),
        (1980, 140., false),
        (2000, 160., false),
        (3000, 160., false),
        (4030, 160., false),
        (4999, 160., false),
        (5000, 160., true),
        (5000, 160., true),
        (6020, 130., true),
        (7000, 110., true),
        (8010, 110., true),
        (9000, 130., true),
        (10000, 110., true),
        (11000, 110., true),
        (12000, 110., true),
        (13000, 110., true),
        (14000, 110., true),
        (14999, 110., true),
        (15000, 110., false),
    ] {
        let out = a.frame(&sample(t, 100. + diff, 100.));
        assert_eq!(out.notice, active.then_some(Notice::Check), "{t}");
    }
}

#[test]
fn an_active_check_reoffers_the_selected_report_and_loses_evidence_immediately()
-> Result<(), &'static str> {
    let mut a = Altimeter::default();
    a.frame(&sample(0, 3000., 3183.));
    a.dial(Dial::InHg(3112));
    for t in [0, 1000, 2000, 3000] {
        let out = a.frame(&sample(t, 3000., 3183.));
        if t == 3000 {
            assert_eq!(out.notice, Some(Notice::Check));
            assert_eq!(out.offer.ok_or("missing remedy")?.in_hg, 30.12);
        }
    }
    let mut gap = sample(3200, 3000., 3183.);
    gap.gps = None;
    let out = a.frame(&gap);
    assert!(out.notice.is_none() && out.offer.is_none());
    for t in [3300, 4300, 5300, 8301, 9301, 10301, 11301] {
        let out = a.frame(&sample(t, 3000., 3183.));
        assert_eq!(out.notice, (t == 11301).then_some(Notice::Check), "{t}");
    }
    let mut unpaired = sample(11400, 3000., 3183.);
    unpaired.gps = Some((9800, 3183.));
    assert!(a.frame(&unpaired).notice.is_none());
    Ok(())
}
