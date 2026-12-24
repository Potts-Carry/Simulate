use super::*;

#[test]
fn both_files_decode_whole_and_sorted() {
    let all = stations();
    assert_eq!(all.len(), 4_962);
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
    assert_eq!(counts, [2_046, 377, 380, 1_552]);
    assert_eq!(
        inflate(BEACONS).len(),
        counts.iter().sum::<usize>() * BEACON_BYTES
    );
    assert!(beacons.dmes.is_sorted_by_key(|dme| dme.khz));
    assert!(beacons.ndbs.is_sorted_by_key(|ndb| ndb.khz));
}

fn localizer(khz: u32, ident: [u8; 4]) -> Localizer {
    let named = |station: &&Station| station.ident == ident;
    match tuned(khz).iter().find(named).unwrap().facility {
        Facility::Localizer(localizer) => localizer,
        Facility::Vor(_) => panic!("{khz} is a VOR"),
    }
}

/// The FAA calls these LDA: Washington National 19, which comes in along the river, South Lake
/// Tahoe 18, whose antenna stands before the runway, and the one that leads aircraft away from
/// Aspen. Their courses are 6 degrees wide, whatever the length of the runway. That to Concord
/// 19R is listed with 5.
#[test]
fn localizers_off_the_line_of_a_runway_are_on_the_list() {
    for (khz, ident, course_deg, width_deg) in [
        (111_350, *b"IVWH", 135.5, 6.0),
        (108_900, *b"ITVL", 187.42, 6.0),
        (108_500, *b"IPKN", 312.0, 6.0),
        (108_500, *b"ICCR", 197.76, 5.0),
    ] {
        let found = localizer(khz, ident);
        assert!((found.true_course_rad.to_degrees() - course_deg).abs() < 0.01);
        assert!((2.0 * found.half_width_rad.to_degrees() - width_deg).abs() < 1.0e-6);
        assert_eq!(found.glide, None);
    }
}

#[test]
fn every_localizer_and_glide_slope_in_service_is_counted() {
    let localizers = stations()
        .iter()
        .filter_map(|station| match station.facility {
            Facility::Localizer(localizer) => Some(localizer),
            Facility::Vor(_) => None,
        });
    let (with, without): (Vec<_>, Vec<_>) = localizers.partition(|found| found.glide.is_some());
    assert_eq!([with.len(), without.len()], [1_380, 172]);
    let back = with
        .iter()
        .chain(&without)
        .filter(|found| found.back_course);
    assert_eq!(back.count(), 219);
}

/// The beam is 350 feet wide to either side at the threshold. Its antenna stands farthest
/// back at Edwards, 5,210 m behind the threshold of 23L, and no beam is wider than 3 degrees.
#[test]
fn every_localizer_has_a_course_width_of_its_own() {
    for station in stations() {
        if let Facility::Localizer(localizer) = station.facility {
            assert!(beacons().widths.contains_key(&(station.khz, station.ident)));
            let [least, most] = [1.175_f64, 3.0].map(f64::to_radians);
            let half = localizer.half_width_rad;
            assert!((least..=most).contains(&half), "{half}");
        }
    }
}
