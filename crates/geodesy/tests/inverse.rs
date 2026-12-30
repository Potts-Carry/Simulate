//! Independent reference distances and forward bearings on WGS-84.
use geodesy::{Geodetic, wgs84_inverse};

#[test]
fn inverse_equator_and_oblique() -> Result<(), &'static str> {
    let point = |lat, lon| Geodetic::from_degrees(lat, lon, 0.);
    let delta = (926_000_f64 / 6_378_137.).to_degrees();
    let line = wgs84_inverse(point(0., 178.), point(0., delta - 182.)).ok_or("equator")?;
    assert!((line.distance_m - 926_000.).abs() < 1.);
    assert!((line.initial_deg - 90.).abs() < 0.001);
    assert!((line.final_deg - 90.).abs() < 0.001);
    let line =
        wgs84_inverse(point(50.06632, -5.71475), point(58.64402, -3.07009)).ok_or("oblique")?;
    assert!((line.distance_m - 969_954.166).abs() < 1.);
    assert!((line.initial_deg - 9.141877).abs() < 0.001);
    assert!((line.final_deg - 11.29722).abs() < 0.001);
    Ok(())
}

#[test]
fn inverse_rejects_ambiguous_or_invalid_points() {
    let start = Geodetic::from_degrees(0., 0., 0.);
    for (lat, lon) in [
        (0., 0.),
        (0., 180.),
        (0.0001, 179.999),
        (91., 0.),
        (0., f64::NAN),
    ] {
        assert!(wgs84_inverse(start, Geodetic::from_degrees(lat, lon, 0.)).is_none());
    }
}
