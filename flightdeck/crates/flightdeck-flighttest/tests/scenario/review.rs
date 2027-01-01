use super::{
    Flight, Report, Test, Verdict, fly, report,
    scenario::{Variant, build},
    series, verdict,
};

pub(super) fn trial(case: Flight, mode: Variant) -> Result<Report, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    build(dir.path(), case, mode)?;
    Ok(report(&[dir.path()], Some(dir.path()))?)
}

fn settled(r: &Report, id: &str, part: &str) -> Test {
    let v = verdict(r, id)?;
    assert!(
        matches!(v,Verdict::Settled{value,..} if value.contains(part)),
        "{id} needs {part} got {v:?}"
    );
    Ok(())
}

#[test]
fn polls_are_not_restarts() -> Test {
    let r = fly(Flight::Polls)?;
    let v = verdict(&r, "fpl-gtn-restart")?;
    assert!(!matches!(v, Verdict::Settled { .. }), "{v:?}");
    settled(&fly(Flight::Silence)?, "fpl-gtn-restart", "restored")
}
#[test]
fn restart_empty_duration() -> Test {
    settled(
        &fly(Flight::EmptyThenBack)?,
        "fpl-gtn-restart",
        "empty for 1000 ms",
    )
}
#[test]
fn delayed_rounded_echo() -> Test {
    settled(&fly(Flight::Delayed)?, "fpl-send-latency", "61000 ms")
}
#[test]
fn missing_or_changed_echo() -> Test {
    for case in [Flight::Missing, Flight::Different] {
        let r = fly(case)?;
        let v = verdict(&r, "fpl-send-latency")?;
        assert!(matches!(v, Verdict::Contradicted { .. }), "{case:?} {v:?}");
    }
    Ok(())
}
#[test]
fn old_and_day_ambiguous_products() -> Test {
    let r = fly(Flight::Old)?;
    settled(&r, "fisb-age", "173210")?;
    settled(&r, "fisb-age", "day unknown")
}
#[test]
fn receipt_bursts_are_not_missing_epochs() -> Test {
    let r = series(Flight::Navigator, Variant::Real)?;
    settled(&r, "gps-5hz", "0.00 gaps/h")?;
    settled(&r, "gps-5hz", "receive")
}
#[test]
fn missing_utc_epoch_with_short_receipt_interval() -> Test {
    let r = fly(Flight::MissingEpoch)?;
    let e = r
        .entries
        .iter()
        .find(|e| e.test.id == "gps-5hz")
        .ok_or("GPS")?;
    assert!(matches!(e.verdict, Verdict::NotEnoughData { .. }) && e.summary.contains("1 missing"));
    let all = series(Flight::MissingEpoch, Variant::Clean)?;
    let v = verdict(&all, "gps-5hz")?;
    assert!(
        matches!(v,Verdict::Contradicted{why} if why.contains("3 missing")),
        "{v:?}"
    );
    Ok(())
}
#[test]
fn incomplete_tail_preserves_complete_file() -> Test {
    settled(&fly(Flight::Incomplete)?, "fisb-segments", "")
}
#[test]
fn source_is_explicit_without_tablet_gps() -> Test {
    for (r, source) in [
        (series(Flight::Normal, Variant::Real)?, "panel"),
        (series(Flight::Device, Variant::Clean)?, "device_gps"),
    ] {
        settled(&r, "alt-baro-field", "")?;
        let row = r
            .entries
            .iter()
            .find(|e| e.test.id == "alt-baro-field")
            .ok_or("landing")?;
        assert!(serde_json::to_string(&row.evidence)?.contains(source));
    }
    Ok(())
}
#[test]
fn burst_turns_and_noisy_straights() -> Test {
    let r = series(Flight::Normal, Variant::Real)?;
    for id in [
        "ahrs-w5-rate",
        "ahrs-w3-bias",
        "ahrs-w3-scale",
        "ahrs-w4-axis",
    ] {
        settled(&r, id, "")?;
    }
    Ok(())
}
#[test]
fn separate_holds_use_their_own_markers() -> Test {
    let r = fly(Flight::SplitHolds)?;
    for id in ["hold-course", "hold-turn", "hold-distance", "hold-altitude"] {
        settled(&r, id, "")?;
    }
    Ok(())
}
#[test]
fn ordinary_passage_adds_to_arrival() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let (a, b) = (dir.path().join("one"), dir.path().join("two"));
    build(&a, Flight::Passage, Variant::Clean)?;
    build(&b, Flight::Arrival, Variant::Clean)?;
    let both = report(&[&a, &b], None)?;
    settled(&both, "fpl-sequencing", "passage")?;
    let repeated = report(&[&a, &a, &a], None)?;
    assert!(matches!(
        verdict(&repeated, "fpl-sequencing")?,
        Verdict::NotEnoughData { have: 1, .. }
    ));
    Ok(())
}
#[test]
fn quiet_link_has_independent_findings() -> Test {
    let r = series(Flight::Quiet, Variant::Clean)?;
    for part in [
        "0 gaps",
        "0 lost fragments",
        "longest",
        "lock not seen",
        "background not seen",
        "reconnect not seen",
    ] {
        settled(&r, "link-health", part)?;
    }
    Ok(())
}
#[test]
fn use_only_verified_prefix() -> Test {
    let r = fly(Flight::Cut)?;
    settled(&r, "ahrs-w5-rate", "body")?;
    assert!(r.flights.first().is_some_and(|f| f.cut));
    assert!(serde_json::to_string(&r.flights)?.contains("\"used_through_ms\":660000"));
    Ok(())
}
#[test]
fn pilot_sees_numeric_result_or_missing_condition() -> Test {
    for (case, part) in [
        (Flight::Normal, "32.0 counts per °/s"),
        (Flight::OneBank, "second bank angle"),
    ] {
        let r = fly(case)?;
        let yaw = r
            .entries
            .iter()
            .find(|e| e.test.id == "ahrs-w5-rate")
            .ok_or("yaw")?;
        assert!(yaw.summary.contains(part), "{}", yaw.summary);
    }
    Ok(())
}
fn noisy_counterexample(case: Flight, id: &str) -> Test {
    let r = trial(case, Variant::Real)?;
    let v = verdict(&r, id)?;
    assert!(matches!(v, Verdict::Contradicted { .. }), "{case:?} {v:?}");
    Ok(())
}
#[test]
fn real_scale_counterexample() -> Test {
    noisy_counterexample(Flight::WrongScale, "ahrs-w5-rate")
}
#[test]
fn real_heading_counterexample() -> Test {
    noisy_counterexample(Flight::Heading, "ahrs-w5-rate")
}
#[test]
fn real_sign_counterexample() -> Test {
    noisy_counterexample(Flight::Reversed, "ahrs-w3-scale")
}

