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
    for t in 0..=5 {
        d.update(t * 1000, sample(30., 0., 0.));
    }
    for t in 0..15 {
        let mut s = sample(30., 0., 0.);
        s.pressure_ft = Some(t as f64 * 30.);
        d.update(5000 + t * 1000, s);
    }
    assert_eq!(d.phase(), FlightPhase::OnGround);
    d.update(20000, sample(43., 0., 0.));
    assert!(!d.probes_allowed(20000));
    for t in 16..26 {
        d.update(5000 + t * 1000, sample(70., (t - 15) as f64 * 20., 0.));
    }
    assert_eq!(d.phase(), FlightPhase::Airborne);
    d.update(35000, Sample::default());
    for t in 31..36 {
        d.update(5000 + t * 1000, sample(18., 0., 0.));
    }
    d.update(41000, sample(65., 50., 0.));
    assert_eq!(d.phase(), FlightPhase::Airborne);
    for t in 40..60 {
        d.update(5000 + t * 1000, sample(5., 0., 0.));
    }
    assert_eq!(d.phase(), FlightPhase::OnGround);
    assert!(d.probes_allowed(64000));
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
    for t in 1..=6 {
        d.update(t * 1000, sample(15., 0., 0.));
    }
    for now in [9000, 9001, 16000] {
        assert_eq!(d.probes_allowed(now), now == 9000);
        assert_eq!(d.can_clear_route(now), now == 9000);
    }
}

fn airborne() -> Detector {
    let mut d = Detector::default();
    for t in 0..=3 {
        d.update(t * 1000, sample(70., 1000., 0.));
    }
    assert_eq!(d.phase(), FlightPhase::Airborne);
    d
}

fn headwind(climbing: bool, pressure: bool) {
    let mut d = airborne();
    d.update(4000, Sample::default());
    for t in 5..=24 {
        let mut s = sample(18., 1000., 0.);
        s.gps_ft = (climbing && t > 5).then_some(1000. + (t - 5) as f64 * 20.);
        s.pressure_ft = pressure.then_some(1000.);
        d.update(t * 1000, s);
        assert_eq!(d.phase(), FlightPhase::Airborne, "at {t} s");
        assert!(!d.probes_allowed(t * 1000));
        assert!(!d.can_clear_route(t * 1000));
    }
}

#[test]
fn headwind_without_height_cannot_land() {
    headwind(false, false);
}

#[test]
fn headwind_climb_after_height_dropout_cannot_land() {
    headwind(true, false);
}

#[test]
fn steady_pressure_cannot_mask_gps_climb() {
    headwind(true, true);
}

#[test]
fn climbing_pressure_restarts_landing_despite_steady_gps() {
    pressure_step(false);
}

#[test]
fn returning_pressure_cannot_hide_a_height_step() {
    pressure_step(true);
}

fn pressure_step(dropout: bool) {
    let mut d = airborne();
    for t in 4..=27 {
        let mut s = sample(18., 1000., 0.);
        if dropout && t == 14 {
            s.pressure_ft = None;
        } else if t >= 15 {
            s.pressure_ft = Some(1041.);
        }
        d.update(t * 1000, s);
        assert_eq!(d.phase() == FlightPhase::OnGround, t == 27, "at {t} s");
    }
}

#[test]
fn interrupted_height_needs_a_whole_new_landing_dwell() {
    let mut d = airborne();
    for t in 4..=28 {
        let mut s = sample(18., 1000., 0.);
        s.gps_ft = None;
        if t == 15 {
            s.pressure_ft = None;
        }
        d.update(t * 1000, s);
        assert_eq!(d.phase() == FlightPhase::OnGround, t == 28, "at {t} s");
    }
}

#[test]
fn slow_inflight_start_keeps_both_gates_locked() {
    let mut d = Detector::default();
    for t in 0..=12 {
        let mut s = sample(25., 1000., 0.);
        s.gps_ft = Some(1000. + t as f64 * 20.);
        d.update(t * 1000, s);
        assert_eq!(d.phase(), FlightPhase::Unknown);
        assert!(!d.probes_allowed(t * 1000));
        assert!(!d.can_clear_route(t * 1000));
    }
}

#[test]
fn ramp_start_needs_five_seconds_of_stable_height() {
    let mut d = Detector::default();
    for now in [0, 2000, 4000, 4999, 5000] {
        let mut s = sample(30., 100., 0.);
        s.pressure_ft = None;
        d.update(now, s);
        assert_eq!(d.probes_allowed(now), now == 5000, "at {now} ms");
        assert_eq!(d.can_clear_route(now), now == 5000);
        assert_eq!(d.phase() == FlightPhase::OnGround, now == 5000);
    }
    assert_eq!(d.events().count(), 0);
}

#[test]
fn startup_needs_one_continuous_height_source() {
    let mut d = Detector::default();
    for t in 0..=14 {
        let mut s = sample(25., 1000., 0.);
        s.gps_ft = (5..9).contains(&t).then_some(1000.);
        s.pressure_ft = (t >= 9).then_some(900.);
        d.update(t * 1000, s);
        assert_eq!(d.can_clear_route(t * 1000), t == 14, "at {t} s");
    }
}
