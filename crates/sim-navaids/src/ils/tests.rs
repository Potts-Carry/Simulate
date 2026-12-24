use super::*;
use crate::stage::at;

const PATH: f64 = 3.0;

fn glide() -> Glide {
    Glide {
        site: Site::new(40.0, -75.0, 10.0),
        angle_rad: PATH.to_radians(),
    }
}

/// The glide slope of a runway landing north, seen from 5 km out at `elevation_deg` and
/// `across_m` right of its mast.
fn seen(elevation_deg: f64, across_m: f64) -> Beam {
    let glide = glide();
    let slant_ground = 5_000.0_f64.hypot(across_m);
    let up = slant_ground * elevation_deg.to_radians().tan();
    let sight = glide
        .site
        .sight(&at(&glide.site, 0.0, [-5_000.0, across_m, up]));
    glide.beam(&sight, 0.0).unwrap()
}

/// Annex 10, 3.1.5.6: 0.0875 at 0.12 of the angle below and above the path, and at least
/// 0.22 by 0.45 of it.
#[test]
fn the_glide_slope_is_as_wide_as_annex_10_asks() {
    assert!(seen(PATH, 0.0).ddm.abs() < 1.0e-3);
    let (low, high) = (seen(0.88 * PATH, 0.0).ddm, seen(1.12 * PATH, 0.0).ddm);
    assert!((low - 0.0875).abs() < 0.001 && (high + 0.0875).abs() < 0.001);
    assert!(seen(0.45 * PATH, 0.0).ddm > 0.22);
}

#[test]
fn a_false_path_at_three_times_the_angle_leads_the_wrong_way() {
    assert!(seen(3.0 * PATH, 0.0).ddm.abs() < 0.01);
    assert!(seen(2.7 * PATH, 0.0).ddm < -0.05);
    assert!(seen(3.3 * PATH, 0.0).ddm > 0.05);
    // Between the two the carrier all but vanishes.
    assert!(seen(2.0 * PATH, 0.0).pattern_db < seen(PATH, 0.0).pattern_db - 30.0);
}

#[test]
fn the_glide_beam_covers_eight_degrees_either_side_and_nothing_behind() {
    let edge = 5_000.0 * 8.0_f64.to_radians().tan();
    let drop = seen(PATH, 0.0).pattern_db - seen(PATH, edge).pattern_db;
    assert!((1.0..2.0).contains(&drop), "{drop:.2} dB");
    let glide = glide();
    let past = glide.site.sight(&at(&glide.site, 0.0, [500.0, 0.0, 50.0]));
    assert_eq!(glide.beam(&past, 0.0), None);
}

fn localizer(back_course: bool) -> Localizer {
    Localizer {
        magnetic_course_deg: 0.0,
        true_course_rad: 0.0,
        half_width_rad: 2.0_f64.to_radians(),
        back_course,
        glide: None,
    }
}

#[test]
fn behind_the_antenna_the_needle_keeps_to_the_sides_of_the_front_course() {
    let site = Site::new(40.0, -75.0, 10.0);
    let seen = |back_course, along: f64, across: f64| {
        let sight = site.sight(&at(&site, 0.0, [along, across, 700.0]));
        localizer(back_course).beam(&sight)
    };
    for across in [-300.0, 300.0] {
        let (before, behind) = (seen(true, -20_000.0, across), seen(true, 20_000.0, across));
        let (before, behind) = (before.unwrap(), behind.unwrap());
        assert!(
            before.ddm * across < 0.0,
            "right of the course it points left"
        );
        assert!((before.ddm - behind.ddm).abs() < 1.0e-6);
        assert!((before.pattern_db - behind.pattern_db).abs() < 1.0e-6);
        assert_eq!(seen(false, -20_000.0, across), Some(before));
        assert_eq!(seen(false, 20_000.0, across), None);
    }
}

#[test]
fn the_localizer_needle_leaves_the_course_evenly_and_then_stays_out() {
    let localizer = localizer(false);
    let site = Site::new(40.0, -75.0, 10.0);
    let seen = |off_deg: f64| {
        let (sin, cos) = off_deg.to_radians().sin_cos();
        let place = at(&site, 0.0, [-20_000.0 * cos, 20_000.0 * sin, 700.0]);
        localizer.beam(&site.sight(&place))
    };
    // Right of the course the needle points left.
    let one = seen(1.0).unwrap().ddm;
    assert!(
        (one + 0.5 * LOCALIZER_FULL_SCALE_DDM).abs() < 0.001,
        "{one}"
    );
    let full = seen(-2.0).unwrap().ddm;
    assert!((full - LOCALIZER_FULL_SCALE_DDM).abs() < 0.001, "{full}");
    assert_eq!(seen(20.0).unwrap().ddm, -0.18);
    assert_eq!(seen(100.0), None);
    let level = |off_deg| seen(off_deg).unwrap().pattern_db;
    assert!((level(5.0) - level(35.0) - 3.35).abs() < 0.05);
}
