//! The physical NAV receivers. Each one retains its own tuned frequency
//! and OBS. Neither receiver changes the GPS leg or commands the autopilot.

use sim_core::analog::{Panel, Receiver, Sense, Tuning};
use sim_geo::ecef_to_geodetic;
use sim_scenery::{
    LandingRunwayGeometry,
    radio::{Field, Listener, Reception},
};

use super::{StandInPilotageHost, runway_nav};

#[cfg(test)]
mod tests;

/// A knob or key action directed to the active receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Switch the controls between NAV1 and NAV2.
    Select,
    /// Step by a signed number of 50 kHz channels.
    Tune(i16),
    /// Step the OBS in degrees.
    Course(i16),
    /// Tune the nearest received VOR once and select its inbound course.
    Vor,
    /// Tune the nearest received front-course localizer once.
    Loc,
    /// Center on the present inbound course.
    Direct,
    /// Explicitly follow the simulated landing runway.
    Training,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Channel {
    tuning: Tuning,
    course: i16,
    seek: Option<bool>,
    direct: bool,
    locked: Option<[u8; 4]>,
}

impl Channel {
    fn new(localizer: bool) -> Self {
        Self {
            tuning: Tuning::Vhf(if localizer { 110_100 } else { 113_000 }),
            course: 0,
            seek: Some(localizer),
            direct: true,
            locked: None,
        }
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Select => {}
            Command::Course(deg) => {
                self.course = (self.course + deg.rem_euclid(360)).rem_euclid(360);
                self.direct = false;
            }
            Command::Tune(steps) => {
                let khz = if let Tuning::Vhf(f) = self.tuning {
                    f
                } else {
                    108_000
                };
                let offset = (khz as i32 - 108_000 + 50 * i32::from(steps)).rem_euclid(10_000);
                self.tuning = Tuning::Vhf(108_000 + offset as u32);
                self.seek = None;
                self.locked = None;
                self.direct = false;
            }
            Command::Vor | Command::Loc => {
                self.seek = Some(command == Command::Loc);
                self.direct = true;
            }
            Command::Direct => self.direct = true,
            Command::Training => {
                self.tuning = Tuning::Runway;
                self.seek = None;
                self.direct = true;
            }
        }
    }

    fn read(&mut self, listener: Listener, training: Option<Receiver>, selected: bool) -> Receiver {
        if let Some(localizer) = self.seek.take() {
            if let Some(heard) = listener.nearest(localizer) {
                self.tuning = Tuning::Vhf(heard.khz);
                self.locked = localizer.then_some(heard.ident);
            } else {
                // The search is a momentary control. Don't disturb a working
                // receiver, its reciprocal beam or the pilot's OBS on a miss.
                self.direct = false;
            }
        }
        let mut output = Receiver {
            tuning: self.tuning,
            ..Receiver::default()
        };
        match self.tuning {
            Tuning::Runway => {
                if let Some(head) = training {
                    output = head;
                    if self.direct {
                        self.sync(f64::from(head.course_rad).to_degrees());
                    }
                }
            }
            Tuning::Vhf(freq) => {
                if let Some(signal) = listener.receive_locked(freq, self.locked) {
                    if matches!(signal.field, Field::Localizer { .. }) {
                        self.locked = Some(signal.ident);
                    }
                    if self.direct {
                        self.sync(signal.field.inbound_deg());
                    }
                    self.detect(&mut output, signal);
                }
            }
            Tuning::Off => {}
        }
        self.direct = false;
        output.selected = selected;
        output.course_rad = f32::from(self.course).to_radians();
        output
    }

    fn sync(&mut self, course_deg: f64) {
        self.course = (course_deg.round() as i16).rem_euclid(360);
    }

    fn detect(self, receiver: &mut Receiver, signal: Reception) {
        receiver.ident = signal.ident;
        match signal.field {
            Field::Vor { radial_deg } => {
                // Resolve the ambiguity independently of lateral deflection.
                // The reciprocal course reverses the CDI but not the station radial.
                let delta = (radial_deg - f64::from(self.course)).to_radians();
                let across = delta.sin().clamp(-1., 1.).asin().to_degrees();
                receiver.right = Some((-across / 10.) as f32);
                receiver.sense = if delta.cos().abs() < 10_f64.to_radians().sin() {
                    Sense::Off
                } else if delta.cos() > 0. {
                    Sense::From
                } else {
                    Sense::To
                };
            }
            Field::Localizer {
                right_deg, up_deg, ..
            } => {
                // The OBS rotates an HSI's course pointer only. It never
                // redefines a localizer's beam or reverses the KI 209 bar.
                receiver.sense = Sense::Localizer;
                receiver.right = Some((right_deg / 2.5) as f32);
                receiver.up = up_deg.map(|deg| (deg / 0.7) as f32);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stack {
    channels: [Channel; 2],
    second: bool,
}

impl Default for Stack {
    fn default() -> Self {
        Self {
            channels: [Channel::new(true), Channel::new(false)],
            second: false,
        }
    }
}

impl Stack {
    fn command(&mut self, command: Command) {
        let [first, second] = &mut self.channels;
        match command {
            Command::Select => self.second = !self.second,
            _ if self.second => second.command(command),
            _ => first.command(command),
        }
    }

    fn indications(&mut self, listener: Listener, training: Option<Receiver>) -> [Receiver; 2] {
        let [first, second] = &mut self.channels;
        [
            first.read(listener, training, !self.second),
            second.read(listener, training, self.second),
        ]
    }
}

impl StandInPilotageHost {
    /// Send one command to the physical radio stack.
    pub(crate) fn radio_command(&mut self, command: Command) {
        self.radios.command(command);
    }

    /// Sense the two radio fields at the antenna. Use the panel's magnetic
    /// model for the bug and training approach and the stations' own north
    /// references for real radials and beams.
    pub(crate) fn sample_radios(
        &mut self,
        panel: &mut Panel,
        position: glam::DVec3,
        geoid_m: f64,
        runway: Option<&LandingRunwayGeometry>,
    ) {
        let geo = ecef_to_geodetic(position);
        let mut listener = Listener::new(geo, geoid_m);
        if let Some(rwy) = runway {
            listener = listener.approach(rwy.true_bearing_rad.to_degrees());
        }
        let variation = panel.variation_rad.unwrap_or_default();
        let training = self
            .radios
            .channels
            .iter()
            .any(|c| c.tuning == Tuning::Runway)
            .then(|| {
                let runway = runway?;
                let mut head = runway_nav(runway).training_head(position, variation)?;
                for (dst, src) in head
                    .ident
                    .iter_mut()
                    .zip(runway.designator.to_string().bytes())
                {
                    *dst = src;
                }
                Some(head)
            })
            .flatten();
        panel.receivers = self.radios.indications(listener, training);
        panel.bug_rad = self
            .dials
            .heading_bug_deg
            .map(f64::to_radians)
            .or_else(|| runway.map(|r| super::local_runway_course_rad(&geo, r)))
            .map(|h| h as f32 - variation);
    }
}
