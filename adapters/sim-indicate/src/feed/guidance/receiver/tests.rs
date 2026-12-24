use indicate_instrument_state::SignalStatus;

use super::*;
use crate::feed::guidance::tests::{on_approach, panel_with};
use crate::{HostNavGuidance, PilotSelections};

fn shown(receiver: Receiver, distance: Option<Distance>) -> Stamped<NavData> {
    receiver_nav(&ReceiverNavGuidance {
        receiver,
        distance,
        magnetic: true,
    })
}

fn localizer() -> Receiver {
    Receiver {
        tuning: Tuning::Vhf(108_700),
        ident: *b"ILSQ",
        course_rad: 3.82,
        right: Some(0.5),
        up: Some(0.25),
        sense: Sense::Localizer,
        ..Receiver::default()
    }
}

#[test]
fn a_localizer_shows_its_course_path_and_distance() {
    let distance = Distance {
        slant_m: 9_260.0,
        closing_m_s: 60.0,
    };
    let nav = shown(localizer(), Some(distance)).data.expect("nav");
    assert_eq!(nav.source, NavSource::Nav1);
    assert_eq!(nav.facility, NavFacility::Localizer);
    assert_eq!(nav.scale, NavScale::Approach);
    assert_eq!(nav.fromto, NavFromTo::To);
    assert_eq!(nav.course_reference, HeadingReference::Magnetic);
    // The course lies to the right and the path above, half and a quarter of full scale.
    assert!((nav.cdi_dots - 1.0).abs() < 1e-6);
    assert!((nav.vdev_dots.expect("path") + 0.5).abs() < 1e-6);
    assert!((nav.dist_nm.expect("distance") - 5.0).abs() < 1e-3);
    assert_eq!(nav.to_ident.as_str(), "ILSQ");
}

#[test]
fn a_silent_station_takes_the_bar_away_and_leaves_the_course() {
    let silent = Receiver {
        ident: [0; 4],
        right: None,
        up: None,
        sense: Sense::Off,
        ..localizer()
    };
    let guidance = HostNavGuidance::Receiver(ReceiverNavGuidance {
        receiver: silent,
        distance: None,
        magnetic: false,
    });
    let selections = PilotSelections {
        heading_rad: 0.0,
        altitude_m: None,
        baro_setting_hpa: None,
    };
    let panel = panel_with(on_approach(3_000.0, 0.0, 173.0), selections, guidance);
    assert_eq!(panel.nav.status, SignalStatus::Valid);
    assert_eq!(panel.nav.data.fromto, NavFromTo::Off);
    assert_eq!(panel.nav.data.vdev_dots, None);
    assert_eq!(panel.nav.data.dist_nm, None);
    assert_eq!(panel.nav.data.to_ident.as_str(), "");
    assert!((panel.nav.course_rose_rad.value - silent.course_rad).abs() < 1e-5);
}

#[test]
fn a_vor_flags_its_direction_and_nothing_abeam() {
    let vor = |sense| Receiver {
        tuning: Tuning::Vhf(113_300),
        sense,
        up: None,
        ..localizer()
    };
    for (sense, flag) in [
        (Sense::To, NavFromTo::To),
        (Sense::From, NavFromTo::From),
        (Sense::Off, NavFromTo::Off),
    ] {
        let nav = shown(vor(sense), None).data.expect("nav");
        assert_eq!(nav.fromto, flag);
        assert_eq!(nav.facility, NavFacility::Vor);
    }
}

#[test]
fn a_channel_names_its_facility_without_a_signal() {
    for (khz, expected) in [
        (108_100, NavFacility::Localizer),
        (111_950, NavFacility::Localizer),
        (108_200, NavFacility::Vor),
        (112_100, NavFacility::Vor),
    ] {
        let receiver = Receiver {
            tuning: Tuning::Vhf(khz),
            ..Receiver::default()
        };
        assert_eq!(facility(&receiver), Some(expected), "{khz} kHz");
    }
}

#[test]
fn a_receiver_switched_off_drives_nothing() {
    assert_eq!(shown(Receiver::default(), None), Stamped::default());
}
