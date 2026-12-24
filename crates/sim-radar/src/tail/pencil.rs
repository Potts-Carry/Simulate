//! One ray of a narrow beam: what each gate echoes and how fast it moves.

use core::f64::consts::{LN_2, LN_10, PI, TAU};

use glam::DVec3;
use sim_geo::Geodetic;
use sim_rf::{
    BentEarth, GroundTrack, RainLoss, RfError, RfScene, Scatter, SurfacePatch, fall_speed_m_s,
    from_db, two_way_response,
};

use super::TailSpec;

#[cfg(test)]
mod tests;

/// Nothing precipitates above this height, metres.
const ECHO_CEILING_M: f64 = 20_000.0;
/// No ground stands higher, metres.
const GROUND_CEILING_M: f64 = 9_000.0;
/// Distance along the beam between air samples, metres: a fifth of the finest
/// structure in the simulated storms. The gates between lie on a straight line.
const STATION_M: f64 = 600.0;
/// Nepers of power in one decibel.
const NEPERS_PER_DB: f64 = LN_10 / 10.0;
/// Main-lobe ground echo fainter than this share of its peak is left out.
const FAINT_RESPONSE: f64 = 1.0e-6;
/// Spread of wind speeds along one line in air that dissipates energy at 1
/// m^2/s^3, over a beam whose weight falls off over 1 m: from the
/// inertial-range structure function with Kolmogorov's constant at 2.0.
const EDDY_SPREAD: f64 = 1.37;

/// The echo of one gate at the antenna.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct GateEcho {
    /// Power from rain and ice, watts.
    pub(super) precipitation_w: f64,
    /// Power from ground in the main beam, watts.
    pub(super) surface_w: f64,
    /// Power from ground all round that the side lobes strike, watts. It comes
    /// from every direction, so it carries no one speed.
    pub(super) sidelobe_w: f64,
    /// Mean speed of what the main beam strikes, away from a still antenna,
    /// m/s.
    pub(super) speed_m_s: f64,
    /// Spread of speeds about it as the moving antenna sees them, m/s.
    pub(super) spread_m_s: f64,
}

/// Where the antenna is, how it moves and which way it points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Aim {
    pub(super) antenna: Geodetic,
    pub(super) velocity_ned_m_s: DVec3,
    /// Unit vector down the beam, north-east-down.
    pub(super) axis: DVec3,
    /// Unit vector across the beam along the fuselage.
    pub(super) along: DVec3,
}

/// Standard deviation of the two-way response of a beam, radians.
fn beam_deviation_rad(beamwidth_deg: f64) -> f64 {
    beamwidth_deg.to_radians() / (4.0 * libm::sqrt(LN_2))
}

/// The air at one point of a line.
#[derive(Clone, Copy)]
struct Station {
    /// Natural logarithm of the reflectivity, or [`NO_ECHO`].
    echo: f64,
    /// One-way loss, nepers of power per metre.
    loss_m: f64,
    /// Speed of the rain away from the antenna, less what the set takes out for
    /// the aircraft's own flight, m/s.
    speed_m_s: f64,
    /// Cube root of the turbulence's dissipation rate, m^(2/3)/s.
    eddies: f64,
}

/// Stands for the logarithm of no reflectivity at all.
const NO_ECHO: f64 = -40.0;
/// Echo under this is lost in any receiver's noise.
const LEAST_ECHO: f64 = -20.0;

impl Station {
    const CLEAR: Self = Self {
        echo: NO_ECHO,
        loss_m: 0.0,
        speed_m_s: 0.0,
        eddies: 0.0,
    };

    const fn rains(&self) -> bool {
        self.echo > NO_ECHO
    }

    /// Between two stations echo runs straight in decibels, as it thins with
    /// height, and fades out toward clear air within the stretch.
    fn toward(&self, other: &Self, t: f64) -> Self {
        let straight = |a: f64, b: f64| a + (b - a) * t;
        // Clear air has no speed of its own to blend in.
        let (from, to) = match (self.rains(), other.rains()) {
            (true, false) => (self, self),
            (false, true) => (other, other),
            _ => (self, other),
        };
        Self {
            echo: straight(self.echo, other.echo),
            loss_m: straight(self.loss_m, other.loss_m),
            speed_m_s: straight(from.speed_m_s, to.speed_m_s),
            eddies: straight(from.eddies, to.eddies),
        }
    }
}

