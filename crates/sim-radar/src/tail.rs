//! The tail Doppler radar: two beams that corkscrew through the storm.
//!
//! The antenna turns about the fuselage, so the aircraft's own flight carries
//! its sweeps through the weather. One beam looks forward of the plane across
//! the fuselage and the next sweep's looks aft; each patch of rain is seen
//! from two directions a few minutes apart, and the two speeds together give
//! the wind.

use core::f64::consts::TAU;
use std::sync::Arc;

use glam::DVec3;
use sim_geo::Geodetic;
use sim_rf::{GateNoise, RfScene, detection_ratio, to_db};
use sim_spacetime::SimInstant;

use crate::{RadarError, RadarPlatform};

mod clearance;
mod estimate;
mod pencil;
mod spec;
#[cfg(test)]
mod tests;
mod unfold;
mod wind;

pub use spec::TailSpec;
pub use wind::{WindEstimate, WindSheet};

use clearance::Clearance;
use estimate::Bursts;
use pencil::{Aim, GateEcho, aim_in_body, trace};
use unfold::Unwrapping;
use wind::{Look, WindLog, looks_along};

/// Keeps the speed errors apart from the power's.
const SPEED_NOISE_SALT: u64 = 0x5645_4c4f;
/// Gates to either side in an earlier sweep that may stand in for one.
const EARLIER_REACH: usize = 4;

/// Which way a beam leans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailBeam {
    /// Ahead of the plane across the fuselage.
    Fore,
    /// Behind it.
    Aft,
}

impl TailBeam {
    const fn of_sweep(sweep: u128) -> Self {
        if sweep.is_multiple_of(2) {
            Self::Fore
        } else {
            Self::Aft
        }
    }
}

/// What the aircraft's own instruments tell the radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnMotion {
    /// Velocity over the ground, north-east-down, m/s. The set takes it out of
    /// every speed it reads.
    pub velocity_ned_m_s: DVec3,
    /// Wind at the aircraft, north-east-down, m/s. The speeds along each ray
    /// are unwrapped outward from it.
    pub wind_ned_m_s: DVec3,
}

/// What the receiver made of one gate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TailGate {
    /// Reflectivity inferred from the echo, dBZ, or `None` where nothing stood
    /// clear of the noise. Loss in the rain in front stays in the figure.
    pub dbz: Option<f32>,
    /// Speed away from the aircraft over the ground, m/s, as it comes out of
    /// the receiver: wrapped into the span the pulse rate can tell apart.
    pub wrapped_m_s: Option<f32>,
    /// The same speed unwrapped, or `None` where the wrap could not be told or
    /// the beam passes too close to the ground.
    pub speed_m_s: Option<f32>,
}

/// One ray of a sweep.
#[derive(Debug, Clone, PartialEq)]
pub struct TailRay {
    /// The beam it was sent through.
    pub beam: TailBeam,
    /// When it was sent.
    pub at: SimInstant,
    /// Where the antenna was.
    pub origin: Geodetic,
    /// Unit vector down the ray, north-east-down.
    pub direction_ned: DVec3,
    /// Length of one gate, metres.
    pub gate_m: f64,
    /// The gates from the antenna out, ending where nothing more can echo.
    pub gates: Vec<TailGate>,
    looks: Vec<Look>,
}

impl TailRay {
    /// The gate at slant range `range_m`.
    #[must_use]
    pub fn gate_at(&self, range_m: f64) -> Option<&TailGate> {
        if range_m.is_nan() || range_m < 0.0 {
            return None;
        }
        self.gates.get((range_m / self.gate_m) as usize)
    }

    /// Unwrapped speed at or next to `gate`.
    fn speed_near(&self, gate: usize) -> Option<f64> {
        let speed = |at: usize| self.gates.get(at)?.speed_m_s.map(f64::from);
        (0..=EARLIER_REACH)
            .find_map(|off| speed(gate + off).or_else(|| speed(gate.checked_sub(off)?)))
    }
}

/// A tail Doppler radar. A clone is a snapshot of it, and shares the rays and
/// winds gathered so far, so a host can keep many.
#[derive(Debug, Clone, PartialEq)]
pub struct TailRadar {
    spec: TailSpec,
    seed: u64,
    transmitting: bool,
    /// The newest ray in each direction, fore beam first.
    rays: Vec<Option<Arc<TailRay>>>,
    newest: Option<u128>,
    log: WindLog,
}

impl TailRadar {
    /// A set that has not swept yet. `seed` fixes its receiver noise.
    pub fn new(spec: TailSpec, seed: u64) -> Result<Self, RadarError> {
        spec.validate()?;
        Ok(Self {
            spec,
            seed,
            transmitting: true,
            rays: vec![None; 2 * spec.rays_per_sweep as usize],
            newest: None,
            log: WindLog::default(),
        })
    }

