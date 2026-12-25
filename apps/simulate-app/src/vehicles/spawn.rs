//! Where and how each free-flight plant starts: in flight over a field, or at rest on
//! the ground.

use sim_core::{EngineStartMode, KinematicModel, VehicleState};
use sim_geo::{Geodetic, UtcTime};
use sim_pack::{
    builtin_c172p_package, builtin_c172s_package, builtin_longitude_package, builtin_p38g_package,
    builtin_wp3d_package,
};

use super::autopilot_c172::AutopilotC172;
use super::aviate_rigs::{
    build_aviate_fixed_wing, build_aviate_x500, build_aviate_x500_with_ground,
};
use super::jsbsim::{build_jsbsim_parked, build_jsbsim_plant};
use super::longitude;
use super::{
    FBW_GROUND_FALLBACK_AGL_M, FreeFlightPlant, FreeFlightVehicle, KINEMATIC_PARKED_HEIGHT_M,
    P38G_STATIC_PITCH_RAD, PageFeed, WP3D_STATIC_PITCH_RAD, X500_AIRBORNE_HOVER_AGL_M,
    X500_GROUND_HOVER_M, chain_rig, p38g_gear_height_m, wp3d_gear_height_m,
};
use crate::error::AppSimError;
use crate::supervisor_rig::{DELAWARE_RUNWAY_BEARING_RAD, default_delaware_spawn};
use crate::weather_rig::SharedWeatherField;

impl FreeFlightPlant {
    /// Instantiates `vehicle` over the Delaware corridor runway alignment at `utc` with `weather`.
    pub fn new_with_weather(
        vehicle: FreeFlightVehicle,
        utc: UtcTime,
        weather: &SharedWeatherField,
    ) -> Result<Self, AppSimError> {
        Self::new_at_with_weather(
            vehicle,
            default_delaware_spawn(),
            DELAWARE_RUNWAY_BEARING_RAD,
            8.5,
            utc,
            weather,
        )
    }

    /// Instantiates `vehicle` at `spawn` (`heading_rad`, `field_elev_m`) at `utc`.
    #[cfg(test)]
    pub fn new_at(
        vehicle: FreeFlightVehicle,
        spawn: Geodetic,
        heading_rad: f64,
        field_elev_m: f64,
        utc: UtcTime,
    ) -> Result<Self, AppSimError> {
        Self::new_at_with_weather(
            vehicle,
            spawn,
            heading_rad,
            field_elev_m,
            utc,
            &SharedWeatherField::default(),
        )
    }

    /// Instantiates `vehicle` at `spawn` (`heading_rad`, `field_elev_m`, `utc`) with `weather`.
    pub fn new_at_with_weather(
        vehicle: FreeFlightVehicle,
        spawn: Geodetic,
        heading_rad: f64,
        field_elev_m: f64,
        utc: UtcTime,
        weather: &SharedWeatherField,
    ) -> Result<Self, AppSimError> {
        match vehicle {
            FreeFlightVehicle::JsbsimC172 | FreeFlightVehicle::JsbsimC172p => {
                let (pkg, speed_m_s) = if vehicle == FreeFlightVehicle::JsbsimC172p {
                    (builtin_c172p_package(), 50.0)
                } else {
                    (builtin_c172s_package(), 52.0)
                };
                let pkg = pkg.map_err(sim_scenario::ScenarioError::from)?;
                Ok(Self::C172Autopilot(Box::new(AutopilotC172::in_flight(
                    &pkg,
                    spawn,
                    heading_rad,
                    speed_m_s,
                    field_elev_m,
                    utc,
                    weather,
                )?)))
            }
            FreeFlightVehicle::JsbsimP38g => {
                let pkg = builtin_p38g_package().map_err(sim_scenario::ScenarioError::from)?;
                build_jsbsim_plant(&pkg, spawn, heading_rad, 95.0, field_elev_m)
            }
            FreeFlightVehicle::JsbsimWp3d => {
                let pkg = builtin_wp3d_package().map_err(sim_scenario::ScenarioError::from)?;
                build_jsbsim_plant(&pkg, spawn, heading_rad, 115.0, field_elev_m)
            }
            FreeFlightVehicle::JsbsimLongitude => {
                let pkg = builtin_longitude_package().map_err(sim_scenario::ScenarioError::from)?;
                build_jsbsim_plant(
                    &pkg,
                    spawn,
                    heading_rad,
                    longitude::SPAWN_SPEED_M_S,
                    field_elev_m,
                )
            }
            FreeFlightVehicle::AviateX500Direct => {
                let hover_spawn = Geodetic {
                    height_m: field_elev_m + X500_AIRBORNE_HOVER_AGL_M,
                    ..spawn
                };
                Ok(Self::AviateX500(Box::new(build_aviate_x500(
                    hover_spawn,
                    heading_rad,
                    weather,
                )?)))
            }
            FreeFlightVehicle::AviateFixedWingDirect => Ok(Self::AviateFixedWing(Box::new(
                build_aviate_fixed_wing(spawn, heading_rad, field_elev_m)?,
            ))),
            FreeFlightVehicle::C172Mission => Self::on_first_link(),
            FreeFlightVehicle::Kinematic => Ok(Self::Kinematic(KinematicModel::new(
                VehicleState::level_flight(&spawn, heading_rad, 55.0),
            ))),
            FreeFlightVehicle::External(_) => Err(sim_scenario::ScenarioError::Unsupported {
                detail: "external plugin vehicle requires LiverySession context",
            }
            .into()),
        }
    }

