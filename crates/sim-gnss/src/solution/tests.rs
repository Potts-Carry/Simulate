use super::*;

/// Satellites of `cn0` dB-Hz at pairs of bearing and elevation, degrees.
fn sky(cn0: f64, places: &[(f64, f64)]) -> Vec<Sight> {
    places
        .iter()
        .map(|&(bearing, elevation): &(f64, f64)| {
            let (b, e) = (bearing.to_radians(), elevation.to_radians());
            let toward = DVec3::new(b.cos() * e.cos(), b.sin() * e.cos(), -e.sin());
            (toward, cn0)
        })
        .collect()
}

const FULL: [(f64, f64); 8] = [
    (10.0, 25.0),
    (60.0, 60.0),
    (120.0, 15.0),
    (170.0, 40.0),
    (215.0, 70.0),
    (250.0, 20.0),
    (300.0, 45.0),
    (340.0, 10.0),
];

#[test]
fn noise_errs_as_the_published_formula_has_it() {
    // N. Kim, equation 2.14, with a loop of 1 Hz listening for 20 ms and a spacing of 0.1 chip
    // in a front end 20 MHz wide.
    assert!((noise_m(45.0) - 0.32).abs() < 0.03, "{}", noise_m(45.0));
    assert!((noise_m(28.0) - 2.3).abs() < 0.2, "{}", noise_m(28.0));
}

#[test]
fn a_full_sky_gives_the_accuracy_receivers_have() {
    let sights = sky(46.0, &FULL);
    let plain = solve(&sights, &sights, false).unwrap();
    let corrected = solve(&sights, &sights, true).unwrap();
    assert!(
        (4.0..10.0).contains(&plain.accuracy.horizontal_m),
        "{plain:?}"
    );
    assert!(
        (0.5..1.5).contains(&corrected.accuracy.horizontal_m),
        "{corrected:?}"
    );
    // Good enough for an approach with vertical guidance: 40 m and 50 m.
    let limit = corrected.protection.unwrap();
    assert!((8.0..40.0).contains(&limit.horizontal_m), "{limit:?}");
    assert!((8.0..50.0).contains(&limit.vertical_m), "{limit:?}");
    assert_eq!(corrected.strain, 1.0);
}

#[test]
fn four_satellites_fix_but_do_not_vouch_and_three_do_neither() {
    let four = sky(46.0, &FULL[..4]);
    let solution = solve(&four, &four, false).unwrap();
    assert_eq!(solution.protection, None);
    assert_eq!(solve(&four[..3], &four, false), None);
}

#[test]
fn satellites_all_in_one_corner_give_no_position() {
    let bunched = sky(
        46.0,
        &[(10.0, 30.0), (10.5, 30.4), (11.0, 30.1), (10.2, 30.8)],
    );
    assert_eq!(solve(&bunched, &bunched, false), None);
}

#[test]
fn losing_and_weakening_satellites_strains_the_position() {
    let quiet = sky(46.0, &FULL);
    let faint = solve(&sky(28.0, &FULL), &quiet, true).unwrap();
    let fewer = solve(&sky(46.0, &FULL[..5]), &quiet, true).unwrap();
    assert!(faint.strain > 2.0, "{faint:?}");
    assert!(fewer.strain > 1.1, "{fewer:?}");
}
