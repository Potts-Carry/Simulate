use super::*;

/// 2026-12-23 09:00Z, the first valid time of a package.
const PACKAGE: i64 = 1_798_016_400;
const MINUTE_S: i64 = 60;

/// Valid times of the answers when the service holds the package that begins at `package`.
fn answered(hours: &[i64], package: i64) -> Vec<i64> {
    hours.iter().map(|hour| package + hour * HOUR_S).collect()
}

#[test]
fn the_snapshots_asked_for_cover_the_flight_before_and_after_a_new_package() {
    for minutes in (0..12 * 60).step_by(5) {
        let now = PACKAGE + minutes * MINUTE_S;
        for (departs_in, takes) in [(0, 20), (30, 60), (120, 240)] {
            let departure = now + departs_in * MINUTE_S;
            let flight = (departure, departure + takes * MINUTE_S);
            let hours = snapshot_hours(flight.0, flight.1, now);
            // The next one may be out 15 minutes early and the last one may still be served
            // half an hour late.
            for at_unix in [now + 15 * MINUTE_S, now - 30 * MINUTE_S] {
                let held = answered(&hours, package_at(at_unix));
                assert_eq!(
                    AdvisoryCoverage::new(true, held, flight, now),
                    AdvisoryCoverage::Complete,
                    "{minutes} min after the package, departure in {departs_in} min"
                );
            }
        }
    }
}

#[test]
fn only_the_snapshots_of_the_flight_are_asked_for() {
    let now = PACKAGE + 2 * HOUR_S;
    assert_eq!(snapshot_hours(now, now + HOUR_S, now), [3]);
    assert_eq!(
        snapshot_hours(now + 30 * HOUR_S, now + 31 * HOUR_S, now),
        Vec::<i64>::new()
    );
}

#[test]
fn a_snapshot_for_another_time_does_not_cover_the_flight() {
    let now = PACKAGE - 3 * MINUTE_S;
    let flight = (now, now + 20 * MINUTE_S);
    let coverage =
        |snapshots: &[i64]| AdvisoryCoverage::new(true, snapshots.iter().copied(), flight, now);
    assert_eq!(coverage(&[PACKAGE]), AdvisoryCoverage::Complete);
    assert_eq!(coverage(&[]), AdvisoryCoverage::MissingGairmets);
    let later = [PACKAGE + SNAPSHOT_S, PACKAGE + 2 * SNAPSHOT_S];
    assert_eq!(coverage(&later), AdvisoryCoverage::MissingGairmets);
    assert_eq!(
        AdvisoryCoverage::new(false, [PACKAGE], flight, now),
        AdvisoryCoverage::NoSigmets
    );
}

#[test]
fn a_flight_after_the_last_snapshot_waits_for_the_next_package() {
    let held = SNAPSHOT_HOURS.map(|hour| PACKAGE + hour * HOUR_S);
    let coverage = |departure: i64| {
        let flight = (departure, departure + 2 * HOUR_S);
        AdvisoryCoverage::new(true, held, flight, PACKAGE)
    };
    assert_eq!(coverage(PACKAGE + 11 * HOUR_S), AdvisoryCoverage::Complete);
    assert_eq!(
        coverage(PACKAGE + 12 * HOUR_S),
        AdvisoryCoverage::NotIssuedYet
    );
    assert_eq!(
        coverage(PACKAGE + 24 * HOUR_S),
        AdvisoryCoverage::NotIssuedYet
    );
}
