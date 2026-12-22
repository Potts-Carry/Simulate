//! `mbd-multibody` X500 plant with four compliant landing-skid contact points,
//! bristle stiction friction, and a dynamic local ground plane.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use glam::{DMat3, DVec3};
use mbd_core::{
    ComponentId, ComponentSpec, ComponentState, ComponentTree, JointSpec, Placement, WrenchAtSite,
};
use mbd_multibody::{
    ContactPointSpec, ContactPointState, SupportedLoad, SurfaceMedium, SurfaceSample, WaterState,
};
use sim_atmosphere::AtmosphereField;
use sim_core::{
    Block, BlockError, MotionTimeScale, MultibodySubsystems, MultibodyVehicleBlock,
    MultibodyVehicleConfig, MultibodyVehicleInput, MultibodyVehicleSnapshot, SimInstant,
    SurfaceContactProvider, ThrusterWrench, TickSpan, VehicleIntegrator, VehicleState,
};
use sim_geo::{BodyEllipsoid, Geodetic, GravityField, LocalFrame, UtcTime};
use world_core::normal_gravity;

use super::bem::X500AirState;

/// Landing-skid contact half-length along body `+X` (m, 260 mm skid length).
pub const X500_SKID_HALF_LENGTH_M: f64 = 0.130;
/// Landing-skid contact half-track along body `+Y` (m, sourced X500 V2 stance).
pub const X500_SKID_HALF_TRACK_M: f64 = 0.142;
/// Landing-skid contact depth below CG along body `+Z` (m, sourced 215 mm gear height).
pub const X500_SKID_BELOW_CG_M: f64 = 0.215;
/// Static Coulomb friction coefficient for rubber skid caps on tarmac/concrete.
const SKID_MU_STATIC: f64 = 0.75;
/// Dynamic Coulomb friction coefficient for rubber skid caps on tarmac/concrete.
const SKID_MU_DYNAMIC: f64 = 0.55;
/// Nominal hover weight matching Aviate's `QuadXMixerX500` (N).
const X500_NOMINAL_WEIGHT_N: f64 = 20.25;

/// Dynamic solid horizontal tangent plane shared with [`MultibodyVehicleBlock`]'s skid contacts.
#[derive(Debug, Clone)]
pub struct SkidGroundPlane {
    body: BodyEllipsoid,
    height_bits: Arc<AtomicU64>,
}

impl SkidGroundPlane {
    /// Creates a flat solid contact plane at `ground_ellipsoidal_m` on `body`.
    #[must_use]
    pub fn new(body: BodyEllipsoid, ground_ellipsoidal_m: f64) -> Self {
        Self {
            body,
            height_bits: Arc::new(AtomicU64::new(ground_ellipsoidal_m.to_bits())),
        }
    }

    /// Current ellipsoidal ground elevation, m.
    #[must_use]
    pub fn height_m(&self) -> f64 {
        f64::from_bits(self.height_bits.load(Ordering::Relaxed))
    }

    /// Updates the ellipsoidal ground elevation, m (non-finite values are ignored).
    pub fn set_height_m(&self, ground_ellipsoidal_m: f64) {
        if ground_ellipsoidal_m.is_finite() {
            self.height_bits
                .store(ground_ellipsoidal_m.to_bits(), Ordering::Relaxed);
        }
    }
}

impl SurfaceContactProvider for SkidGroundPlane {
    fn sample_surface(&self, point_fixed_m: DVec3) -> Option<SurfaceSample> {
        let geo = self.body.fixed_to_geodetic(point_fixed_m);
        let surf_geo = Geodetic {
            height_m: self.height_m(),
            ..geo
        };
        Some(SurfaceSample {
            surface_point_world_m: self.body.geodetic_to_fixed(&surf_geo),
            outward_normal_world: LocalFrame::at(&surf_geo).up(),
            velocity_world_m_s: DVec3::ZERO,
            medium: SurfaceMedium::Solid,
            mu_static_override: None,
            mu_dynamic_override: None,
        })
    }

    fn sample_water(&self, _point_fixed_m: DVec3) -> Option<WaterState> {
        None
    }
}

/// Complete `mbd-multibody` X500 vehicle plant carrying four compliant skid
/// contacts and live atmospheric/wind sampling.
pub struct X500MultibodyPlant {
    inner: MultibodyVehicleBlock,
    ground: SkidGroundPlane,
    epoch: UtcTime,
}

