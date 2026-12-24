//! Every drawing bakes, and every hand lies on the mark of its reading.

use super::*;
use crate::analog::mechanics::Gauge;
use crate::analog::{Input, Link, Pose, law, profile};
use crate::{Face, FaceTable};
use sim_core::analog::{Airframe, Panel};

fn shown(drive: Drive, airframe: Airframe) -> Option<Pose> {
    let panel = Panel {
        airframe,
        ..Panel::default()
    };
    Link::new(drive, Input::None, 0.05).pose(&panel)
}

fn turned(drive: Drive, airframe: Airframe) -> f32 {
    shown(drive, airframe).unwrap().rotation_rad.to_degrees()
}

#[test]
fn every_drawing_is_a_valid_scene_and_every_print_bakes() {
    let faces = [Face::Reference, Face::Reference];
    for instrument in &INSTRUMENTS {
        let input = if instrument.id == "situation-display" {
            Input::Nav1
        } else {
            Input::None
        };
        let plates = profile(instrument.id, input).unwrap();
        assert_eq!(plates.len(), instrument.sheets.len());
        let printed = plates.iter().filter(|p| p.surface == Surface::Face);
        assert_eq!(printed.count(), 1, "{}", instrument.id);
        for plate in plates {
            assert!(!plate.scene().is_empty(), "{}", instrument.id);
            assert_eq!(plate.lit, instrument.lit);
            if plate.surface != Surface::Relief {
                plate.bake(&FaceTable::new(&faces)).unwrap();
            }
        }
    }
}

#[test]
fn a_radar_altimeter_reads_to_5000_feet_and_then_shows_its_off_label() {
    let at = |ft: f32| Airframe {
        radar_height_m: Some(ft * 0.3048),
        ..Airframe::default()
    };
    for (ft, deg) in [(0., 0.), (150., 60.5), (1_000., 258.), (4_999., 325.)] {
        assert!(
            (turned(Drive::Gauge(Gauge::RadarHeight), at(ft)) - deg).abs() < 0.1,
            "{ft} ft"
        );
        assert!(shown(Drive::Gauge(Gauge::RadarShutter), at(ft)).is_some());
    }
    for silent in [at(5_100.), Airframe::default()] {
        assert!(shown(Drive::Gauge(Gauge::RadarHeight), silent).is_none());
        assert!(shown(Drive::Gauge(Gauge::RadarShutter), silent).is_none());
    }
}

#[test]
fn flap_detents_stand_on_their_blocks_and_attack_rises_towards_the_red() {
    let flap = |deg: f32| {
        let set = Airframe {
            flap_deg: Some(deg),
            ..Airframe::default()
        };
        turned(Drive::Gauge(Gauge::Flaps), set)
    };
    for (deg, percent) in [(0., 0.), (10., 39.), (18., 78.), (40., 100.)] {
        assert!((flap(deg) - law::FLAP_PERCENT.at(percent)).abs() < 1e-3);
    }
    let attack = |deg: f32| {
        let met = Airframe {
            incidence_rad: Some(deg.to_radians()),
            ..Airframe::default()
        };
        turned(Drive::Gauge(Gauge::Incidence), met)
    };
    assert!(attack(4.) > attack(12.) && attack(12.) > attack(17.));
    assert!((attack(20.) - 17.1).abs() < 0.2);
}

#[test]
fn one_gear_window_shows_at_a_time() {
    for (extension, expected) in [
        (0., Drive::Gauge(Gauge::GearUp)),
        (0.5, Drive::Gauge(Gauge::GearMoving)),
        (1., Drive::Gauge(Gauge::GearDown)),
    ] {
        let set = Airframe {
            gear_extension: Some(extension),
            ..Airframe::default()
        };
        for drive in [
            Drive::Gauge(Gauge::GearUp),
            Drive::Gauge(Gauge::GearMoving),
            Drive::Gauge(Gauge::GearDown),
        ] {
            assert_eq!(shown(drive, set).is_some(), drive == expected);
        }
    }
}