    /// What the set is built like.
    #[must_use]
    pub const fn spec(&self) -> &TailSpec {
        &self.spec
    }

    /// Whether the set transmits.
    #[must_use]
    pub const fn transmitting(&self) -> bool {
        self.transmitting
    }

    /// Switches the transmitter. Off clears the picture and the winds.
    pub fn set_transmitting(&mut self, on: bool) {
        if self.transmitting && !on {
            self.clear();
        }
        self.transmitting = on;
    }

    fn clear(&mut self) {
        self.rays.fill(None);
        self.newest = None;
        self.log = WindLog::default();
    }

    /// The newest ray of `beam` that points nearest to `rotation_deg`,
    /// clockwise from the top of the fuselage looking forward.
    #[must_use]
    pub fn ray_toward(&self, beam: TailBeam, rotation_deg: f64) -> Option<&TailRay> {
        if !rotation_deg.is_finite() {
            return None;
        }
        let count = self.spec.rays_per_sweep.max(1);
        let turn = (rotation_deg / 360.0).rem_euclid(1.0);
        let place = ((turn * f64::from(count)) as u32).min(count - 1) as usize;
        self.rays.get(self.slot(beam, place))?.as_deref()
    }

    /// The rays gathered last, in both beams.
    pub fn rays(&self) -> impl Iterator<Item = &TailRay> {
        self.rays.iter().filter_map(Option::as_deref)
    }

    /// The ray painted last: where the antenna points.
    #[must_use]
    pub fn newest_ray(&self) -> Option<&TailRay> {
        let (sweep, place) = self.place_of(self.newest?);
        self.rays
            .get(self.slot(TailBeam::of_sweep(sweep), place))?
            .as_deref()
    }

    /// The winds worked out where both beams have looked, oldest first.
    pub fn winds(&self) -> impl Iterator<Item = &WindSheet> {
        self.log.sheets()
    }

    fn slot(&self, beam: TailBeam, place: usize) -> usize {
        match beam {
            TailBeam::Fore => place,
            TailBeam::Aft => place + self.spec.rays_per_sweep as usize,
        }
    }

    /// The sweep ray `number` belongs to and its place in it.
    fn place_of(&self, number: u128) -> (u128, usize) {
        let count = u128::from(self.spec.rays_per_sweep.max(1));
        (number / count, (number % count) as usize)
    }

    /// Paints every ray the antenna swept up to `platform.at`, and returns how
    /// many. The antenna's place follows from the clock alone.
    ///
    /// A gap longer than a sweep of each beam repaints those two. A clock that
    /// ran backwards starts the set afresh; restore a clone to rewind exactly.
    /// On an error the set keeps what was painted before it.
    pub fn advance(
        &mut self,
        platform: &RadarPlatform,
        own: &OwnMotion,
        scene: RfScene<'_>,
    ) -> Result<u32, RadarError> {
        if !self.transmitting {
            return Ok(0);
        }
        platform.require_finite()?;
        let period = self.spec.ray_period().ticks_u128().max(1);
        let due = platform.at.ticks_u128() / period;
        if self.newest.is_some_and(|newest| newest > due) {
            self.clear();
        }
        let both = 2 * u128::from(self.spec.rays_per_sweep);
        let first = self.newest.map_or(due, |newest| {
            newest.saturating_add(1).max((due + 1).saturating_sub(both))
        });
        let mut painted = 0u32;
        for number in first..=due {
            let at = SimInstant::from_ticks_u128(number.saturating_mul(period));
            let ray = self.paint(number, at, platform, own, scene)?;
            let (sweep, place) = self.place_of(number);
            let slot = self.slot(ray.beam, place);
            if let Some(kept) = self.rays.get_mut(slot) {
                *kept = Some(Arc::new(ray));
            }
            self.newest = Some(number);
            if place + 1 == self.spec.rays_per_sweep as usize {
                self.close_sweep(sweep, at);
            }
            painted = painted.wrapping_add(1);
        }
        Ok(painted)
    }

    /// Works the finished `sweep` into the winds.
    fn close_sweep(&mut self, sweep: u128, at: SimInstant) {
        let beam = TailBeam::of_sweep(sweep);
        let from = self.slot(beam, 0);
        let count = self.spec.rays_per_sweep as usize;
        let began = at
            .ticks_u128()
            .saturating_sub(self.spec.sweep_period.ticks_u128());
        let looks = self
            .rays
            .iter()
            .skip(from)
            .take(count)
            .filter_map(Option::as_deref)
            .filter(|ray| ray.at.ticks_u128() > began)
            .flat_map(|ray| ray.looks.iter().copied())
            .collect();
        self.log.add_sweep(beam, at, looks);
    }