#[test]
fn bad_last_hash_keeps_only_earlier_parts() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    build(dir.path(), Flight::Normal, Variant::Clean)?;
    let file = dir.path().join("part-003.tsv");
    std::fs::write(
        &file,
        std::fs::read_to_string(&file)?.replacen("device_pressure", "DEVICE_pressure", 1),
    )?;
    let r = report(&[dir.path()], Some(dir.path()))?;
    settled(&r, "ahrs-w5-rate", "body")?;
    assert!(!matches!(
        verdict(&r, "alt-baro-field")?,
        Verdict::Settled { .. }
    ));
    assert!(r.markdown().contains("used through 599800 ms"));
    Ok(())
}

#[test]
fn later_clock_step_does_not_erase_good_ages() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    build(&a, Flight::Normal, Variant::Clean)?;
    build(&b, Flight::ClockStep, Variant::Clean)?;
    settled(&report(&[&a, &b], None)?, "fisb-age", "")
}

#[test]
fn evidence_tracks_the_source_at_the_event() -> Test {
    let r = fly(Flight::Normal)?;
    for (id, t) in [("fisb-products", 410000), ("fpl-sequencing", 345000)] {
        let e = r.entries.iter().find(|e| e.test.id == id).ok_or("row")?;
        assert!(
            e.evidence.iter().any(|x| x.from_ms <= t && x.to_ms >= t),
            "{id} {:?}",
            e.evidence
        );
    }
    Ok(())
}

#[test]
fn two_short_climbs_on_different_receivers_do_not_combine() -> Test {
    let r = fly(Flight::SourceSwitch)?;
    let v = verdict(&r, "alt-cabin-behaviour")?;
    assert!(!matches!(v, Verdict::Settled { .. }), "{v:?}");
    let field = r
        .entries
        .iter()
        .find(|e| e.test.id == "alt-baro-field")
        .ok_or("field")?;
    assert!(
        field
            .evidence
            .iter()
            .any(|r| r.position_source == Some("device_gps"))
    );
    Ok(())
}

