//! Motion in the plane of the face. A tilted rate gyro also responds to
//! roll during entry into a turn. The slip ball responds to force alone.

use super::Input;
use crate::{AircraftState, GaugeState, Sig};
use serde::Deserialize;
use sim_core::analog::{Panel, Receiver, Sense};

/// Apply the physical gyro and tube response to resolved Indicate samples.
/// A zero time step settles a new aircraft or a time jump immediately.
#[must_use]
pub fn gyros(state: &GaugeState, flight: Option<&AircraftState>, prev: Panel, dt_s: f64) -> Panel {
    let data = &state.data;
    let shown = |s: Sig<f32>| (s.status.shows_value() && s.value.is_finite()).then_some(s.value);
    let attitude_rad = shown(data.roll_rad)
        .zip(shown(data.pitch_rad))
        .map(|(r, p)| [r, p]);
    let roll_rate = flight
        .and_then(|s| s.attitude.data)
        .map(|a| {
            let [p, _, _] = a.rates_rps;
            p
        })
        .filter(|p| p.is_finite());
    let turn = shown(data.yaw_rate_rps).zip(roll_rate).map(|(yaw, roll)| {
        // A 30 degree cant gives tan(30) units of roll response per unit of yaw.
        (yaw + 0.577_350_26 * roll).clamp(-6_f32.to_radians(), 6_f32.to_radians())
    });
    Panel {
        attitude_rad,
        magnetic_rad: shown(data.heading.magnetic_heading_rad()),
        variation_rad: flight
            .and_then(|s| s.variation.data)
            .map(|v| v.east_positive_rad),
        coordinator_rad_s: damp(prev.coordinator_rad_s, turn, dt_s, 0.38),
        lateral_m_s2: damp(prev.lateral_m_s2, shown(data.slip_lat_mps2), dt_s, 0.25),
        ..Panel::default()
    }
}

fn damp(prev: Option<f32>, now: Option<f32>, dt: f64, time: f64) -> Option<f32> {
    match (prev, now) {
        (Some(a), Some(b)) if dt > 0.0 => Some(b + (a - b) * (-dt / time).exp() as f32),
        _ => now,
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(super) enum Drive {
    Fixed,
    Horizon,
    Bank,
    Turn,
    Ball,
    AttitudeFlag,
    TurnFlag,
    Heading,
    Obs,
    Bug,
    Course,
    CourseBar,
    CourseTo,
    CourseFrom,
    Lateral,
    Glide,
    GlideBugs,
    To,
    From,
    NavFlag,
    GlideFlag,
    HeadingFlag,
}

/// A mechanical connection established when a plane is composed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    drive: Drive,
    input: Input,
    radius_um: u32,
}

/// Rotation about the spindle, followed by travel along the rotated axes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Clockwise angle from twelve o'clock in radians.
    pub rotation_rad: f32,
    /// Travel right along the plate, metres.
    pub right_m: f32,
    /// Travel down along the plate, metres.
    pub down_m: f32,
}

impl Link {
    pub(super) fn new(drive: Drive, input: Input, radius: f32) -> Self {
        Self {
            drive,
            input,
            radius_um: (1e6 * radius).round() as u32,
        }
    }

    /// Place this component, hiding an invalid pointer or a retracted flag.
    #[must_use]
    pub fn pose(self, panel: &Panel) -> Option<Pose> {
        let [one, two] = panel.receivers;
        let radio = match self.input {
            Input::Nav1 => one,
            Input::Nav2 => two,
            Input::None => Receiver::default(),
        };
        let [turn, right, down] = self.drive.position(panel, radio)?;
        let radius = self.radius_um as f32 * 1e-6;
        Some(Pose {
            rotation_rad: turn,
            right_m: radius * right,
            down_m: radius * down,
        })
    }
}

impl Drive {
    fn position(self, panel: &Panel, radio: Receiver) -> Option<[f32; 3]> {
        let fixed = [0.; 3];
        let angle = |a| [a, 0., 0.];
        let heading = panel.magnetic_rad.unwrap_or_default();
        let course = radio.course_rad - heading;
        let valid = radio.right.is_some();
        // The KI 208A/209A and KI 525A show TO on a usable front
        // course. This is a flag position, independent of the OBS.
        let show_to = valid && matches!(radio.sense, Sense::To | Sense::Localizer);
        let deviation = |v: f32| v.clamp(-1., 1.);
        match self {
            Self::Fixed => Some(fixed),
            Self::Horizon => {
                let [roll, pitch] = panel.attitude_rad.unwrap_or_default();
                Some([-roll, 0., 0.021 * pitch.to_degrees().clamp(-20., 20.)])
            }
            Self::Bank => Some(angle(-panel.attitude_rad?.first().copied()?)),
            Self::Turn => {
                let bank = panel.coordinator_rad_s.unwrap_or_default() * (20. / 3.);
                Some(angle(bank.clamp(-0.62, 0.62)))
            }
            Self::Ball => {
                // Specific force acts opposite apparent gravity. Follow the
                // tube arc, keeping the ball below the level reference.
                let tilt = (-panel.lateral_m_s2? / 9.80665).atan().clamp(-0.32, 0.32);
                Some([0., 1.55 * tilt.sin(), 1.55 * (tilt.cos() - 1.)])
            }
            Self::Heading => Some(angle(-heading)),
            Self::Obs => Some(angle(-radio.course_rad)),
            Self::Bug => Some(angle(panel.bug_rad? - panel.magnetic_rad?)),
            Self::Course => Some(angle(course)),
            Self::CourseBar => Some([course, 0.28 * deviation(radio.right?), 0.]),
            Self::CourseTo => show_to.then_some(angle(course)),
            Self::CourseFrom => (valid && radio.sense == Sense::From).then_some(angle(course)),
            Self::Lateral => Some([0., 0.42 * deviation(radio.right?), 0.]),
            Self::Glide => Some([0., 0., -0.42 * deviation(radio.up?)]),
            Self::GlideBugs => Some([0., 0., -0.30 * deviation(radio.up?)]),
            Self::To => show_to.then_some(fixed),
            Self::From => (valid && radio.sense == Sense::From).then_some(fixed),
            Self::NavFlag => (!valid).then_some(fixed),
            Self::GlideFlag => radio.up.is_none().then_some(fixed),
            Self::HeadingFlag => panel.magnetic_rad.is_none().then_some(fixed),
            Self::AttitudeFlag => panel.attitude_rad.is_none().then_some(fixed),
            Self::TurnFlag => panel.coordinator_rad_s.is_none().then_some(fixed),
        }
    }
}