/// One of the lines that stand for the beam.
struct Line {
    direction: DVec3,
    elevation_rad: f64,
    track: GroundTrack,
    share: f64,
    /// Two-way loss so far, nepers of power.
    loss: f64,
    lit: bool,
    /// The stations either side of the gate in hand, and the first one's
    /// number.
    between: Option<(u32, Station, Station)>,
}

impl Line {
    fn new(aim: &Aim, direction: DVec3, share: f64) -> Self {
        let direction = direction.normalize_or(aim.axis);
        let bearing_rad = libm::atan2(direction.y, direction.x);
        Self {
            direction,
            elevation_rad: libm::asin((-direction.z).clamp(-1.0, 1.0)),
            track: GroundTrack::from_bearing(&aim.antenna, bearing_rad),
            share,
            loss: 0.0,
            lit: true,
            between: None,
        }
    }
}

/// The beam's axis and four lines about it, weighted so that any quantity
/// varying up to the third power across the beam averages exactly.
fn lines(spec: &TailSpec, aim: &Aim) -> [Line; 5] {
    let across = aim.axis.cross(aim.along);
    let reach = |beamwidth_deg: f64| libm::sqrt(3.0) * beam_deviation_rad(beamwidth_deg);
    let a = aim.along * reach(spec.set.horizontal_beamwidth_deg);
    let b = across * reach(spec.set.vertical_beamwidth_deg);
    [
        Line::new(aim, aim.axis, 1.0 / 3.0),
        Line::new(aim, aim.axis + a, 1.0 / 6.0),
        Line::new(aim, aim.axis - a, 1.0 / 6.0),
        Line::new(aim, aim.axis + b, 1.0 / 6.0),
        Line::new(aim, aim.axis - b, 1.0 / 6.0),
    ]
}

/// Sums of echo power and of its speed.
#[derive(Default)]
struct Sums {
    power: f64,
    speed: f64,
    square: f64,
}

impl Sums {
    /// Adds an echo of `power` whose speeds spread by `spread` about `speed`.
    fn add(&mut self, power: f64, speed: f64, spread: f64) {
        self.power += power;
        self.speed += power * speed;
        self.square += power * (speed * speed + spread * spread);
    }

    fn mean(&self) -> f64 {
        if self.power > 0.0 {
            self.speed / self.power
        } else {
            0.0
        }
    }

    fn variance(&self) -> f64 {
        if self.power > 0.0 {
            (self.square / self.power - self.mean().powi(2)).max(0.0)
        } else {
            0.0
        }
    }
}

struct Trace<'a> {
    spec: &'a TailSpec,
    scene: RfScene<'a>,
    aim: &'a Aim,
    earth: BentEarth,
    loss: RainLoss,
    /// Standard deviation of the beam's two-way response, radians.
    beam_rad: f64,
    /// Highest ground met so far, as an elevation above the antenna's
    /// horizontal, radians.
    horizon_rad: f64,
    below: Option<Below>,
}

/// The ground right under the antenna, which the side lobes light up.
struct Below {
    patch: SurfacePatch,
    sea_state: f64,
}

/// Echo of each gate along `aim`. Gates past the last one that can echo are
/// left out.
pub(super) fn trace(
    spec: &TailSpec,
    scene: RfScene<'_>,
    aim: &Aim,
) -> Result<Vec<GateEcho>, RfError> {
    let under = Geodetic {
        height_m: 0.0,
        ..aim.antenna
    };
    let beamwidth = libm::sqrt(spec.set.horizontal_beamwidth_deg * spec.set.vertical_beamwidth_deg);
    let below = match scene.ground_at(0.0, &under)? {
        Some(patch) => Some(Below {
            patch,
            sea_state: scene.sea_state_at(0.0, &under, &patch)?,
        }),
        None => None,
    };
    let mut trace = Trace {
        spec,
        scene,
        aim,
        earth: BentEarth::from_height(aim.antenna.height_m),
        loss: RainLoss::at(spec.set.frequency_hz),
        beam_rad: beam_deviation_rad(beamwidth),
        horizon_rad: -core::f64::consts::FRAC_PI_2,
        below,
    };
    let mut lines = lines(spec, aim);
    let mut echoes = Vec::new();
    for gate in 0..spec.gates {
        let range_m = (f64::from(gate) + 0.5) * spec.gate_m;
        match trace.gate(range_m, &mut lines)? {
            Some(echo) => echoes.push(echo),
            None => break,
        }
    }
    Ok(echoes)
}