    fn paint(
        &self,
        number: u128,
        at: SimInstant,
        platform: &RadarPlatform,
        own: &OwnMotion,
        scene: RfScene<'_>,
    ) -> Result<TailRay, RadarError> {
        let (sweep, place) = self.place_of(number);
        let beam = TailBeam::of_sweep(sweep);
        let lean = match beam {
            TailBeam::Fore => self.spec.tilt_deg,
            TailBeam::Aft => -self.spec.tilt_deg,
        };
        let turn = (place as f64 + 0.5) / f64::from(self.spec.rays_per_sweep.max(1));
        let (axis, along) = aim_in_body(turn * TAU, lean.to_radians());
        let ago_s = platform.at.duration_since(at).as_seconds();
        let aim = Aim {
            antenna: platform.position_before(ago_s),
            velocity_ned_m_s: platform.velocity_ned_m_s,
            axis: platform.ned(axis),
            along: platform.ned(along),
        };
        let scene = RfScene {
            utc: scene.utc.advanced_by(-ago_s),
            ..scene
        };
        let echoes = trace(&self.spec, scene, &aim)?;
        let kept = |place: usize| self.rays.get(self.slot(beam, place))?.as_deref();
        let beside = place.checked_sub(1).and_then(kept);
        let clearance = Clearance::of_ray(&self.spec, &aim, scene)?;
        let gates = self.receive(
            number,
            &echoes,
            &aim,
            own,
            &clearance,
            [kept(place), beside],
        );
        let looks = looks_along(&self.spec, &aim, &clearance, &gates);
        Ok(TailRay {
            beam,
            at,
            origin: aim.antenna,
            direction_ned: aim.axis,
            gate_m: self.spec.gate_m,
            gates,
            looks,
        })
    }

    /// What the receiver and its processor make of `echoes`.
    fn receive(
        &self,
        number: u128,
        echoes: &[GateEcho],
        aim: &Aim,
        own: &OwnMotion,
        clearance: &Clearance,
        others: [Option<&TailRay>; 2],
    ) -> Vec<TailGate> {
        let set = &self.spec.set;
        let floor_w = set.noise_power_w();
        let bursts = Bursts {
            pulses: self.spec.pulses_per_ray(),
            cells: (self.spec.gate_m / (0.5 * set.pulse_span_m())).max(1.0),
            nyquist_m_s: set.nyquist_m_s(),
        };
        let bar = detection_ratio(bursts.looks(0.0, 0.0));
        let power_noise = GateNoise::of_radial(self.seed, number);
        let speed_noise = GateNoise::of_radial(self.seed ^ SPEED_NOISE_SALT, number);
        let closing = aim.velocity_ned_m_s.dot(aim.axis);
        let known = own.velocity_ned_m_s.dot(aim.axis);
        let mut wrapped = Vec::with_capacity(echoes.len());
        let mut gates = Vec::with_capacity(echoes.len());
        for (echo, gate) in echoes.iter().zip(0u32..) {
            let beam_w = echo.precipitation_w + echo.surface_w;
            let all_w = beam_w + echo.sidelobe_w;
            let looks = bursts.looks(all_w / floor_w, echo.spread_m_s);
            let received_w = (all_w + floor_w) * power_noise.speckle(gate, looks);
            if received_w < floor_w * bar {
                gates.push(TailGate::default());
                wrapped.push(None);
                continue;
            }
            let range_m = (f64::from(gate) + 0.5) * self.spec.gate_m;
            let z = (received_w - floor_w) * range_m * range_m / set.weather_constant_w_m2();
            let clear = beam_w / (echo.sidelobe_w + floor_w);
            let raw = echo.speed_m_s - closing;
            let read = bursts
                .read_speed(raw, clear, echo.spread_m_s, speed_noise, gate)
                .map(|raw| estimate::folded(raw + known, bursts.nyquist_m_s));
            gates.push(TailGate {
                dbz: Some(to_db(z) as f32),
                wrapped_m_s: read.map(|speed| speed as f32),
                speed_m_s: None,
            });
            // Ground stands still. Unwrapped along with rain it would pull the
            // rain's speeds off by whole wraps.
            wrapped.push(read.filter(|_| clearance.over_ground(range_m)));
        }
        let unwrapping = Unwrapping {
            nyquist_m_s: bursts.nyquist_m_s,
            gate_m: self.spec.gate_m,
            at_antenna_m_s: own.wind_ned_m_s.dot(aim.axis),
        };
        let speeds = unwrapping.unwrap(&wrapped, |gate| others.map(|ray| ray?.speed_near(gate)));
        for (gate, speed) in gates.iter_mut().zip(speeds) {
            gate.speed_m_s = speed.map(|speed| speed as f32);
        }
        gates
    }
}
