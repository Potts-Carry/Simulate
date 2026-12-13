//! Round instrument mounting, failed input and direction conventions.

use super::*;
use sim_core::analog::{Panel, Receiver, Sense};

fn motion(drive: Drive, panel: &Panel) -> Option<Pose> {
    Link::new(drive, Input::Nav1, 0.034).pose(panel)
}

#[test]
fn catalogue_bakes_each_painted_layer() -> Result<(), Box<dyn std::error::Error>> {
    let entry = catalogue().ok_or("plate index")?;
    let faces = [crate::Face::Reference, crate::Face::Reference];
    let alphabet = crate::bake_radio_alphabet(SIDE, &FaceTable::new(&faces), Default::default())?;
    assert_eq!(alphabet.rgba.len(), (SIDE * SIDE * 4) as usize);
    for (id, plates) in &entry.profiles {
        for plate in plates {
            if plate.surface == Surface::Relief {
                continue;
            }
            let pixels = plate
                .bake(&FaceTable::new(&faces))
                .map_err(|error| format!("{id} {:?}: {error}", plate.surface))?;
            assert_eq!(pixels.rgba.len(), (SIDE * SIDE * 4) as usize);
        }
    }
    assert!(profile("vor-ils", Input::None).is_none());
    assert!(profile("turn-coordinator", Input::Nav1).is_none());
    assert!(profile("vor-ils", Input::Nav2).is_some());
    Ok(())
}

#[test]
fn direct_and_course_relative_bars_follow_their_own_frames() -> Result<(), &'static str> {
    let obs = 135_f32.to_radians();
    let radio = Receiver {
        course_rad: obs,
        right: Some(0.5),
        up: Some(0.5),
        sense: Sense::To,
        ..Receiver::default()
    };
    let panel = Panel {
        receivers: [radio, Receiver::default()],
        magnetic_rad: Some(45_f32.to_radians()),
        ..Panel::default()
    };
    let course = motion(Drive::CourseBar, &panel).ok_or("HSI bar")?;
    let cross = motion(Drive::Lateral, &panel).ok_or("CDI")?;
    assert!((course.rotation_rad.to_degrees() - 90.).abs() < 1e-4);
    assert!((course.right_m - 0.14 * 0.034).abs() < 1e-6);
    assert_eq!(cross.rotation_rad, 0.);
    assert!(cross.right_m > 0.);
    assert!(motion(Drive::Glide, &panel).is_some_and(|p| p.down_m < 0.));
    assert!(motion(Drive::GlideBugs, &panel).is_some_and(|p| p.down_m < 0.));
    assert!(motion(Drive::To, &panel).is_some());
    assert!(motion(Drive::From, &panel).is_none());
    assert!(motion(Drive::GlideFlag, &panel).is_none());
    assert!(
        Link::new(Drive::GlideFlag, Input::Nav2, 0.034)
            .pose(&panel)
            .is_some()
    );
    Ok(())
}

#[test]
fn flags_are_independent_and_invalid_bars_withdraw() {
    let mut panel = Panel::default();
    for flag in [
        Drive::NavFlag,
        Drive::GlideFlag,
        Drive::AttitudeFlag,
        Drive::TurnFlag,
        Drive::HeadingFlag,
    ] {
        assert!(motion(flag, &panel).is_some());
    }
    for pointer in [
        Drive::Lateral,
        Drive::CourseBar,
        Drive::Glide,
        Drive::GlideBugs,
        Drive::To,
        Drive::From,
        Drive::Ball,
    ] {
        assert!(motion(pointer, &panel).is_none());
    }
    panel.receivers = [
        Receiver {
            right: Some(0.),
            sense: Sense::Localizer,
            ..Receiver::default()
        },
        Receiver::default(),
    ];
    assert!(motion(Drive::NavFlag, &panel).is_none());
    assert!(motion(Drive::GlideFlag, &panel).is_some());
    assert!(motion(Drive::CourseTo, &panel).is_some());
    assert!(motion(Drive::To, &panel).is_some());
    assert!(motion(Drive::From, &panel).is_none());
    let [first, _] = &mut panel.receivers;
    first.sense = Sense::Off;
    assert!(motion(Drive::To, &panel).is_none());
    assert!(motion(Drive::CourseTo, &panel).is_none());
    assert!(motion(Drive::NavFlag, &panel).is_none());
}

#[test]
fn horizon_tube_and_two_minute_turn_are_independent() {
    let panel = Panel {
        attitude_rad: Some([20_f32.to_radians(), 10_f32.to_radians()]),
        lateral_m_s2: Some(1.),
        coordinator_rad_s: Some(3_f32.to_radians()),
        ..Panel::default()
    };
    assert!(
        motion(Drive::Turn, &panel)
            .is_some_and(|p| (p.rotation_rad.to_degrees() - 20.).abs() < 1e-4)
    );
    assert!(motion(Drive::Ball, &panel).is_some_and(|p| p.right_m < 0. && p.down_m < 0.));
    assert!(motion(Drive::Horizon, &panel).is_some_and(|p| p.rotation_rad < 0. && p.down_m > 0.));
}
