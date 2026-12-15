//! Ground under the lamp stations, shared by all eyes and mounted cameras.
//! Heights are in the map's vertical datum and independent of the moving eye.

use glam::DVec3;
use sim_geo::{ecef_to_geodetic, geodetic_to_ecef};
use sim_scenery::{
    AuthoritativeWorldSurface, ElevationSource, LandingRunwayGeometry, WorldSurfaceQuery,
    position_to_geodetic,
};

const STEP_M: f64 = 15.0;
const APPROACH_M: f64 = 720.0;

#[derive(Debug, Clone, Copy, Default)]
struct Section {
    center: f64,
    left_rise: f64,
    right_rise: f64,
}

/// Departures of the draped surface from the published end-to-end chord.
#[derive(Debug)]
pub(crate) struct LightProfile {
    runway: LandingRunwayGeometry,
    version: u64,
    corrections: Vec<Section>,
}

impl LightProfile {
    /// Resample only when the runway or the resident elevation tiles change.
    pub(crate) fn refresh(
        cached: &mut Option<Self>,
        runway: &LandingRunwayGeometry,
        surface: &AuthoritativeWorldSurface,
    ) {
        let version = surface.world_version();
        if cached
            .as_ref()
            .is_some_and(|p| p.matches(runway) && p.version == version)
        {
            return;
        }
        let start = geodetic_to_ecef(&position_to_geodetic(runway.pavement_start));
        let end = geodetic_to_ecef(&position_to_geodetic(runway.far_end));
        let sample = |point: DVec3| {
            let geo = ecef_to_geodetic(point);
            let h = surface.ground_height_m(&geo).ok()??;
            Some(h - surface.geoid_undulation_m(geo.lat_rad, geo.lon_rad))
        };
        let corrections = corrections(runway, start, end, sample);
        *cached = Some(Self {
            runway: *runway,
            version,
            corrections,
        });
    }

    pub(super) fn matches(&self, runway: &LandingRunwayGeometry) -> bool {
        self.runway == *runway
    }

    pub(super) fn offset_m(&self, station_m: f64) -> f64 {
        self.interpolate(station_m, |p| p.center)
    }

    /// The optics of one indicator bar share a level base across all its boxes.
    pub(super) fn bar_rise(&self, station_m: f64, right_m: f64) -> f64 {
        self.interpolate(station_m, |p| {
            if right_m < 0.0 {
                p.left_rise
            } else {
                p.right_rise
            }
        })
    }

    fn interpolate(&self, station_m: f64, value: impl Fn(Section) -> f64) -> f64 {
        let k = ((station_m + APPROACH_M) / STEP_M).max(0.0);
        let Some(&low) = self.corrections.get(k as usize) else {
            return 0.0;
        };
        let high = self
            .corrections
            .get((k as usize).saturating_add(1))
            .copied()
            .unwrap_or(low);
        value(low) + (value(high) - value(low)) * k.fract()
    }
}

fn corrections(
    runway: &LandingRunwayGeometry,
    start: DVec3,
    end: DVec3,
    sample: impl Fn(DVec3) -> Option<f64>,
) -> Vec<Section> {
    let length = runway.full_length_m.clamp(1.0, 20_000.0);
    let right = (end - start).cross(start).normalize_or_zero();
    let count = ((length + APPROACH_M) / STEP_M).ceil() as u32;
    let slope = runway.far_elevation_msl_m - runway.start_elevation_msl_m;
    (0..=count)
        .map(|i| {
            let s = f64::from(i) * STEP_M - APPROACH_M;
            let t = (s / length).min(1.0);
            let chord = runway.start_elevation_msl_m + t.max(0.0) * slope;
            let point = start.lerp(end, t);
            let h = sample(point).filter(|h| h.is_finite()).unwrap_or(chord);
            // Approach towers span depressions. Rising ground at their bases must
            // not bury them. Do not lift a lamp for a ridge elsewhere on the ray.
            let mut section = Section {
                center: if s < 0.0 {
                    (h - chord).max(0.0)
                } else {
                    h - chord
                },
                ..Section::default()
            };
            for (distance, kind, sign) in [
                (s - runway.displaced_threshold_m, runway.vgsi, 1.0),
                (
                    length - s - runway.reciprocal_displaced_m,
                    runway.reciprocal_vgsi,
                    -1.0,
                ),
            ] {
                if !(0.0..=900.0).contains(&distance) {
                    continue;
                }
                super::vgsi::for_each_housing(kind, runway.width_m, |lat| {
                    let x = lat * sign;
                    let rise = sample(point + right * x).unwrap_or(h) - h;
                    let side = if x < 0.0 {
                        &mut section.left_rise
                    } else {
                        &mut section.right_rise
                    };
                    *side = side.max(rise);
                });
            }
            section
        })
        .collect()
}

#[test]
fn profile_follows_pavement_crown_towers_and_level_indicator_supports() {
    use super::tests::synthetic_runway;
    use sim_scenery::{ApproachLightSystem, VgsiSide, VgsiSystem};

    let runway = synthetic_runway(
        3000.0,
        45.0,
        3.0,
        VgsiSystem::Papi4 {
            side: VgsiSide::Left,
        },
        ApproachLightSystem::Alsf2,
    );
    let start = DVec3::X * 6_371_000.0;
    let end = start + DVec3::Y * runway.full_length_m;
    let corrections = corrections(&runway, start, end, |p| {
        // A depression and a bank along the approach, a crowned runway
        // and a rising shoulder under the outboard indicator housing.
        if p.y < -400.0 {
            return Some(-6.0);
        }
        if p.y < 0.0 {
            return Some(3.0);
        }
        if p.y > 2200.0 {
            return None;
        }
        Some(p.y * 0.001 + (p.z - 60.0).max(0.0) * 0.25)
    });
    let profile = LightProfile {
        runway,
        version: 1,
        corrections,
    };
    assert_eq!(profile.offset_m(-600.0), 0.0);
    assert_eq!(profile.offset_m(-300.0), 3.0);
    assert_eq!(profile.offset_m(2700.0), 0.0);
    let s = 286.23;
    assert!((profile.offset_m(s) - s * 0.001).abs() < 1e-6);
    for x in [-37.5, -46.5, -55.5, -64.5] {
        assert!((profile.bar_rise(s, x) - 1.125).abs() < 1e-6);
    }
    assert_eq!(profile.bar_rise(s, 64.5), 0.0);
}
