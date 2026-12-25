//! What installed avionics are given to read at one step.

use glam::DQuat;
use sim_atmosphere::{AtmosphereError, AtmosphereField, AtmosphereSample};
use sim_avionics_bay::{
    AirData, Asks, HeardTraffic, InstalledAvionics, Readings, SatelliteFix, SatelliteReceiver,
    ServoReport, StandbyReadings,
};
use sim_core::{SimInstant, TickSpan, VehicleState};
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic, geodetic_to_ecef};
use sim_rf::{RadarSurface, RfScene, SceneryTerrain, SurfacePatch};
use sim_scenery::SceneryError;
use tracing::warn;

use super::{Flight, Mode};
use crate::flight::position_fix::PositionFix;
use crate::sensor_bus::{SensorErrors, sensed_specific_force};
use crate::weather_rig::SharedWeatherField;
use crate::world_surface::WorldSurfaceHandle;

/// Gas constant of dry air, J/(kg·K).
const AIR_GAS_J_KG_K: f64 = 287.052_87;

/// The simulated weather as ground stations observe it, at the hour it is held at.
struct Observed {
    field: SharedWeatherField,
    utc: UtcTime,
}

impl AtmosphereField for Observed {
    fn sample(&self, at: &Geodetic, _utc: UtcTime) -> Result<AtmosphereSample, AtmosphereError> {
        self.field.sample(at, self.utc)
    }
}

/// The ground that hides a transmitter from the antennas.
///
/// It reads the elevation surface anew for every sample. The avionics may look a height up
/// themselves while they listen, and a thread that holds the surface already can wait
/// forever when it asks for it again.
struct Terrain<'a>(&'a WorldSurfaceHandle);

impl RadarSurface for Terrain<'_> {
    fn patch(&self, at: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        SceneryTerrain(&*self.0.read()).patch(at)
    }
}

impl Flight {
    /// Steps the `avionics`, which step every `period`, on the sensors as they are now, and
    /// passes on what they ask of the aircraft.
    pub(super) fn step_avionics(&mut self, avionics: &mut dyn InstalledAvionics, period: TickSpan) {
        let utc = match self.sim_epoch().utc_at(self.now()) {
            Ok(utc) => utc,
            Err(err) => {
                warn!(%err, "the avionics missed a step: the flight has no UTC now");
                return;
            }
        };
        let truth = self.vehicle_state();
        let errors = self.sensor_errors(false).unwrap_or_default();
        // The standby instrument has sensors of its own: what the primary ones err by is
        // not in what it measures.
        let own = SensorErrors::default();
        let force = self.specific_force_frd_m_s2();
        let weather = Observed {
            field: self.weather.shared(),
            utc: self.weather.effective_utc(utc),
        };
        let air = weather.field.world();
        let terrain = Terrain(self.world_surface());
        let traffic = self.bay.heard.aged(self.now());
        let receiver = self.radio.position.as_ref().map(|set| SatelliteReceiver {
            fix: satellite_fix(set, &errors),
            satellites: set.in_view(),
        });
        let asked = avionics.step(&Readings {
            utc,
            attitude: sensed_attitude(&truth, &errors),
            rates_body_rad_s: truth.angular_rate_body + errors.rate_body_rad_s,
            receivers: receiver.as_slice(),
            specific_force_m_s2: sensed_specific_force(force, &errors),
            air: self.air(&truth, &errors),
            standby: StandbyReadings {
                motion: truth,
                specific_force_m_s2: sensed_specific_force(force, &own),
                air: self.air(&truth, &own),
            },
            airframe: &self.articulation(),
            antenna: self.listener(&truth, self.bay.runway),
            around: RfScene {
                air: air.as_ref(),
                surface: &terrain,
                emitters: self.transmitters.on_air(self.now()),
                utc: weather.utc,
            },
            traffic: &traffic,
            weather: &weather,
            servos: self.servo_report().unwrap_or_default(),
            signals: self.told(),
        });
        let asks = avionics.asks().map_or(&[][..], Asks::values);
        self.pass_on(asked, asks, period);
    }

    fn air(&self, truth: &VehicleState, errors: &SensorErrors) -> Option<AirData> {
        let air = self.air_data_of(truth, errors)?.value;
        Some(AirData {
            indicated_m_s: air.indicated_airspeed_m_s(),
            static_pa: air.static_pressure_pa,
            temperature_k: air
                .static_pressure_pa
                .map(|static_pa| static_pa / (air.density_kg_m3 * AIR_GAS_J_KG_K)),
        })
    }

    /// What the aircraft's servos tell; nothing in one that has none for avionics. In an
    /// aircraft with systems the servos are theirs.
    pub(in crate::flight) fn servo_report(&self) -> Option<ServoReport> {
        if let Some(fitted) = self.fitted() {
            return fitted.servo_report();
        }
        let Mode::Free { world, .. } = &self.mode else {
            return None;
        };
        let c172 = world.session()?.block().plant().autopilot_c172()?;
        Some(c172.servo_report())
    }
}

/// How the attitude reference finds the aircraft at `truth` lie.
fn sensed_attitude(truth: &VehicleState, errors: &SensorErrors) -> DQuat {
    let here = ecef_to_geodetic(truth.position_ecef);
    let level = DQuat::from_mat3(&LocalFrame::at(&here).ned_to_ecef());
    let sensed = truth.attitude * DQuat::from_scaled_axis(errors.attitude_body_rad);
    let east_rad = sim_indicate::magnetic_variation_rad(here).unwrap_or(0.0);
    (DQuat::from_rotation_z(-east_rad) * level.conjugate() * sensed).normalize()
}

/// The last fix of `set`, with the `errors` that it flies with.
fn satellite_fix(set: &PositionFix, errors: &SensorErrors) -> Option<SatelliteFix> {
    let (fix, solution) = set.fix()?;
    let there = ecef_to_geodetic(fix.state.position_ecef);
    let frame = LocalFrame::at(&there);
    let off = frame.ned_to_ecef() * errors.position_ned_m;
    let velocity = frame.ecef_to_ned_vector(fix.state.velocity_ecef);
    Some(SatelliteFix {
        at: fix.at,
        position: ecef_to_geodetic(geodetic_to_ecef(&there) + off),
        velocity_ned_m_s: velocity + errors.velocity_ned_m_s,
        accuracy: solution.accuracy,
        protection: solution.protection,
        corrected: solution.corrected,
        height_held: solution.height_held,
    })
}

/// What the traffic receiver heard, and when.
#[derive(Debug, Clone, Default)]
pub(super) struct Heard {
    pub(super) at: SimInstant,
    pub(super) traffic: Vec<HeardTraffic>,
}

impl Heard {
    /// The aircraft heard, their ages counted to `now`.
    fn aged(&self, now: SimInstant) -> Vec<HeardTraffic> {
        let since_s = if now > self.at {
            now.duration_since(self.at).as_seconds()
        } else {
            0.0
        };
        let mut traffic = self.traffic.clone();
        for other in &mut traffic {
            other.age_s += since_s;
        }
        traffic
    }
}
