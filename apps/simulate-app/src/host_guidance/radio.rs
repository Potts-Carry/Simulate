//! The radio stack of the panel: two navigation receivers, a direction finder, a transponder,
//! and a distance measuring set and marker lamps that need no tuning. Each receiver keeps its
//! own frequency and OBS. None of them changes the GPS leg or commands the autopilot.

use sim_core::analog::{DirectionFinder, Distance, MarkerLamps, Panel, Receiver, Sense, Tuning};
use sim_geo::geodetic_to_ecef;
use sim_indicate::ReceiverNavGuidance;
use sim_indicate::analog::bearing_pointer;
use sim_navaids::{
    Field, GLIDE_FULL_SCALE_DDM, LOCALIZER_FULL_SCALE_DDM, Listener, NavReceiver, NavaidError,
    Reception, direction, lamps, seek_ndb,
};
use sim_rf::RfScene;
use sim_scenery::LandingRunwayGeometry;
use sim_spacetime::SimInstant;

use super::{StandInPilotageHost, runway_nav};
use crate::error::AppSimError;

#[cfg(test)]
mod tests;
mod transponder;

/// Channels a coarse step of the tuning knob spans.
const COARSE_STEPS: i16 = 20;
/// Kilohertz the direction finder tunes: the range of a KR 87.
const ADF_KHZ: core::ops::RangeInclusive<i32> = 200..=1_799;

/// A knob or key action directed to the active receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Switch the controls from NAV1 to NAV2, on to the ADF and the transponder, and back.
    Select,
    /// Step by a signed number of 50 kHz channels, or 1 kHz on the ADF, where a coarse step
    /// is 10 kHz. On the transponder a coarse step turns the first digit of the code and a
    /// fine one the second.
    Tune(i16),
    /// Step the OBS in degrees. On the transponder a step of 10 turns the third digit and a
    /// step of 1 the fourth.
    Course(i16),
    /// Tune the nearest received VOR once and select its inbound course. On the ADF, tune
    /// the strongest beacon. On the transponder, select the code for visual flight.
    Vor,
    /// Tune the nearest received front-course localizer once. On the transponder, turn the
    /// function switch on.
    Loc,
    /// Center on the present inbound course. On the transponder, press the ident button.
    Direct,
    /// Explicitly follow the simulated landing runway.
    Training,
}

/// What the antennas of the aircraft are in: the receivers learn no more than this lets
/// them hear.
#[derive(Clone, Copy)]
pub(crate) struct Ether<'a> {
    pub(crate) listener: Listener,
    pub(crate) scene: RfScene<'a>,
    /// Pressure altitude that the encoder aboard senses, metres.
    pub(crate) pressure_altitude_m: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Channel {
    tuning: Tuning,
    course: i16,
    seek: Option<bool>,
    direct: bool,
    set: NavReceiver,
}

