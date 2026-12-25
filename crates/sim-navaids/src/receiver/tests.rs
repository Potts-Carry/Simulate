//! Flights about surveyed FAA stations, over ground simple enough to reason about.

use super::*;
use crate::RunwayInUse;
use crate::stage::{Land, NM, Wind, at, plain, scene};

const CALM: Wind = Wind(0.0, 0.0);

fn find(khz: u32, ident: &[u8]) -> &'static Station {
    let named = |station: &&Station| station.ident.starts_with(ident);
    catalog::tuned(khz).iter().find(named).unwrap()
}

/// What a new receiver hears on the channel of `station`.
fn hear(station: &Station, listener: &Listener, air: &Wind, land: &Land) -> Option<Reception> {
    NavReceiver::default()
        .listen(station.khz, listener, scene(air, land))
        .unwrap()
}

/// Smyrna, Delaware: a VORTAC with a declination of 9 degrees west.
fn smyrna() -> &'static Station {
    find(111_400, b"ENO")
}

#[test]
fn a_vor_gives_radials_from_its_own_magnetic_north() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let north = at(&eno.site, 0.0, [6_000.0, 0.0, 940.0]);
    let heard = hear(eno, &north, &CALM, &land).unwrap();
    assert_eq!(heard.ident, *b"ENO\0");
    assert!((heard.field.inbound_deg() - 189.0).abs() < 0.1);
    let found = NavReceiver::default()
        .seek(false, &north, scene(&CALM, &land))
        .unwrap();
    assert_eq!(found, Some(heard));
}

#[test]
fn over_the_station_the_flag_comes_up() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let overhead = at(&eno.site, 0.0, [200.0, 0.0, 1_500.0]);
    assert_eq!(hear(eno, &overhead, &CALM, &land), None);
    let past = at(&eno.site, 0.0, [1_500.0, 0.0, 1_500.0]);
    assert!(hear(eno, &past, &CALM, &land).is_some());
}

/// From 940 m the horizon is 126 km off, or 68 nautical miles.
#[test]
fn the_horizon_ends_a_low_flight_s_reception_and_climbing_brings_it_back() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let away =
        |nm: f64, up: f64| hear(eno, &at(&eno.site, 270.0, [nm * NM, 0.0, up]), &CALM, &land);
    assert!(away(40.0, 940.0).is_some());
    assert_eq!(away(120.0, 940.0), None);
    assert!(away(120.0, 9_000.0).is_some());
}

#[test]
fn a_ridge_hides_the_station_from_a_valley() {
    let eno = smyrna();
    let base = eno.site.elevation_m;
    let ridge = Land {
        height_m: base,
        ridge: Some((eno.site.position, [38_000.0, 41_000.0], 1_800.0)),
    };
    let valley = at(&eno.site, 270.0, [46_000.0, 0.0, 350.0]);
    let above = at(&eno.site, 270.0, [46_000.0, 0.0, 3_500.0]);
    assert!(hear(eno, &valley, &CALM, &plain(base)).is_some());
    assert_eq!(hear(eno, &valley, &CALM, &ridge), None);
    assert!(hear(eno, &above, &CALM, &ridge).is_some());
}

#[test]
fn two_stations_of_like_strength_raise_the_flag() {
    assert_eq!(strongest(&[-70.0], 0.0, COURSE_FLAG_DBM), Some(0));
    assert_eq!(strongest(&[-90.0, -70.0], 0.0, COURSE_FLAG_DBM), Some(1));
    assert_eq!(strongest(&[-73.0, -70.0], 0.0, COURSE_FLAG_DBM), None);
    // Four of them 9 dB down add up to one 3 dB down.
    let crowd = [-70.0, -79.0, -79.0, -79.0, -79.0];
    assert_eq!(strongest(&crowd, 0.0, COURSE_FLAG_DBM), None);
    assert_eq!(strongest(&[-101.5], 0.0, COURSE_FLAG_DBM), None);
    assert_eq!(strongest(&[], 0.0, COURSE_FLAG_DBM), None);
}

