//! Nominal five-Hz sample clock, independent transport clock.
use super::{
    FlightDeckSession, Test, absent, encode_ahrs_record, feed, json, live, notice, state, status,
    turn,
};
use flightdeck_ownship::flight_phase::{FlightPhase, Sample};

#[test]
fn requires_six_tenths_and_keeps_coincident_arrivals() -> Test {
    let mut s = live()?;
    for i in 0..20 {
        feed(&mut s, i * 200, 180., 9, 32);
    }
    // A jump interrupts the slope while the link cadence stays known.
    for (i, t) in [0, 140, 395, 599, 600, 600, 601, 801]
        .into_iter()
        .enumerate()
    {
        let t = t + 4000;
        feed(&mut s, t, 358. + i as f64 * 0.6, 9, 32);
        if t < 4600 {
            absent(&mut s, t);
        } else {
            assert!((turn(&mut s, t)? - 3.).abs() < 0.5);
        }
    }
    feed(&mut s, 4800, 4., 9, 32);
    absent(&mut s, 4801);
    Ok(())
}

fn pattern(rate: f64, paired: bool) -> Test {
    let mut s = live()?;
    let mut pending = Vec::new();
    let mut peak = 0f64;
    let mut settled = 0;
    let mut last = 0;
    let ready_at = if paired { 3200 } else { 3120 };
    for i in 0..=43u64 {
        if i == 14 {
            continue;
        }
        let heading = (360. + rate * ((i.min(32) as f64 - 20.) / 5.)).rem_euclid(360.);
        pending.extend(encode_ahrs_record(heading, 1., -1.));
        if paired && i % 2 == 0 {
            continue;
        }
        let jitter = match i % 8 {
            0 => 120,
            1 => -60,
            2 => 80,
            3 => -120,
            4 => -20,
            5 => 30,
            6 => 60,
            _ => -30,
        };
        let now = if paired {
            i * 200 + 1000
        } else {
            (1000 + i * 200).saturating_add_signed(jitter)
        };
        if last != 0 {
            assert!(now - last <= 500);
            if last >= ready_at {
                // Check the held cue up to the next ingress, including equal timestamps.
                let before = turn(&mut s, now)?;
                if i <= 32 {
                    assert!((f64::from(before) - rate).abs() <= 0.5);
                }
            }
        }
        s.ingest_connext_bytes(&pending, now);
        pending.clear();
        last = now;
        if now < ready_at {
            absent(&mut s, now);
            continue;
        }
        let shown = f64::from(turn(&mut s, now)?);
        if i <= 32 {
            peak = peak.max((shown - rate).abs());
            assert!(
                peak <= 0.5,
                "rate={rate} paired={paired} t={now} shown={shown}"
            );
        } else if shown.abs() >= 0.5 {
            assert!(now < 8900, "rollout t={now} shown={shown}");
            settled = 0;
        } else if settled == 0 {
            settled = now - 7400;
        }
    }
    assert!(
        settled > 0 && settled <= 1500,
        "rate {rate}, pairs {paired}, max error {peak:.3}, rollout {settled} ms"
    );
    Ok(())
}

#[test]
fn jitter_wrap_missing_and_rollout() -> Test {
    for rate in [6., -6., 3., -3., 1.5, -1.5, 0.] {
        pattern(rate, false)?;
    }
    Ok(())
}

#[test]
fn paired_wrap_missing_and_rollout() -> Test {
    for rate in [3., -3., 6., -6., 1.5, -1.5, 0.] {
        pattern(rate, true)?;
    }
    Ok(())
}

fn new_plan(s: &mut FlightDeckSession) {
    s.panel_sync_json(
        r#"{"new_plan":true,"manual":false,"automatic":false,"local":[],"history":[]}"#,
    );
}

fn land(s: &mut FlightDeckSession) {
    for i in 0..=16 {
        let speed = if i < 4 { 80. } else { 10. };
        s.flight.update(
            12000 + i * 1000,
            Sample {
                speed_kt: Some(speed),
                gps_ft: Some(100.),
                ..Sample::default()
            },
        );
        s.barometer_phase();
        if i == 3 {
            assert_eq!(s.flight.phase(), FlightPhase::Airborne);
        }
    }
    assert_eq!(s.flight.phase(), FlightPhase::OnGround);
    assert_eq!(status(s, 28000).get("panel_flight_end"), Some(&json!(1)));
}

#[test]
fn silent_link_survives_new_plan() -> Test {
    let mut s = live()?;
    feed(&mut s, 0, 0., 0, 0);
    assert_eq!(notice(&s, 5000), json!("Panel link lost"));
    new_plan(&mut s);
    assert!(s.panel_link.silent(11000));
    assert!(notice(&s, 11000).is_null());
    land(&mut s);
    assert!(s.panel_link.silent(28000));
    assert!(notice(&s, 28000).is_null());
    Ok(())
}

#[test]
fn silent_link_survives_landing() -> Test {
    let mut s = live()?;
    feed(&mut s, 0, 0., 0, 0);
    assert_eq!(notice(&s, 5000), json!("Panel link lost"));
    land(&mut s);
    assert!(s.panel_link.silent(28000));
    assert!(notice(&s, 28000).is_null());
    Ok(())
}

#[test]
fn plan_does_not_break_motion() -> Test {
    let mut s = live()?;
    for i in 0..=10 {
        feed(&mut s, i * 200, i as f64, 2, 7);
    }
    let before = turn(&mut s, 2000)?;
    new_plan(&mut s);
    assert_eq!(turn(&mut s, 2001)?, before);
    assert!(state(&mut s, 2002).valid.turn);
    Ok(())
}

#[test]
fn empty_traffic_keeps_observer_link_alive() -> Test {
    let mut s = live()?;
    feed(&mut s, 0, 0., 0, 0);
    s.ingest_connext_bytes(&super::encode_data_record(12, 2, 48, 0, &[0]), 4900);
    assert!(notice(&s, 5000).is_null());
    assert_eq!(notice(&s, 9900), json!("Panel link lost"));
    Ok(())
}