impl Trace<'_> {
    /// The echo from `range_m`, or `None` once nothing further out can echo.
    fn gate(&mut self, range_m: f64, lines: &mut [Line; 5]) -> Result<Option<GateEcho>, RfError> {
        let sidelobe_w = self.sidelobe_echo(range_m);
        let size_m = libm::hypot(range_m * self.beam_rad, 0.15 * self.spec.set.pulse_span_m());
        let size = libm::cbrt(size_m);
        let mut sums = Sums::default();
        let mut in_reach = false;
        let mut lowest_m = f64::INFINITY;
        for line in lines.iter_mut() {
            line.lit &= line.elevation_rad > self.horizon_rad;
            let height_m = self.earth.height_m(range_m, line.elevation_rad);
            lowest_m = lowest_m.min(height_m);
            let leaving = line.elevation_rad > 0.0 && height_m > ECHO_CEILING_M;
            if !line.lit || leaving {
                continue;
            }
            in_reach = true;
            if height_m <= ECHO_CEILING_M {
                self.rain_echo(range_m, size, line, &mut sums)?;
            }
        }
        let scale = self.spec.set.weather_constant_w_m2() / (range_m * range_m);
        let precipitation_w = sums.power * scale;
        let surface_w = if in_reach && lowest_m < GROUND_CEILING_M {
            self.ground_echo(range_m, lines)?
        } else {
            0.0
        };
        if !in_reach && sidelobe_w < 0.01 * self.spec.set.noise_power_w() {
            return Ok(None);
        }
        // The ground stands still.
        sums.add(surface_w / scale, 0.0, 0.0);
        Ok(Some(GateEcho {
            precipitation_w,
            surface_w,
            sidelobe_w,
            speed_m_s: sums.mean(),
            spread_m_s: libm::sqrt(sums.variance()),
        }))
    }

    /// Adds the rain that `line` meets at `range_m` to `sums`. `size` is the
    /// cube root of the beam's width there.
    fn rain_echo(
        &self,
        range_m: f64,
        size: f64,
        line: &mut Line,
        sums: &mut Sums,
    ) -> Result<(), RfError> {
        let air = self.air_along(range_m, line)?;
        if air.echo < LEAST_ECHO {
            return Ok(());
        }
        // Out and back through half of the gate before the echo, and again
        // after it.
        let half_gate = air.loss_m * self.spec.gate_m;
        line.loss += half_gate;
        let power = line.share * libm::exp(air.echo - line.loss);
        line.loss += half_gate;
        sums.add(power, air.speed_m_s, EDDY_SPREAD * air.eddies * size);
        Ok(())
    }

    /// The air on `line` at `range_m`, from the stations either side.
    fn air_along(&self, range_m: f64, line: &mut Line) -> Result<Station, RfError> {
        let steps = range_m / STATION_M;
        let number = steps as u32;
        let (first, near, far) = match line.between {
            Some(held) if held.0 == number => held,
            Some((last, _, far)) if last.wrapping_add(1) == number => {
                (number, far, self.station(number.wrapping_add(1), line)?)
            }
            _ => (
                number,
                self.station(number, line)?,
                self.station(number.wrapping_add(1), line)?,
            ),
        };
        line.between = Some((first, near, far));
        Ok(near.toward(&far, steps - f64::from(number)))
    }

    /// Samples the air at station `number` of `line`.
    fn station(&self, number: u32, line: &Line) -> Result<Station, RfError> {
        let range_m = f64::from(number) * STATION_M;
        let height_m = self.earth.height_m(range_m, line.elevation_rad).max(0.0);
        let distance_m = self.earth.ground_distance_m(range_m, line.elevation_rad);
        let air = self
            .scene
            .air_at(range_m, &line.track.point(distance_m, height_m))?;
        let scatter = Scatter::of_air(&air, &self.spec.rain, &self.loss);
        if scatter.reflectivity <= 0.0 {
            return Ok(Station::CLEAR);
        }
        let fall = DVec3::Z * fall_speed_m_s(&air, scatter.reflectivity);
        // A beam that flies along sees its two edges close at different
        // speeds. The mean is that of the axis, which the set takes out.
        let drift = -self
            .aim
            .velocity_ned_m_s
            .dot(line.direction - self.aim.axis);
        Ok(Station {
            echo: libm::log(scatter.reflectivity),
            loss_m: scatter.loss_db_km * 1.0e-3 * NEPERS_PER_DB,
            speed_m_s: (air.wind_ned_m_s + fall).dot(line.direction) + drift,
            eddies: air.weather.turbulence_edr.max(0.0),
        })
    }

    /// Power the ground inside the main beam returns, and the shadow it casts.
    fn ground_echo(&mut self, range_m: f64, lines: &[Line; 5]) -> Result<f64, RfError> {
        let [axis, ..] = lines;
        let distance_m = self.earth.ground_distance_m(range_m, axis.elevation_rad);
        let at = axis.track.point(distance_m, 0.0);
        let patch = self.scene.ground_at(range_m, &at)?;
        let ground_m = patch.map_or(0.0, |patch| patch.height_m);
        let Some(sight) = self.earth.sight_ground(range_m, ground_m) else {
            return Ok(0.0);
        };
        let hidden = sight.elevation_rad < self.horizon_rad || sight.sin_grazing <= 0.0;
        self.horizon_rad = self.horizon_rad.max(sight.elevation_rad);
        let set = &self.spec.set;
        let off_deg = (sight.elevation_rad - axis.elevation_rad).to_degrees();
        let response = two_way_response(off_deg, set.vertical_beamwidth_deg, 0.0);
        let Some(patch) = patch.filter(|_| !hidden && response > FAINT_RESPONSE) else {
            return Ok(0.0);
        };
        let grazing_rad = libm::asin(sight.sin_grazing.min(1.0));
        let sea_state = self.scene.sea_state_at(range_m, &at, &patch)?;
        let backscatter = patch.backscatter_db(set.frequency_hz, grazing_rad, sea_state);
        let width_m =
            range_m * set.horizontal_beamwidth_deg.to_radians() * core::f64::consts::FRAC_1_SQRT_2;
        let deep_m = 0.5 * set.pulse_span_m() / libm::cos(grazing_rad).max(1.0e-3);
        let across_m =
            range_m * set.vertical_beamwidth_deg.to_radians() * core::f64::consts::FRAC_1_SQRT_2
                / sight.sin_grazing;
        let area_m2 = width_m * deep_m.min(across_m);
        Ok(set.target_constant_w_m2()
            * response
            * from_db(backscatter - axis.loss / NEPERS_PER_DB)
            * area_m2
            / range_m.powi(4))
    }

    /// Power from the ring of ground at `range_m` all round the aircraft, by
    /// way of the side lobes. The rain it passes on the way is not counted.
    fn sidelobe_echo(&self, range_m: f64) -> f64 {
        let Some(below) = &self.below else {
            return 0.0;
        };
        let set = &self.spec.set;
        let strength = set.target_constant_w_m2() * from_db(2.0 * set.sidelobe_db);
        let area_m2 = PI * range_m * set.pulse_span_m();
        // Beyond the reach of the brightest ground there is, skip the rest.
        if strength * area_m2 * 10.0 / range_m.powi(4) < 0.01 * set.noise_power_w() {
            return 0.0;
        }
        let Some(sight) = self.earth.sight_ground(range_m, below.patch.height_m) else {
            return 0.0;
        };
        if sight.sin_grazing <= 0.0 {
            return 0.0;
        }
        let grazing_rad = libm::asin(sight.sin_grazing.min(1.0));
        let backscatter =
            below
                .patch
                .backscatter_db(set.frequency_hz, grazing_rad, below.sea_state);
        strength * from_db(backscatter) * area_m2 / range_m.powi(4)
    }
}

/// The axis of a beam `rotation_rad` clockwise from the top of the fuselage,
/// looking forward, and `tilt_rad` ahead of the plane across it, with the
/// direction along the fuselage at right angles to it. Both forward, right,
/// down.
pub(super) fn aim_in_body(rotation_rad: f64, tilt_rad: f64) -> (DVec3, DVec3) {
    let out = DVec3::new(
        0.0,
        libm::sin(rotation_rad.rem_euclid(TAU)),
        -libm::cos(rotation_rad.rem_euclid(TAU)),
    );
    let (sin, cos) = (libm::sin(tilt_rad), libm::cos(tilt_rad));
    (DVec3::X * sin + out * cos, DVec3::X * cos - out * sin)
}