/// Newark runway 22L, whose localizer shares 108.7 MHz with that of 04R.
fn newark() -> (&'static Station, crate::ils::Localizer) {
    let station = find(108_700, b"ILSQ");
    let Facility::Localizer(localizer) = station.facility else {
        panic!("22L has a localizer");
    };
    (station, localizer)
}

/// On final to 22L, `across_m` right of the course at `elevation_deg` over the glide slope
/// mast, `out_m` before it.
fn on_final(out_m: f64, across_m: f64, elevation_deg: f64) -> Listener {
    let (station, localizer) = newark();
    let mast = localizer.glide.unwrap().site;
    let course = localizer.true_course_rad;
    let (ahead, _) = station.site.sight(&at(&mast, 0.0, [0.0; 3])).along(course);
    let up = out_m * elevation_deg.to_radians().tan() + mast.elevation_m - station.site.elevation_m;
    let place = [ahead - out_m, across_m, up];
    let mut listener = at(&station.site, course.to_degrees(), place);
    listener.runway = Some(RunwayInUse {
        threshold: mast.position,
        true_course_rad: course,
    });
    listener
}

#[test]
fn on_final_both_needles_point_to_the_beam() {
    let (station, localizer) = newark();
    let land = plain(station.site.elevation_m);
    for side in [-1.0, 1.0] {
        let place = on_final(9_000.0, side * 100.0, 3.0 + side * 0.2);
        let heard = hear(station, &place, &CALM, &land).unwrap();
        assert_eq!(heard.ident, *b"ILSQ");
        let Field::Localizer {
            course_deg,
            ddm,
            glide_ddm: Some(glide),
        } = heard.field
        else {
            panic!("{heard:?}");
        };
        assert!((course_deg - 218.83).abs() < 0.01);
        // Right of the course and above the path the needles point left and down.
        assert!(ddm * side < 0.0 && glide * side < 0.0, "{ddm} {glide}");
        // 0.2 degrees is 0.067 of the path angle; 0.0875 belongs to 0.12 of it.
        assert!(
            (glide.abs() - 0.0875 * 0.0667 / 0.12).abs() < 0.004,
            "{glide}"
        );
    }
    // The needle is full over 107 m beside the threshold, by Annex 10's 0.00145 a metre. That
    // threshold is displaced and lies 2,857 m before the antenna.
    let full_scale_m = 2_857.0 * localizer.half_width_rad.tan();
    assert!(
        (full_scale_m - 0.155 / 0.00145).abs() < 1.0,
        "{full_scale_m}"
    );
}

#[test]
fn only_the_end_in_use_is_on_the_air() {
    let (south, _) = newark();
    let north = find(108_700, b"IEZA");
    let land = plain(south.site.elevation_m);
    let mut between = at(&south.site, 0.0, [-900.0, 900.0, 400.0]);
    let on = |listener: &Listener, wind: &Wind| {
        [north, south].map(|end| interlock::on_air(end, listener, scene(wind, &land)))
    };
    // A wind from the north-east lands aircraft that way.
    assert_eq!(on(&between, &Wind(-6.0, -5.0)), [true, false]);
    assert_eq!(on(&between, &Wind(6.0, 5.0)), [false, true]);
    let [first, second] = on(&between, &CALM);
    assert!(first != second);
    // The runway the pilot is cleared for outranks the wind.
    between.runway = on_final(9_000.0, 0.0, 3.0).runway;
    assert_eq!(on(&between, &Wind(-6.0, -5.0)), [false, true]);
}

