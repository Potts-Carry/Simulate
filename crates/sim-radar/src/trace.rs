//! One radial: the beam marched outward through rain, over sea and land.

use sim_atmosphere::AtmosphereField;
use sim_geo::{Geodetic, UtcTime};

use crate::beam::{self, BentEarth, GroundTrack, Sightline, Slice};
use crate::precipitation::{Scatter, attenuation_law, from_db};
use crate::surface::{land_backscatter_db, sea_backscatter_db, sea_state_from_wind};
use crate::{RadarError, RadarSpec, RadarSurface, SurfaceKind, SurfacePatch};

#[cfg(test)]
mod tests;

/// Nothing precipitates above this height, metres.
const ECHO_CEILING_M: f64 = 20_000.0;
/// Largest height between air samples in one gate, metres.
const COLUMN_STEP_M: f64 = 1_000.0;
/// Height the wind that raises the sea is read at, metres above the water.
const SEA_WIND_HEIGHT_M: f64 = 10.0;

/// The world around the antenna while one radial is painted.
#[derive(Clone, Copy)]
pub struct RadarScene<'a> {
    /// The air, with the rain it carries.
    pub air: &'a dyn AtmosphereField,
    /// The ground below.
    pub surface: &'a dyn RadarSurface,
    /// Time the air is read at.
    pub utc: UtcTime,
}

/// Echo power at the antenna from one gate, watts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct GateEcho {
    pub(crate) precipitation_w: f64,
    pub(crate) surface_w: f64,
}

/// Where the antenna is and which way it points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pointing {
    pub(crate) antenna: Geodetic,
    pub(crate) bearing_rad: f64,
    pub(crate) elevation_deg: f64,
}

/// A slice of the beam on its way out.
struct Ray {
    slice: Slice,
    /// Two-way loss so far, dB.
    loss_db: f64,
}

/// Scatter over the height of the beam in one gate, at even steps.
#[derive(Default)]
struct Column {
    floor_m: f64,
    step_m: f64,
    levels: Vec<Scatter>,
}

impl Column {
    /// Scatter at `height_m`, from the levels either side; clear air outside.
    fn at(&self, height_m: f64) -> Scatter {
        if self.levels.is_empty() || height_m < self.floor_m || height_m > ECHO_CEILING_M {
            return Scatter::default();
        }
        let steps = (height_m - self.floor_m) / self.step_m;
        let below = steps.floor();
        let mut above_floor = self.levels.iter().skip(below as usize);
        let Some(&low) = above_floor.next() else {
            return self.levels.last().copied().unwrap_or_default();
        };
        above_floor
            .next()
            .map_or(low, |&high| low.toward(high, steps - below))
    }
}

struct Trace<'a> {
    spec: &'a RadarSpec,
    scene: RadarScene<'a>,
    earth: BentEarth,
    track: GroundTrack,
    axis_deg: f64,
    law: (f64, f64),
    slice_step_rad: f64,
    /// Highest ground met so far, as an elevation above the antenna's
    /// horizontal, radians. Everything under it is in shadow.
    horizon_rad: f64,
    /// Ground of the last gate with a known height: distance and height.
    last_ground: Option<(f64, f64)>,
}

/// Echo from each of `gates` range gates along `pointing`.
pub(crate) fn trace(
    spec: &RadarSpec,
    scene: RadarScene<'_>,
    pointing: &Pointing,
    gates: u32,
) -> Result<Vec<GateEcho>, RadarError> {
    let mut trace = Trace {
        spec,
        scene,
        earth: BentEarth::from_height(pointing.antenna.height_m),
        track: GroundTrack::from_bearing(&pointing.antenna, pointing.bearing_rad),
        axis_deg: pointing.elevation_deg,
        law: attenuation_law(spec.frequency_hz),
        slice_step_rad: beam::slice_step_rad(spec.vertical_beamwidth_deg),
        horizon_rad: -core::f64::consts::FRAC_PI_2,
        last_ground: None,
    };
    let mut rays: Vec<Ray> = beam::slices(pointing.elevation_deg, spec.vertical_beamwidth_deg)
        .into_iter()
        .map(|slice| Ray {
            slice,
            loss_db: 0.0,
        })
        .collect();
    let mut column = Column::default();
    (0..gates)
        .map(|gate| {
            let range_m = (f64::from(gate) + 0.5) * spec.gate_m;
            trace.gate(range_m, &mut rays, &mut column)
        })
        .collect()
}

