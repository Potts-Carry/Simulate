//! Flight phase hysteresis and timed manoeuvre markers.
use flightdeck_ownship::flight_phase::{Detector, FlightPhase, Sample};

fn sample(speed: f64, height: f64, track: f64) -> Sample {
    Sample {
        speed_kt: Some(speed),
        gps_ft: Some(height),
        pressure_ft: Some(height),
        track_deg: Some(track),
    }
}

#[test]
fn taxi_gust_dropout_and_touch_and_go() {
    let mut d = Detector::default();
    assert_eq!(d.phase(), FlightPhase::Unknown);
    for t in 0..15 {
        let mut s = sample(30., 0., 0.);
        s.pressure_ft = Some(t as f64 * 30.);
        d.update(t * 1000, s);
    }
    assert_eq!(d.phase(), FlightPhase::OnGround);
    d.update(15000, sample(43., 0., 0.));
    assert!(!d.probes_allowed(15000));
    for t in 16..26 {
        d.update(t * 1000, sample(70., (t - 15) as f64 * 20., 0.));
    }
    assert_eq!(d.phase(), FlightPhase::Airborne);
    d.update(30000, Sample::default());
    for t in 31..36 {
        d.update(t * 1000, sample(18., 0., 0.));
    }
    d.update(36000, sample(65., 50., 0.));
    assert_eq!(d.phase(), FlightPhase::Airborne);
    for t in 40..60 {
        d.update(t * 1000, sample(5., 0., 0.));
    }
    assert_eq!(d.phase(), FlightPhase::OnGround);
    assert!(d.probes_allowed(59000));
    let names: Vec<_> = d
        .events()
        .map(|e| e.kind)
        .filter(|k| matches!(*k, "takeoff" | "landing"))
        .collect();
    assert_eq!(names, ["takeoff", "landing"]);
}

#[test]
fn wrap_turn_and_vertical_markers() {
    let mut d = Detector::default();
    for t in 0..60 {
        let height = (t as f64 - 5.).clamp(0., 10.) * 60. - (t as f64 - 30.).clamp(0., 10.) * 60.;
        let track = (350. + (t as f64 - 6.).clamp(0., 8.) * 5.) % 360.;
        d.update(
            t * 1000,
            sample(if t < 2 { 0. } else { 75. }, height, track),
        );
    }
    for kind in ["turn_start", "turn_end", "climb", "descent", "level_off"] {
        assert!(
            d.events().any(|e| e.kind == kind && e.time_ms > 0),
            "{kind}"
        );
    }
    assert_eq!(d.events().filter(|e| e.kind == "turn_start").count(), 1);
}

#[test]
fn reversing_before_wings_level_still_pairs_turn_markers() {
    let mut d = Detector::default();
    for (i, t) in [0., 10., 20., 30., 40., 30., 20., 10., 0., 0., 0., 0., 0.]
        .into_iter()
        .enumerate()
    {
        d.update(i as u64 * 1000, sample(80., 100., t));
    }
    let names: Vec<_> = d
        .events()
        .filter(|e| e.kind.starts_with("turn"))
        .map(|e| e.kind)
        .collect();
    assert_eq!(names, ["turn_start", "turn_end", "turn_start", "turn_end"]);
}

#[test]
fn fresh_speed_required_at_decision_time() {
    let mut d = Detector::default();
    assert!(!d.probes_allowed(0));
    assert!(!d.can_clear_route(0));
    d.update(1000, sample(15., 0., 0.));
    for now in [4000, 4001, 11000] {
        assert_eq!(d.probes_allowed(now), now == 4000);
        assert_eq!(d.can_clear_route(now), now == 4000);
    }
}