/// Fayetteville, Arkansas, and Salt Lake City: one end of a runway has an ILS, the other an LDA
/// on the same frequency, each with a DME.
#[test]
fn an_lda_and_the_ils_of_the_other_end_take_turns() {
    for (khz, ils, lda) in [(111_900, b"IFYV", b"ILFH"), (111_500, b"IBNT", b"IUTJ")] {
        let ends = [ils, lda].map(|ident| find(khz, ident));
        let land = plain(ends[0].site.elevation_m);
        let mut abeam = at(&ends[0].site, 90.0, [6_000.0, 0.0, 900.0]);
        let on = |listener: &Listener, wind: &Wind| {
            let scene = scene(wind, &land);
            let on_air = ends.map(|end| interlock::on_air(end, listener, scene));
            let range = NavReceiver::default().range(khz, listener, scene).unwrap();
            (on_air, range.map(|reading| reading.ident))
        };
        let (to_ils, to_lda) = (([true, false], Some(*ils)), ([false, true], Some(*lda)));
        assert_eq!(on(&abeam, &Wind(6.0, 0.0)), to_ils);
        assert_eq!(on(&abeam, &Wind(-6.0, 0.0)), to_lda);
        // The runway in use outranks the wind.
        for (end, expected) in ends.into_iter().zip([to_ils, to_lda]) {
            let Facility::Localizer(localizer) = end.facility else {
                panic!("{end:?}");
            };
            abeam.runway = Some(RunwayInUse {
                threshold: end.site.position,
                true_course_rad: localizer.true_course_rad,
            });
            assert_eq!(on(&abeam, &Wind(6.0, 0.0)), expected);
            assert_eq!(on(&abeam, &Wind(-6.0, 0.0)), expected);
        }
    }
}

#[test]
fn past_the_antenna_the_localizer_is_gone_until_another_airport_s_comes_in() {
    let (station, localizer) = newark();
    let land = plain(station.site.elevation_m);
    let course = localizer.true_course_rad.to_degrees();
    let mut past = at(&station.site, course, [3_000.0, 0.0, 300.0]);
    past.runway = on_final(9_000.0, 0.0, 3.0).runway;
    assert_ne!(
        hear(station, &past, &CALM, &land).map(|heard| heard.ident),
        Some(*b"ILSQ")
    );
    let augusta = find(108_700, b"IAUG");
    let Facility::Localizer(there) = augusta.facility else {
        panic!("Augusta has a localizer");
    };
    let in_maine = at(
        &augusta.site,
        there.true_course_rad.to_degrees(),
        [-12_000.0, 0.0, 600.0],
    );
    let land = plain(augusta.site.elevation_m);
    let heard = hear(augusta, &in_maine, &CALM, &land).unwrap();
    assert_eq!(heard.ident, *b"IAUG");
}

/// Washington National: the course to runway 19 meets the runway at 40 degrees.
#[test]
fn an_approach_at_an_angle_to_its_runway_has_a_localizer() {
    let station = find(111_350, b"IVWH");
    let land = plain(station.site.elevation_m);
    let mut inbound = at(&station.site, 135.5, [-12_000.0, 300.0, 700.0]);
    inbound.runway = Some(RunwayInUse {
        threshold: at(&station.site, 287.0, [2_085.0, 0.0, 0.0]).position,
        true_course_rad: 175.0_f64.to_radians(),
    });
    let heard = hear(station, &inbound, &CALM, &land).unwrap();
    assert_eq!(heard.ident, *b"IVWH");
    let Field::Localizer { ddm, glide_ddm, .. } = heard.field else {
        panic!("{heard:?}");
    };
    // 300 m to the right is 1.43 degrees, of the 3 that fill the scale.
    assert!((ddm + 0.155 * 1.432 / 3.0).abs() < 0.001, "{ddm}");
    assert_eq!(glide_ddm, None);
}

