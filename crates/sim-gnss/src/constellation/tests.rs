use super::*;

/// Longitude and latitude under `satellite`, degrees.
fn below(satellite: &Satellite) -> (f64, f64) {
    let p = satellite.place;
    (
        p.y.atan2(p.x).to_degrees().rem_euclid(360.0),
        p.z.atan2(p.x.hypot(p.y)).to_degrees(),
    )
}

/// The standard lists the longitude at which every slot crosses the equator northward. It
/// rests on the same epoch as the slots, so it checks both the epoch and the Earth's turn.
#[test]
fn a_slot_crosses_the_equator_where_the_standard_says() {
    let epoch = UtcTime::from_unix_seconds(EPOCH_UNIX_S);
    // Slot, argument of latitude at the epoch and longitude of the crossing, table 3.2-1.
    for (prn, along_deg, crossing_deg) in
        [(1, 239.54, 127.85), (4, 13.22, 14.69), (27, 106.76, 1.46)]
    {
        // The table gives the crossing that comes next or was last, modulo half a day.
        let days = (360.0 - along_deg) / ALONG_DEG_PER_DAY;
        let there = satellites(epoch.advanced_by(days * 86_400.0))
            .find(|s| s.prn == prn)
            .unwrap();
        let (lon, lat) = below(&there);
        let off = (lon - crossing_deg + 90.0).rem_euclid(180.0) - 90.0;
        assert!(
            lat.abs() < 0.01,
            "slot {prn} is {lat} degrees off the equator"
        );
        assert!(
            off.abs() < 0.02,
            "slot {prn} crosses at {lon}, not {crossing_deg}"
        );
    }
}

#[test]
fn a_satellite_comes_back_over_its_track_after_a_day() {
    let day = 86_400.0 * 360.0 / (EARTH_DEG_PER_DAY - NODE_DEG_PER_DAY);
    let start = UtcTime::from_unix_seconds(1.75e9);
    for (now, later) in satellites(start).zip(satellites(start.advanced_by(day))) {
        let moved_km = now.place.distance(later.place) / 1_000.0;
        assert!(moved_km < 5.0, "slot {} is {moved_km} km off", now.prn);
    }
}

#[test]
fn every_place_sees_at_least_five_satellites_all_day() {
    for hour in 0..24 {
        let utc = UtcTime::from_unix_seconds(1.76e9 + 3_600.0 * f64::from(hour));
        for (lat, lon) in [
            (39.7f64, -75.5f64),
            (0.0, 10.0),
            (-52.0, 170.0),
            (78.0, 15.0),
        ] {
            let up = DVec3::new(
                lat.to_radians().cos() * lon.to_radians().cos(),
                lat.to_radians().cos() * lon.to_radians().sin(),
                lat.to_radians().sin(),
            );
            let high = satellites(utc)
                .filter(|s| s.prn < FIRST_CORRECTOR)
                .filter(|s| {
                    let toward = (s.place - up * 6.371e6).normalize();
                    toward.dot(up) > 5.0f64.to_radians().sin()
                })
                .count();
            assert!(high >= 5, "{high} satellites at {lat} {lon} at hour {hour}");
        }
    }
}