fn skid_contact_points(
    total_mass_kg: f64,
    gravity_m_s2: f64,
) -> Vec<(ContactPointSpec, ContactPointState)> {
    let load = SupportedLoad {
        mass_kg: total_mass_kg * 0.25,
        size_m: 0.25,
        gravity_m_s2,
        penetration_fraction: 0.08,
        damping_ratio: 0.90,
    };
    [
        DVec3::new(
            X500_SKID_HALF_LENGTH_M,
            X500_SKID_HALF_TRACK_M,
            X500_SKID_BELOW_CG_M,
        ),
        DVec3::new(
            X500_SKID_HALF_LENGTH_M,
            -X500_SKID_HALF_TRACK_M,
            X500_SKID_BELOW_CG_M,
        ),
        DVec3::new(
            -X500_SKID_HALF_LENGTH_M,
            X500_SKID_HALF_TRACK_M,
            X500_SKID_BELOW_CG_M,
        ),
        DVec3::new(
            -X500_SKID_HALF_LENGTH_M,
            -X500_SKID_HALF_TRACK_M,
            X500_SKID_BELOW_CG_M,
        ),
    ]
    .into_iter()
    .map(|offset| {
        (
            ContactPointSpec::sized_for(
                ComponentId(0),
                offset,
                &load,
                SKID_MU_STATIC,
                SKID_MU_DYNAMIC,
            ),
            ContactPointState::default(),
        )
    })
    .collect()
}

impl X500MultibodyPlant {
    /// Builds an X500 multibody plant at `origin` / `heading_rad` above `ground_ellipsoidal_m`.
    pub fn new(
        origin: Geodetic,
        heading_rad: f64,
        period: TickSpan,
        epoch: UtcTime,
        atmosphere: Box<dyn AtmosphereField>,
        gravity: Arc<dyn GravityField>,
        ground_ellipsoidal_m: f64,
    ) -> Result<Self, BlockError> {
        let body = BodyEllipsoid::WGS84;
        let g = normal_gravity(origin.to_world_position()).unwrap_or(9.806_65);
        let total_mass_kg = X500_NOMINAL_WEIGHT_N / g;
        let spec = ComponentSpec {
            name: "X500 Airframe".to_owned(),
            placement: Placement::ROOT,
            dry_mass_kg: total_mass_kg,
            dry_inertia_body: DMat3::from_diagonal(DVec3::new(0.029, 0.029, 0.055)),
            thermal_capacity_j_k: 0.0,
            nominal_power_w: 0.0,
            joint: JointSpec::FIXED,
        };
        let tree = ComponentTree::new([(spec, ComponentState::at_temperature(293.15))]).map_err(
            |source| BlockError::Mbd {
                block: "x500_multibody",
                source,
            },
        )?;
        let subsystems = MultibodySubsystems {
            contact_points: skid_contact_points(total_mass_kg, g),
            pinned_dwell_s: 0.25,
            ..MultibodySubsystems::default()
        };
        let clamped_ground =
            ground_ellipsoidal_m.min(origin.height_m - X500_SKID_BELOW_CG_M - 0.02);
        let ground = SkidGroundPlane::new(body, clamped_ground);
        let inner = MultibodyVehicleBlock::new(
            MultibodyVehicleConfig {
                body,
                period,
                epoch,
                initial: VehicleState::level_flight(&origin, heading_rad, 0.0),
                integrator: VehicleIntegrator::REAL_TIME,
                time_scale: MotionTimeScale::Seconds(period.as_seconds()),
            },
            tree,
            Vec::new(),
            subsystems,
            atmosphere,
            gravity,
        )?
        .with_surface_provider(Arc::new(ground.clone()));
        Ok(Self {
            inner,
            ground,
            epoch,
        })
    }

    /// Fixed integration period of the plant.
    #[must_use]
    pub fn period(&self) -> TickSpan {
        self.inner.period()
    }

    /// Current `f64` ECEF vehicle state.
    #[must_use]
    pub fn output(&self) -> VehicleState {
        self.inner.output()
    }

    /// Non-gravitational specific force at the centre of gravity in body FRD axes, m/s².
    #[must_use]
    pub fn specific_force_cg_body(&self) -> DVec3 {
        self.inner.telemetry().specific_force_cg_body
    }

