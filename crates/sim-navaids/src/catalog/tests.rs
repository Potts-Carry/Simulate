use super::*;

#[test]
fn both_files_decode_whole_and_sorted() {
    let all = stations();
    assert_eq!(all.len(), 4_936);
    assert_eq!(inflate(RADIOS).len(), all.len() * RADIO_BYTES);
    assert!(all.is_sorted_by_key(|station| station.khz));
    for station in all {
        assert!((108_000..118_000).contains(&station.khz));
        assert!(station.site.origin.is_finite() && station.variation_deg.abs() < 180.0);
    }
    let beacons = beacons();
    let counts = [
        beacons.dmes.len(),
        beacons.ndbs.len(),
        beacons.markers.len(),
        beacons.widths.len(),
    ];
    assert_eq!(counts, [2_046, 377, 363, 1_526]);
    assert_eq!(
        inflate(BEACONS).len(),
        counts.iter().sum::<usize>() * BEACON_BYTES
    );
    assert!(beacons.dmes.is_sorted_by_key(|dme| dme.khz));
    assert!(beacons.ndbs.is_sorted_by_key(|ndb| ndb.khz));
}

/// The beam is 350 feet wide to either side at the threshold. Its antenna stands farthest
/// back, 17,000 feet, on the 16,000 feet of Denver's longest runway, and no beam is wider
/// than 3 degrees.
#[test]
fn every_localizer_has_a_course_width_of_its_own() {
    for station in stations() {
        if let Facility::Localizer(localizer) = station.facility {
            assert!(beacons().widths.contains_key(&(station.khz, station.ident)));
            let [least, most] = [1.179_f64, 3.0].map(f64::to_radians);
            let half = localizer.half_width_rad;
            assert!((least..=most).contains(&half), "{half}");
        }
    }
}