    /// The C172 a link's page flies, drawn from what the page publishes.
    #[must_use]
    pub fn page_mission(feed: PageFeed) -> Self {
        Self::C172Mission(Box::new(chain_rig::page_chain_rig(feed)))
    }

    /// The C172 at the first link's start, wherever the spawn was: the link states where
    /// the flight begins.
    fn on_first_link() -> Result<Self, AppSimError> {
        Ok(Self::C172Mission(chain_rig::build_chain_rig()?))
    }

    /// Instantiates `vehicle` at rest on the ground at `spawn` at `utc`.
    #[cfg(test)]
    pub fn new_on_ground(
        vehicle: FreeFlightVehicle,
        spawn: Geodetic,
        heading_rad: f64,
        cold: bool,
        utc: UtcTime,
    ) -> Result<Self, AppSimError> {
        Self::new_on_ground_with_weather(
            vehicle,
            spawn,
            heading_rad,
            cold,
            utc,
            &SharedWeatherField::default(),
        )
    }

    /// Instantiates `vehicle` at rest on the ground at `spawn` with live `weather`.
    pub fn new_on_ground_with_weather(
        vehicle: FreeFlightVehicle,
        spawn: Geodetic,
        heading_rad: f64,
        cold: bool,
        utc: UtcTime,
        weather: &SharedWeatherField,
    ) -> Result<Self, AppSimError> {
        let engine = if cold {
            EngineStartMode::ColdAndDark
        } else {
            EngineStartMode::Running
        };
        let ground_m = spawn.height_m;
        match vehicle {
            FreeFlightVehicle::JsbsimC172 | FreeFlightVehicle::JsbsimC172p => {
                let pkg = if vehicle == FreeFlightVehicle::JsbsimC172p {
                    builtin_c172p_package()
                } else {
                    builtin_c172s_package()
                }
                .map_err(sim_scenario::ScenarioError::from)?;
                Ok(Self::C172Autopilot(Box::new(AutopilotC172::parked(
                    &pkg,
                    spawn,
                    heading_rad,
                    engine,
                    utc,
                    weather,
                )?)))
            }
            FreeFlightVehicle::JsbsimP38g | FreeFlightVehicle::JsbsimWp3d => {
                spawn_parked_warbird_or_orion(vehicle, spawn, heading_rad, engine)
            }
            FreeFlightVehicle::JsbsimLongitude => {
                let pkg = builtin_longitude_package().map_err(sim_scenario::ScenarioError::from)?;
                let up = longitude::GEAR_HEIGHT_M;
                build_jsbsim_parked(&pkg, spawn, heading_rad, engine, up, 0.0)
            }
            FreeFlightVehicle::AviateX500Direct => {
                let mut at = spawn;
                at.height_m = ground_m + X500_GROUND_HOVER_M;
                let rig = build_aviate_x500_with_ground(at, heading_rad, Some(ground_m), weather)?;
                Ok(Self::AviateX500(Box::new(rig)))
            }
            FreeFlightVehicle::C172Mission => Self::on_first_link(),
            FreeFlightVehicle::AviateFixedWingDirect => Self::new_at_with_weather(
                vehicle,
                Geodetic {
                    height_m: ground_m + FBW_GROUND_FALLBACK_AGL_M,
                    ..spawn
                },
                heading_rad,
                ground_m,
                utc,
                weather,
            ),
            FreeFlightVehicle::Kinematic => Ok(Self::Kinematic(KinematicModel::new(
                VehicleState::level_flight(
                    &Geodetic {
                        height_m: ground_m + KINEMATIC_PARKED_HEIGHT_M,
                        ..spawn
                    },
                    heading_rad,
                    0.0,
                ),
            ))),
            FreeFlightVehicle::External(_) => Err(sim_scenario::ScenarioError::Unsupported {
                detail: "external plugin vehicle requires LiverySession context",
            }
            .into()),
        }
    }
}

fn spawn_parked_warbird_or_orion(
    vehicle: FreeFlightVehicle,
    spawn: Geodetic,
    heading_rad: f64,
    engine: EngineStartMode,
) -> Result<FreeFlightPlant, AppSimError> {
    let (pkg, gear_height_m, pitch_rad) = if vehicle == FreeFlightVehicle::JsbsimWp3d {
        (
            builtin_wp3d_package(),
            wp3d_gear_height_m(),
            WP3D_STATIC_PITCH_RAD,
        )
    } else {
        (
            builtin_p38g_package(),
            p38g_gear_height_m(),
            P38G_STATIC_PITCH_RAD,
        )
    };
    let pkg = pkg.map_err(sim_scenario::ScenarioError::from)?;
    build_jsbsim_parked(&pkg, spawn, heading_rad, engine, gear_height_m, pitch_rad)
}