impl Trace<'_> {
    fn gate(
        &mut self,
        range_m: f64,
        rays: &mut [Ray],
        column: &mut Column,
    ) -> Result<GateEcho, RadarError> {
        let distance_m = self
            .earth
            .ground_distance_m(range_m, self.axis_deg.to_radians());
        let patch = self
            .scene
            .surface
            .patch(&self.track.point(distance_m, 0.0))
            .map_err(|source| RadarError::Surface { range_m, source })?;
        let ground_m = patch.map_or(0.0, |patch| patch.height_m);
        let sight = self.earth.sight_ground(range_m, ground_m);

        self.fill_column(range_m, distance_m, ground_m, rays, column)?;
        let precipitation_w = self.precipitation(range_m, rays, column);
        let surface_w = match (patch, sight) {
            (Some(patch), Some(sight)) => {
                self.ground_echo(range_m, distance_m, &patch, &sight, rays)?
            }
            _ => 0.0,
        };
        if let Some(sight) = sight {
            self.horizon_rad = self.horizon_rad.max(sight.elevation_rad);
        }
        Ok(GateEcho {
            precipitation_w,
            surface_w,
        })
    }

    /// Samples the air over the part of the beam between the ground and the
    /// echo ceiling.
    fn fill_column(
        &self,
        range_m: f64,
        distance_m: f64,
        ground_m: f64,
        rays: &[Ray],
        column: &mut Column,
    ) -> Result<(), RadarError> {
        column.levels.clear();
        let height = |ray: Option<&Ray>| {
            ray.map_or(0.0, |ray| {
                self.earth.height_m(range_m, ray.slice.elevation_rad)
            })
        };
        let floor_m = height(rays.first()).max(ground_m);
        let top_m = height(rays.last()).min(ECHO_CEILING_M);
        if top_m <= floor_m {
            return Ok(());
        }
        let steps = ((top_m - floor_m) / COLUMN_STEP_M).ceil().max(1.0);
        column.floor_m = floor_m;
        column.step_m = (top_m - floor_m) / steps;
        for level in 0..=(steps as u32) {
            let height_m = floor_m + f64::from(level) * column.step_m;
            let air = self
                .scene
                .air
                .sample(&self.track.point(distance_m, height_m), self.scene.utc)
                .map_err(|source| RadarError::Air {
                    range_m,
                    height_m,
                    source,
                })?;
            column
                .levels
                .push(Scatter::of_air(&air, &self.spec.rain, self.law));
        }
        Ok(())
    }

    /// Power the precipitation in this gate returns. Each ray loses half of
    /// the gate's loss before the echo and half after it.
    fn precipitation(&self, range_m: f64, rays: &mut [Ray], column: &Column) -> f64 {
        let gate_km = self.spec.gate_m * 1.0e-3;
        let mut echo = 0.0;
        for ray in rays {
            let lit = self.lit_share(ray.slice.elevation_rad);
            // The middle of the part of the slice that is lit.
            let middle_rad = ray.slice.elevation_rad + 0.5 * (1.0 - lit) * self.slice_step_rad;
            let scatter = column.at(self.earth.height_m(range_m, middle_rad));
            let gate_loss_db = scatter.loss_db_km * gate_km;
            ray.loss_db += gate_loss_db;
            if lit > 0.0 && scatter.reflectivity > 0.0 {
                echo += ray.slice.weight * lit * scatter.reflectivity * from_db(-ray.loss_db);
            }
            ray.loss_db += gate_loss_db;
        }
        echo * self.spec.weather_constant_w_m2() / (range_m * range_m)
    }

    /// Share of a slice that clears the highest ground met so far.
    fn lit_share(&self, elevation_rad: f64) -> f64 {
        ((elevation_rad - self.horizon_rad) / self.slice_step_rad + 0.5).clamp(0.0, 1.0)
    }

    /// Power the lit ground in this gate returns.
    fn ground_echo(
        &mut self,
        range_m: f64,
        distance_m: f64,
        patch: &SurfacePatch,
        sight: &Sightline,
        rays: &[Ray],
    ) -> Result<f64, RadarError> {
        let slope = self.last_ground.map_or(0.0, |(before_m, height_m)| {
            (patch.height_m - height_m) / (distance_m - before_m).max(1.0)
        });
        self.last_ground = Some((distance_m, patch.height_m));
        let grazing_rad = libm::asin(sight.sin_grazing.clamp(-1.0, 1.0)) + libm::atan(slope);
        if sight.elevation_rad < self.horizon_rad || grazing_rad <= 0.0 {
            return Ok(0.0);
        }
        let backscatter_db = match patch.kind {
            SurfaceKind::Land => land_backscatter_db(grazing_rad),
            SurfaceKind::Water => {
                let wind_m_s = self.sea_wind_m_s(range_m, distance_m, patch.height_m)?;
                sea_backscatter_db(
                    self.spec.frequency_hz,
                    grazing_rad,
                    sea_state_from_wind(wind_m_s),
                )
            }
        };
        let response = beam::two_way_response(
            sight.elevation_rad.to_degrees() - self.axis_deg,
            self.spec.vertical_beamwidth_deg,
            libm::pow(10.0, self.spec.sidelobe_db * 0.1),
        );
        let cross_section_m2 = from_db(backscatter_db) * self.lit_area_m2(range_m, grazing_rad);
        let loss_db = nearest_loss_db(rays, sight.elevation_rad);
        Ok(
            self.spec.target_constant_w_m2() * response * cross_section_m2 * from_db(-loss_db)
                / range_m.powi(4),
        )
    }

    /// Ground inside one pulse and the beam's width, square metres. At steep
    /// angles the beam's height bounds it rather than the pulse.
    fn lit_area_m2(&self, range_m: f64, grazing_rad: f64) -> f64 {
        let two_way = core::f64::consts::FRAC_1_SQRT_2;
        let width_m = range_m * self.spec.horizontal_beamwidth_deg.to_radians() * two_way;
        let by_pulse_m = 0.5 * self.spec.pulse_span_m() / libm::cos(grazing_rad).max(1.0e-3);
        let by_beam_m = range_m * self.spec.vertical_beamwidth_deg.to_radians() * two_way
            / libm::sin(grazing_rad).max(1.0e-6);
        width_m * by_pulse_m.min(by_beam_m)
    }

    fn sea_wind_m_s(&self, range_m: f64, distance_m: f64, water_m: f64) -> Result<f64, RadarError> {
        let height_m = water_m + SEA_WIND_HEIGHT_M;
        let air = self
            .scene
            .air
            .sample(&self.track.point(distance_m, height_m), self.scene.utc)
            .map_err(|source| RadarError::Air {
                range_m,
                height_m,
                source,
            })?;
        Ok(libm::hypot(air.wind_ned_m_s.x, air.wind_ned_m_s.y))
    }
}

/// Loss along the ray closest to `elevation_rad`, dB.
fn nearest_loss_db(rays: &[Ray], elevation_rad: f64) -> f64 {
    rays.iter()
        .min_by(|a, b| {
            let off = |ray: &Ray| (ray.slice.elevation_rad - elevation_rad).abs();
            off(a).total_cmp(&off(b))
        })
        .map_or(0.0, |ray| ray.loss_db)
}