#[test]
fn arrival_needs_no_cabin_sensor() -> Test {
    settled(
        &trial(Flight::NoCabinSensor, Variant::Real)?,
        "fpl-sequencing",
        "missed approach",
    )
}

#[test]
fn unique_categories_do_not_bridge_a_gap() -> Test {
    let r = fly(Flight::SequenceGap)?;
    let v = verdict(&r, "fpl-sequencing")?;
    assert!(matches!(v, Verdict::NotEnoughData { have: 2, .. }), "{v:?}");
    Ok(())
}

#[test]
fn recovery_cut_uses_prior_rows() -> Test {
    let r = fly(Flight::RecoveryCut)?;
    assert!(r.flights.first().is_some_and(|f| f.cut));
    settled(&r, "ahrs-w5-rate", "body")
}

#[test]
fn cancellation_interrupts_both_scans() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    build(dir.path(), Flight::Short, Variant::Clean)?;
    let paths = [dir.path()];
    let rows = report(&paths, None)?.flights.first().ok_or("flight")?.rows;
    for stop in [10, rows + 10] {
        let count = std::cell::Cell::new(0);
        let result = flightdeck_flighttest::recordings(&paths, true, || {
            count.set(count.get() + 1);
            count.get() >= stop
        });
        assert!(matches!(result,Err(e) if e.kind()==std::io::ErrorKind::Interrupted));
    }
    Ok(())
}

#[test]
fn real_delivery_profile_is_measured_on_the_recording() -> Test {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    build(dir.path(), Flight::Navigator, Variant::Real)?;
    let mut intervals = std::collections::BTreeMap::<u64, u64>::new();
    let mut last = None;
    for part in 1..=3 {
        let data = std::fs::read_to_string(dir.path().join(format!("part-{part:03}.tsv")))?;
        assert!(!data.contains("\tdevice_gps\t"));
        for line in data
            .lines()
            .filter(|l| l.contains("\tdevice_to_controller\t"))
        {
            let ms = line.split('\t').next().ok_or("time")?.parse::<u64>()?;
            if let Some(t) = last.replace(ms) {
                *intervals.entry(ms - t).or_default() += 1;
            }
        }
    }
    assert_eq!(
        intervals.keys().copied().collect::<Vec<_>>(),
        [0, 200, 400, 600, 1000]
    );
    assert_eq!(intervals.get(&1000), Some(&1));
    Ok(())
}

#[test]
fn all_conclusions_show_a_number_in_plain_words() -> Test {
    for case in [
        Flight::Normal,
        Flight::Fault,
        Flight::WrongScale,
        Flight::Navigator,
    ] {
        for e in trial(case, Variant::Real)?.entries {
            if matches!(
                e.verdict,
                Verdict::Settled { .. } | Verdict::Contradicted { .. }
            ) {
                assert!(
                    e.summary.chars().any(|c| c.is_ascii_digit()),
                    "{} {}",
                    e.test.id,
                    e.summary
                );
                for code in [
                    "FPN/",
                    "0x",
                    "1009",
                    "2201",
                    "StaticBlocked",
                    "true",
                    "false",
                    "{",
                    "[",
                ] {
                    assert!(!e.summary.contains(code), "{}", e.summary);
                }
            }
        }
    }
    Ok(())
}
#[test]
fn real_equal_bank_is_insufficient() -> Test {
    let r = trial(Flight::OneBank, Variant::Real)?;
    assert!(matches!(
        verdict(&r, "ahrs-w5-rate")?,
        Verdict::NotEnoughData { .. }
    ));
    Ok(())
}

#[test]
fn unresolved_fit_keeps_its_two_turns() -> Test {
    let r = fly(Flight::AmbiguousScale)?;
    let v = verdict(&r, "ahrs-w5-rate")?;
    assert!(
        matches!(v,Verdict::NotEnoughData{have:2,need} if need.contains("1%")),
        "{v:?}"
    );
    Ok(())
}

#[test]
fn filtering_does_not_discard_a_thirty_one_degree_turn() -> Test {
    settled(&fly(Flight::ShortTurns)?, "ahrs-w5-rate", "body")
}