/// Brownsville 13, whose back course leads to runway 31, 300 m right of the front course and
/// 12 km from the antenna on either side of it.
#[test]
fn a_back_course_is_flown_in_on_with_the_needle_reversed_and_no_glide_slope() {
    let station = find(110_300, b"IBRO");
    let land = plain(station.site.elevation_m);
    let heard = [-12_000.0, 12_000.0].map(|along| {
        let place = at(&station.site, 135.4, [along, 300.0, 700.0]);
        let heard = hear(station, &place, &CALM, &land).unwrap();
        assert_eq!(heard.ident, *b"IBRO");
        let Field::Localizer {
            course_deg,
            ddm,
            glide_ddm,
        } = heard.field
        else {
            panic!("{heard:?}");
        };
        assert!((course_deg - 132.4).abs() < 0.01, "always the front course");
        (ddm, glide_ddm.is_some())
    });
    let [(before, slope_before), (behind, slope_behind)] = heard;
    // Right of the front course is left of the way in to runway 31: the needle points left
    // there too, away from the course.
    assert!(before < -0.05 && (before - behind).abs() < 1.0e-4);
    assert!(slope_before && !slope_behind);
}

#[test]
fn seeking_a_localizer_passes_over_a_back_course() {
    let station = find(110_300, b"IBRO");
    let land = plain(station.site.elevation_m);
    let found = [-12_000.0, 12_000.0].map(|along| {
        let place = at(&station.site, 135.4, [along, 0.0, 700.0]);
        let found = NavReceiver::default().seek(true, &place, scene(&CALM, &land));
        found.unwrap().is_some_and(|heard| heard.ident == *b"IBRO")
    });
    assert_eq!(found, [true, false]);
}

/// Aspen's I-PKN leads away from the airport, so its back course is flown outbound and the
/// needle points the right way.
#[test]
fn the_missed_approach_at_aspen_has_its_course() {
    let station = find(108_500, b"IPKN");
    let land = plain(station.site.elevation_m);
    let outbound = at(&station.site, 312.0, [15_000.0, -400.0, 1_500.0]);
    let heard = hear(station, &outbound, &CALM, &land).unwrap();
    let Field::Localizer { ddm, .. } = heard.field else {
        panic!("{heard:?}");
    };
    assert_eq!(heard.ident, *b"IPKN");
    assert!(ddm > 0.05, "left of the way out it points right: {ddm}");
}

#[test]
fn seeking_a_localizer_finds_that_of_the_runway_in_use() {
    let land = plain(5.0);
    let place = on_final(12_000.0, 0.0, 3.0);
    let found = NavReceiver::default()
        .seek(true, &place, scene(&CALM, &land))
        .unwrap()
        .unwrap();
    assert_eq!(found.ident, *b"ILSQ");
}

#[test]
fn a_dme_reads_the_slant_range_and_the_height_overhead() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let range = |place: [f64; 3]| {
        NavReceiver::default()
            .range(eno.khz, &at(&eno.site, 270.0, place), scene(&CALM, &land))
            .unwrap()
    };
    let abeam = range([30_000.0, 0.0, 3_000.0]).unwrap();
    assert_eq!(abeam.ident, *b"ENO\0");
    let slant = 30_000.0_f64.hypot(3_000.0);
    // The transponder stands a little way from the VOR and 10 m up.
    assert!(
        (abeam.slant_m - slant).abs() < 100.0,
        "{:.0}",
        abeam.slant_m
    );
    let overhead = range([0.0, 0.0, 3_000.0]).unwrap();
    assert!(
        (overhead.slant_m - 2_990.0).abs() < 30.0,
        "{:.0}",
        overhead.slant_m
    );
    assert_eq!(range([150.0 * NM, 0.0, 900.0]), None);
}

#[test]
fn a_dme_gives_the_ground_speed_only_on_the_way_to_the_station() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let closing = |track_deg: f64| {
        let mut west = at(&eno.site, 270.0, [30_000.0, 0.0, 1_000.0]);
        let (sin, cos) = track_deg.to_radians().sin_cos();
        west.velocity_ecef_m_s =
            60.0 * (cos * eno.site.local.north() + sin * eno.site.local.east());
        let reading = NavReceiver::default()
            .range(eno.khz, &west, scene(&CALM, &land))
            .unwrap();
        reading.unwrap().closing_m_s
    };
    assert!((closing(90.0) - 60.0).abs() < 0.2);
    assert!((closing(270.0) + 60.0).abs() < 0.2);
    assert!(closing(0.0).abs() < 1.0);
}

