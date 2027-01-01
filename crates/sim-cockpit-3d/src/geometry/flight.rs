//! What the flight controls move and controls of the cockpit are mounted on: a column, the
//! wheel on it, a stick.

use std::collections::BTreeSet;

use glam::DMat4;
use sim_aircraft_systems::Place;
use sim_core::CockpitControls;

use super::travel::{MotionAxis, TravelMap, parse_motion_axis, range_travel};
use crate::error::Cockpit3dError;
use crate::pose::motion_matrix;
use crate::schema::{CarrierSpec, ControlSpec};

/// A flight control that a joint follows, from -1 to 1 with 0 at neutral.
#[derive(Debug, Clone, Copy)]
enum Channel {
    /// The column, positive aft.
    Pitch,
    /// The wheel, positive to the right.
    Roll,
}

impl Channel {
    fn named(name: &str) -> Option<Self> {
        match name {
            "pitch" => Some(Self::Pitch),
            "roll" => Some(Self::Roll),
            _ => None,
        }
    }

    fn value(self, controls: &CockpitControls) -> f64 {
        match self {
            Self::Pitch => controls.pitch_norm,
            Self::Roll => controls.roll_norm,
        }
    }
}

#[derive(Debug, Clone)]
struct Joint {
    channel: Channel,
    axis: MotionAxis,
    travel: TravelMap,
}

/// A part that the flight controls move, as the manifest's `carriers` give it.
#[derive(Debug, Clone)]
pub(crate) struct FlightCarrier {
    id: String,
    joints: Vec<Joint>,
}

impl FlightCarrier {
    /// Where the part has gone from its place at neutral.
    pub(crate) fn transform(&self, controls: &CockpitControls) -> DMat4 {
        self.joints.iter().fold(DMat4::IDENTITY, |outer, joint| {
            let travel = joint.travel.eval(Place::At(joint.channel.value(controls)));
            outer * motion_matrix(joint.axis, travel)
        })
    }
}

/// Compiles the `carriers` of a manifest. None may be called as another or as a control.
pub(super) fn compile(
    specs: &[CarrierSpec],
    controls: &[ControlSpec],
) -> Result<Vec<FlightCarrier>, Cockpit3dError> {
    let mut names: BTreeSet<&str> = controls.iter().map(|spec| spec.id.as_str()).collect();
    let mut carriers = Vec::with_capacity(specs.len());
    for spec in specs {
        if !names.insert(spec.id.as_str()) {
            return Err(Cockpit3dError::DuplicateControl(spec.id.clone()));
        }
        let mut joints = Vec::with_capacity(spec.joints.len());
        for joint in &spec.joints {
            let channel =
                Channel::named(&joint.channel).ok_or_else(|| Cockpit3dError::UnknownChannel {
                    carrier: spec.id.clone(),
                    channel: joint.channel.clone(),
                })?;
            joints.push(Joint {
                channel,
                axis: parse_motion_axis(&spec.id, &joint.motion)?,
                travel: range_travel(&spec.id, &joint.motion, [-1.0, 0.0, 1.0])?.ok_or_else(
                    || Cockpit3dError::MissingTravel {
                        control: spec.id.clone(),
                        expected: "least/most".to_owned(),
                    },
                )?,
            });
        }
        carriers.push(FlightCarrier {
            id: spec.id.clone(),
            joints,
        });
    }
    Ok(carriers)
}

/// The place among `carriers` of the one called `name`.
pub(super) fn find(carriers: &[FlightCarrier], name: &str) -> Option<usize> {
    carriers.iter().position(|carrier| carrier.id == name)
}
