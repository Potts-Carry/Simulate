//! End-to-end checks against surveyed NASR stations.

use super::*;
use sim_geo::ecef_to_geodetic;

fn at_offset(site: &Antenna, course: f64, ahead: f64, right: f64, height: f64) -> Listener {
    let (s, c) = course.to_radians().sin_cos();
    let offset =
        site.local.north() * (c * ahead - s * right) + site.local.east() * (s * ahead + c * right);
    let pos = ecef_to_geodetic(site.origin + offset);
    Listener::new(
        Geodetic {
            height_m: site.elevation_m + height,
            ..pos
        },
        0.,
    )
}

#[test]
fn smyrna_uses_station_declination_and_rejects_overflight() -> Result<(), &'static str> {
    let eno = catalog::tuned(111400)
        .iter()
        .find(|s| s.ident == *b"ENO\0")
        .ok_or("ENO")?;
    let north = at_offset(&eno.site, 0., 6000., 0., 940.);
    let received = north.receive(111400).ok_or("VORTAC")?;
    assert_eq!(received.ident, *b"ENO\0");
    assert!((received.field.inbound_deg() - 189.).abs() < 0.001);
    assert_eq!(north.nearest(false), Some(received));
    assert!(
        at_offset(&eno.site, 0., 0., 0., 940.)
            .receive(111400)
            .is_none()
    );
    assert!(
        at_offset(&eno.site, 0., 90. * NM, 0., 940.)
            .receive(111400)
            .is_none()
    );
    Ok(())
}

#[test]
fn newark_front_course_uses_distinct_antennas_and_paired_glide() -> Result<(), &'static str> {
    let loc = catalog::tuned(108700)
        .iter()
        .find(|s| s.ident == *b"ILSQ")
        .ok_or("I-LSQ")?;
    let Facility::Localizer {
        course_deg,
        glide: Some(gs),
    } = loc.facility
    else {
        return Err("22L");
    };
    assert!((course_deg - 218.83).abs() < 0.01);
    assert!((gs.antenna.elevation_m - 7.3 * FT).abs() < 0.01);
    let course = course_deg + loc.variation_deg;
    let gs_delta = gs.antenna.origin - loc.site.origin;
    let dir = loc.site.local.north() * course.to_radians().cos()
        + loc.site.local.east() * course.to_radians().sin();
    let dist = 5. * NM;
    for sign in [-1., 1.] {
        let height = gs.antenna.elevation_m - loc.site.elevation_m
            + dist * (3. + sign * 0.35_f64).to_radians().tan();
        let receiver = at_offset(
            &loc.site,
            course,
            gs_delta.dot(dir) - dist,
            sign * 120.,
            height,
        );
        let signal = receiver.receive(108700).ok_or("coverage")?;
        let Field::Localizer {
            right_deg,
            up_deg: Some(up),
            ..
        } = signal.field
        else {
            return Err("pair");
        };
        assert_eq!(signal.ident, *b"ILSQ");
        assert!((-sign * up - 0.35).abs() < 0.01);
        assert!(right_deg * sign < 0.);
    }
    let out = |along, right| at_offset(&loc.site, course, along, right, 420.);
    assert!(loc.sample(out(3000., 0.)).is_none());
    assert!(loc.sample(out(-19. * NM, 0.)).is_none());
    assert!(loc.sample(out(-12. * NM, 3. * NM)).is_none());
    assert!(matches!(
        loc.sample(out(-14. * NM, 0.)),
        Some(Field::Localizer { up_deg: None, .. })
    ));
    Ok(())
}

#[test]
fn vor_volumes_change_by_station_class_and_altitude() {
    assert_eq!(vor_range_nm(b'T', 1800.), 25.);
    assert_eq!(vor_range_nm(b'T', 14000.), 0.);
    assert_eq!(vor_range_nm(b'V', 5200.), 70.);
    assert_eq!(vor_range_nm(b'W', 19000.), 130.);
    assert_eq!(vor_range_nm(b'H', 47000.), 100.);
    assert!(vor_range_nm(b'L', 40.) < 20.);
}

#[test]
fn reciprocal_newark_localizers_share_one_frequency() -> Result<(), &'static str> {
    let airborne = Listener::new(Geodetic::from_degrees(40.688, -74.1675, 30.), 0.);
    let north = airborne.approach(25.82);
    let south = airborne.approach(205.83);
    let first = north.receive(108700).ok_or("04R")?;
    let other = south.receive(108700).ok_or("22L")?;
    assert_eq!(first.ident, *b"IEZA");
    assert_eq!(other.ident, *b"ILSQ");
    assert_eq!(south.receive_locked(108700, Some(first.ident)), Some(first));

    // Do not flip to the reciprocal beam just after overflying the
    // transmitter. A different airport on the channel can be acquired.
    let departed = Listener::new(Geodetic::from_degrees(40.770, -74.115, 455.), 0.);
    assert_eq!(departed.receive(108700).map(|s| s.ident), Some(other.ident));
    assert_eq!(departed.receive_locked(108700, Some(first.ident)), None);
    let augusta = Listener::new(Geodetic::from_degrees(44.38, -69.84, 525.), 0.);
    let far = augusta.receive_locked(108700, Some(first.ident));
    assert_eq!(far.map(|s| s.ident), Some(*b"IAUG"));
    Ok(())
}