#[test]
fn what_it_hears_depends_on_the_place_and_not_on_the_way_there() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let place = |step: u32| {
        at(
            &eno.site,
            200.0,
            [52_000.0 + 40.0 * f64::from(step), 0.0, 620.0],
        )
    };
    let mut flown = NavReceiver::default();
    let mut levels = Vec::new();
    for step in 0..40 {
        flown
            .course(eno, &place(step), scene(&CALM, &land))
            .unwrap();
        let there = place(step);
        let along = flown.course(eno, &there, scene(&CALM, &land)).unwrap();
        let fresh = NavReceiver::default()
            .course(eno, &there, scene(&CALM, &land))
            .unwrap();
        assert_eq!(along, fresh);
        levels.push(fresh.unwrap().level_dbm);
    }
    assert!(levels.first() > levels.last());
}

#[test]
fn a_set_carried_off_the_earth_or_into_it_keeps_working() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    for up_m in [4.0e5, 3.6e7, 1.5e9, -6.3e6] {
        let far = at(&eno.site, 270.0, [30_000.0, 0.0, up_m]);
        let mut set = NavReceiver::default();
        set.listen(eno.khz, &far, scene(&CALM, &land)).unwrap();
        let ranged = set.range(eno.khz, &far, scene(&CALM, &land)).unwrap();
        assert!(ranged.is_none(), "{up_m} m: {ranged:?}");
        for localizer in [true, false] {
            set.seek(localizer, &far, scene(&CALM, &land)).unwrap();
        }
    }
}

#[test]
fn in_band_interference_flags_vor_and_dme() {
    let eno = smyrna();
    let land = plain(eno.site.elevation_m);
    let place = at(&eno.site, 0.0, [10_000.0, 0.0, 940.0]);
    let emitter = |center_hz: f64, width_hz: f64, radiated_dbm: f64| {
        [sim_rf::Emitter {
            antenna: Antenna::Mast {
                foot: eno.site.position,
                height_m: 10.0,
            },
            band: Band {
                center_hz,
                width_hz,
            },
            radiated_dbm,
        }]
    };
    let out = emitter(1.575_42e9, 20.0e6, 60.0);
    let out_scene = RfScene {
        emitters: &out,
        ..scene(&CALM, &land)
    };
    let vor_jam = emitter(f64::from(eno.khz) * 1.0e3, 100.0e3, 60.0);
    let vor_scene = RfScene {
        emitters: &vor_jam,
        ..scene(&CALM, &land)
    };
    let dme_jam = emitter(beacon::reply_hz(eno.khz), 2.0e6, 70.0);
    let dme_scene = RfScene {
        emitters: &dme_jam,
        ..scene(&CALM, &land)
    };
    let mut rx = NavReceiver::default();
    assert!(rx.listen(eno.khz, &place, out_scene).unwrap().is_some());
    assert_eq!(rx.listen(eno.khz, &place, vor_scene).unwrap(), None);
    assert!(rx.range(eno.khz, &place, out_scene).unwrap().is_some());
    assert_eq!(rx.range(eno.khz, &place, dme_scene).unwrap(), None);
}

#[test]
fn in_band_interference_flags_localizer() {
    let (station, _) = newark();
    let loc_land = plain(station.site.elevation_m);
    let final_pos = on_final(9_000.0, 0.0, 3.0);
    let loc_jam = [sim_rf::Emitter {
        antenna: Antenna::Mast {
            foot: station.site.position,
            height_m: 10.0,
        },
        band: Band {
            center_hz: f64::from(station.khz) * 1.0e3,
            width_hz: 100.0e3,
        },
        radiated_dbm: 60.0,
    }];
    let loc_scene = RfScene {
        emitters: &loc_jam,
        ..scene(&CALM, &loc_land)
    };
    assert_eq!(
        NavReceiver::default()
            .listen(station.khz, &final_pos, loc_scene)
            .unwrap(),
        None
    );
}
