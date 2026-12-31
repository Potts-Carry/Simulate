//! Exercise the cadence decision through the panel decoder and the instrument state.
use super::{FlightDeckSession, Test, absent, feed, live, state, status, turn};

fn report(s: &mut FlightDeckSession, now: u64) {
    feed(
        s,
        now,
        (352. + now as f64 * 0.006).rem_euclid(360.),
        19,
        -20,
    );
}

fn rejected(s: &FlightDeckSession, now: u64) -> Option<u64> {
    status(s, now)
        .pointer("/panel_motion_issues/Heading rate not 5 Hz")?
        .as_u64()
}

fn wrong_period(period: u64) -> Test {
    let mut s = live()?;
    for i in 0..=60 {
        let t = i * period;
        report(&mut s, t);
        absent(&mut s, t);
    }
    assert!(rejected(&s, 60 * period).is_some_and(|n| n > 0));
    Ok(())
}

#[test]
fn ten_hz_is_not_a_half_rate_turn() -> Test {
    wrong_period(100)
}

#[test]
fn two_and_a_half_hz_is_not_a_double_rate_turn() -> Test {
    wrong_period(400)
}

#[test]
fn warmup_needs_two_seconds_and_does_not_count_as_rejection() -> Test {
    let mut s = live()?;
    for i in 0..10 {
        report(&mut s, i * 200);
        absent(&mut s, i * 200);
    }
    report(&mut s, 2000);
    assert!((turn(&mut s, 2000)? - 6.).abs() < 0.5);
    assert_eq!(rejected(&s, 2000), Some(0));
    Ok(())
}

#[test]
fn cadence_survives_short_break_but_not_reset() -> Test {
    let mut s = live()?;
    for i in 0..=15 {
        report(&mut s, i * 200);
    }
    assert!(turn(&mut s, 3000)? > 5.5);
    for t in [3600, 3800, 4000, 4200] {
        report(&mut s, t);
    }
    assert!(turn(&mut s, 4200)? > 5.5);
    s.reset_connext();
    for i in 0..10 {
        let now = 4400 + i * 200;
        report(&mut s, now);
        absent(&mut s, now);
    }
    report(&mut s, 6400);
    assert!(turn(&mut s, 6400)? > 5.5);
    Ok(())
}

fn switch(period: u64, deadline: u64) -> Test {
    let mut s = live()?;
    for i in 0..=30 {
        report(&mut s, i * 200);
    }
    assert!(turn(&mut s, 6000)? > 5.5);
    let mut wrong_since = None;
    for i in 1..=6000 / period {
        let now = 6000 + i * period;
        report(&mut s, now);
        if state(&mut s, now).valid.turn {
            let shown = turn(&mut s, now)?;
            if (shown - 6.).abs() > 0.5 {
                let start = *wrong_since.get_or_insert(now);
                assert!(
                    now + period - start <= 2000,
                    "{period} ms, still showing {shown} at {now}"
                );
            }
        } else {
            absent(&mut s, now);
        }
        if now >= deadline {
            absent(&mut s, now);
        }
    }
    let count = rejected(&s, 12000).ok_or("missing cadence count")?;
    assert!(count > 0);
    assert_eq!(rejected(&s, 12001), Some(count));
    for i in 1..=20 {
        report(&mut s, 12000 + i * 200);
    }
    assert!((turn(&mut s, 16000)? - 6.).abs() < 0.5);
    Ok(())
}

#[test]
fn five_to_ten_hz_then_recovery() -> Test {
    switch(100, 8000)
}

#[test]
fn five_to_two_and_a_half_hz_then_recovery() -> Test {
    switch(400, 8000)
}

#[test]
fn inclusive_mean_limits_and_fractional_rejections() -> Test {
    for (interval, count, offset, allowed) in [
        (160, 13, -1, false),
        (160, 13, 0, true),
        (250, 8, 0, true),
        (250, 8, 1, false),
    ] {
        let mut s = live()?;
        for i in 0..count {
            report(&mut s, i * interval);
        }
        let t = (count * interval).saturating_add_signed(offset);
        report(&mut s, t);
        assert_eq!(state(&mut s, t).valid.turn, allowed);
        assert_eq!(rejected(&s, t), Some(u64::from(!allowed)));
    }
    Ok(())
}

#[test]
fn near_limit_fast_change_cannot_hold_wrong_rate_over_two_seconds() -> Test {
    switch(159, 8500)
}

#[test]
fn near_limit_slow_change_cannot_hold_wrong_rate_over_two_seconds() -> Test {
    switch(251, 8500)
}