impl Channel {
    fn new(localizer: bool) -> Self {
        Self {
            tuning: Tuning::Vhf(if localizer { 110_100 } else { 113_000 }),
            course: 0,
            seek: Some(localizer),
            direct: true,
            set: NavReceiver::default(),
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

    fn read(
        &mut self,
        ether: Ether<'_>,
        training: Option<Receiver>,
        selected: bool,
    ) -> Result<Receiver, NavaidError> {
        if let Some(localizer) = self.seek.take() {
            if let Some(heard) = self.set.seek(localizer, &ether.listener, ether.scene)? {
                self.tuning = Tuning::Vhf(heard.khz);
            } else {
                // The search is a momentary control. Don't disturb a working
                // receiver or the pilot's OBS on a miss.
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
            Tuning::Vhf(khz) => {
                if let Some(signal) = self.set.listen(khz, &ether.listener, ether.scene)? {
                    if self.direct {
                        self.sync(signal.field.inbound_deg());
                    }
                    self.detect(&mut output, signal);
                }
            }
            Tuning::Off => {}
        }
        // The runway's direction from the local north turns as the aircraft flies, by half a
        // circle across a pole. The training approach follows it until the pilot turns the OBS.
        self.direct &= self.tuning == Tuning::Runway;
        output.selected = selected;
        output.course_rad = f32::from(self.course).to_radians();
        Ok(output)
    }

    /// What the distance measuring set finds on this receiver's channel.
    fn distance(&mut self, ether: Ether<'_>) -> Result<Option<Distance>, NavaidError> {
        let Tuning::Vhf(khz) = self.tuning else {
            return Ok(None);
        };
        let found = self.set.range(khz, &ether.listener, ether.scene)?;
        Ok(found.map(|dme| Distance {
            slant_m: dme.slant_m as f32,
            closing_m_s: dme.closing_m_s as f32,
        }))
    }

    fn sync(&mut self, course_deg: f64) {
        self.course = (course_deg.round() as i16).rem_euclid(360);
    }

    fn detect(&self, receiver: &mut Receiver, signal: Reception) {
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
            Field::Localizer { ddm, glide_ddm, .. } => {
                // The OBS rotates an HSI's course pointer only. It never
                // redefines a localizer's beam or reverses the KI 209 bar.
                receiver.sense = Sense::Localizer;
                receiver.right = Some((ddm / LOCALIZER_FULL_SCALE_DDM) as f32);
                receiver.up = glide_ddm.map(|ddm| (ddm / GLIDE_FULL_SCALE_DDM) as f32);
            }
        }
    }
}

/// The automatic direction finder's tuning.
#[derive(Debug, Clone, PartialEq)]
struct Finder {
    khz: u32,
    seek: bool,
    /// The bearing pointer when it last had a bearing to follow.
    pointer: Option<(SimInstant, f32)>,
}

impl Finder {
    fn command(&mut self, command: Command) {
        match command {
            Command::Tune(steps) => {
                let steps = if steps.abs() < COARSE_STEPS {
                    steps
                } else {
                    steps / 2
                };
                let span = ADF_KHZ.end() - ADF_KHZ.start() + 1;
                let offset = self.khz as i32 - ADF_KHZ.start() + i32::from(steps);
                self.khz = (ADF_KHZ.start() + offset.rem_euclid(span)) as u32;
                self.seek = false;
            }
            Command::Vor => self.seek = true,
            _ => {}
        }
    }

    fn read(&mut self, listener: &Listener, selected: bool) -> DirectionFinder {
        if std::mem::take(&mut self.seek) {
            self.khz = seek_ndb(listener).unwrap_or(self.khz);
        }
        let heard = direction(self.khz, listener);
        let was = self.pointer.filter(|(then, _)| *then <= listener.at);
        let dt_s = was.map_or(0.0, |(then, _)| {
            listener.at.duration_since(then).as_seconds()
        });
        let bearing_rad = bearing_pointer(
            heard.map(|adf| adf.relative_bearing_rad as f32),
            was.map(|(_, at)| at),
            dt_s,
        );
        self.pointer = bearing_rad.map(|at| (listener.at, at));
        DirectionFinder {
            khz: self.khz,
            selected,
            ident: heard.map(|adf| adf.ident).unwrap_or_default(),
            bearing_rad,
        }
    }
}

/// The set that the tuning controls act on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Active {
    #[default]
    First,
    Second,
    Finder,
    Transponder,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stack {
    channels: [Channel; 2],
    finder: Finder,
    transponder: transponder::Head,
    active: Active,
}

impl Default for Stack {
    fn default() -> Self {
        Self {
            channels: [Channel::new(true), Channel::new(false)],
            finder: Finder {
                khz: 344,
                seek: true,
                pointer: None,
            },
            transponder: transponder::Head::default(),
            active: Active::default(),
        }
    }
}

impl Stack {
    fn command(&mut self, command: Command) {
        let [first, second] = &mut self.channels;
        if command == Command::Select {
            self.active = match self.active {
                Active::First => Active::Second,
                Active::Second => Active::Finder,
                Active::Finder => Active::Transponder,
                Active::Transponder => Active::First,
            };
            return;
        }
        match self.active {
            Active::First => first.command(command),
            Active::Second => second.command(command),
            Active::Finder => self.finder.command(command),
            Active::Transponder => self.transponder.command(command),
        }
    }

    /// Reads every set into `panel`. The distance measuring set follows NAV1, as a KN 64 does
    /// with its switch at RMT.
    fn read(
        &mut self,
        panel: &mut Panel,
        ether: Ether<'_>,
        training: Option<Receiver>,
    ) -> Result<(), AppSimError> {
        let active = self.active;
        let [first, second] = &mut self.channels;
        panel.receivers = [
            first.read(ether, training, active == Active::First)?,
            second.read(ether, training, active == Active::Second)?,
        ];
        panel.dme = first.distance(ether)?;
        panel.adf = self.finder.read(&ether.listener, active == Active::Finder);
        let lit = lamps(&ether.listener);
        panel.markers = MarkerLamps {
            outer: lit.outer,
            middle: lit.middle,
            inner: lit.inner,
        };
        panel.transponder = self
            .transponder
            .read(&ether, active == Active::Transponder)?;
        Ok(())
    }
}

impl StandInPilotageHost {
    /// Send one command to the physical radio stack.
    pub(crate) fn radio_command(&mut self, command: Command) {
        self.radios.command(command);
    }

    /// Reads the radios aboard. The bug and the training approach use the panel's magnetic
    /// model; real radials and beams use the stations' own north references.
    pub(crate) fn sample_radios(
        &mut self,
        panel: &mut Panel,
        ether: Ether<'_>,
        runway: Option<&LandingRunwayGeometry>,
    ) -> Result<(), AppSimError> {
        let geo = ether.listener.position;
        let variation = panel.variation_rad.unwrap_or_default();
        let training = self
            .radios
            .channels
            .iter()
            .any(|c| c.tuning == Tuning::Runway)
            .then(|| {
                let runway = runway?;
                let mut head =
                    runway_nav(runway).training_head(geodetic_to_ecef(&geo), variation)?;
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
        self.nav1 = None;
        self.radios.read(panel, ether, training)?;
        let [receiver, _] = panel.receivers;
        self.nav1 = Some(ReceiverNavGuidance {
            receiver,
            distance: panel.dme,
            magnetic: panel.variation_rad.is_some(),
        });
        panel.bug_rad = self
            .dials
            .heading_bug_deg
            .map(f64::to_radians)
            .or_else(|| runway.map(|r| super::local_runway_course_rad(&geo, r)))
            .map(|h| h as f32 - variation);
        Ok(())
    }
}