    /// `true` while any landing skid carries normal ground reaction load.
    #[must_use]
    pub fn in_ground_contact(&self) -> bool {
        self.inner.telemetry().in_ground_contact
    }

    /// Current ellipsoidal ground elevation beneath the skids, m.
    #[must_use]
    pub fn ground_elevation_m(&self) -> f64 {
        self.ground.height_m()
    }

    /// Updates the ellipsoidal ground elevation beneath the skids, m.
    pub fn set_ground_elevation_m(&self, ground_ellipsoidal_m: f64) {
        self.ground.set_height_m(ground_ellipsoidal_m);
    }

    /// Samples live ambient gas, relative body airspeed, body rate, and AGL
    /// height using the plant's attached [`AtmosphereField`].
    #[must_use]
    pub fn air_state(&self, atmosphere: &dyn AtmosphereField) -> X500AirState {
        let state = self.output();
        let geo = BodyEllipsoid::WGS84.fixed_to_geodetic(state.position_ecef);
        let elapsed_s = self
            .inner
            .now()
            .duration_since(SimInstant::START)
            .as_seconds();
        let utc = self.epoch.advanced_by(elapsed_s);
        let Ok(sample) = atmosphere.sample(&geo, utc) else {
            return X500AirState::sea_level_still();
        };
        let frame = LocalFrame::at(&geo);
        let wind_ecef = frame.ned_to_ecef() * (sample.wind_ned_m_s + sample.weather.gust_ned_m_s);
        let vel_air_ecef = state.velocity_ecef - wind_ecef;
        let velocity_air_body_m_s = state.attitude.inverse() * vel_air_ecef;
        let height_agl_m = (geo.height_m - self.ground.height_m()).max(0.0);
        X500AirState {
            ambient: sample.ambient_gas(),
            velocity_air_body_m_s,
            angular_rate_body_rad_s: state.angular_rate_body,
            height_agl_m: Some(height_agl_m),
        }
    }

    /// Advances the multibody plant one period under `wrenches` plus gravity and skid contacts.
    pub fn step_wrenches(&mut self, wrenches: &[ThrusterWrench]) -> Result<(), BlockError> {
        let external_wrenches = wrenches
            .iter()
            .map(|t| WrenchAtSite {
                site: ComponentId(0),
                point_local_m: t.application_point_body_m,
                force_local_n: t.force_body_n,
                torque_local_nm: t.moment_body_nm,
            })
            .collect();
        self.inner.step(&MultibodyVehicleInput {
            external_wrenches,
            ..MultibodyVehicleInput::default()
        })
    }

    /// Captures full multibody state together with the active ground elevation.
    #[must_use]
    pub fn snapshot(&self) -> (MultibodyVehicleSnapshot, f64) {
        (self.inner.snapshot(), self.ground.height_m())
    }

    /// Restores full multibody state and ground elevation.
    pub fn try_restore(
        &mut self,
        snap: &MultibodyVehicleSnapshot,
        ground_m: f64,
    ) -> Result<(), BlockError> {
        self.ground.set_height_m(ground_m);
        self.inner.try_restore(snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_atmosphere::StandardAtmosphere;
    use sim_core::TICKS_PER_SECOND;

    #[test]
    fn skids_catch_disarmed_drop_without_falling_through_ground() {
        let origin = Geodetic::from_degrees(39.1582, -75.5244, 10.6);
        let period = TickSpan::from_ticks(TICKS_PER_SECOND / 400);
        let mut plant = X500MultibodyPlant::new(
            origin,
            0.0,
            period,
            UtcTime::from_unix_seconds(0.0),
            Box::new(StandardAtmosphere),
            Arc::new(BodyEllipsoid::WGS84),
            10.0,
        )
        .unwrap();
        let mut touched = false;
        for _ in 0..800 {
            plant.step_wrenches(&[]).unwrap();
            touched |= plant.in_ground_contact();
        }
        let end_geo = BodyEllipsoid::WGS84.fixed_to_geodetic(plant.output().position_ecef);
        let agl = end_geo.height_m - 10.0;
        assert!(touched, "expected landing skids to contact ground");
        assert!(
            agl > 0.08 && agl < 0.20,
            "expected resting CG near skid height ({X500_SKID_BELOW_CG_M} m), got {agl:.4} m"
        );
        assert!(
            plant.output().velocity_ecef.length() < 0.1,
            "expected settled velocity, got {:?}",
            plant.output().velocity_ecef
        );
    }
}
