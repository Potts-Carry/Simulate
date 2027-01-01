//! What one frame of every map is drawn from.

use sim_core::{AirframeArticulation, SensorExposureEvent, SimInstant, VehicleState};
use sim_maplibre::SlotCameraRole;
use sim_render::Camera;
use sim_scenario::ScenarioProfile;

use crate::sky_rig::SkyFrame;
use crate::supervisor_rig::SupervisorRig;
use crate::vehicles::{FreeFlightVehicle, SteeredFix};

/// Inputs driving one frame of every map.
pub struct MapFrameInput<'a> {
    /// Window swapchain `[width, height]` in physical pixels.
    pub surface_size: [u32; 2],
    /// Try to refresh the flight instruments over the last completed window scene.
    pub retain_scenery: bool,
    /// Start the next world draw without reprojecting a previous presentation session.
    pub reset_scenery_history: bool,
    /// Pixel budget for the 3D view, independent of the display and sensor.
    pub scenery_pixels: u64,
    /// Current simulation clock instant.
    pub timestamp: SimInstant,
    /// Active scripted scenario profile (`None` in free flight).
    pub profile: Option<ScenarioProfile>,
    /// Free-flight plant flying now (`None` in a scripted scenario).
    pub active_vehicle: Option<FreeFlightVehicle>,
    /// Display-interpolated truth: the physical scene's ownship.
    pub vehicle: VehicleState,
    /// Body FRD metres from `vehicle`'s position (its CG) to its drawn model's origin.
    pub model_origin_from_cg_frd_m: glam::DVec3,
    /// Ellipsoidal ground height under ownship, which receives its sun shadow.
    pub ground_m: Option<f64>,
    /// Display-interpolated navigation solution of the vehicle's own instruments.
    pub estimated_vehicle: VehicleState,
    /// The steered navigator's fix on the real chain: the moving maps' ownship position.
    pub steered: Option<SteeredFix>,
    /// Requested optical exposures, oldest first. The slot renders the newest at
    /// its exact instant and truth state. An idle preview supplies an empty slice.
    pub sensor_exposures: &'a [SensorExposureEvent],
    /// Additional views submitted this frame. An unused registered slot is idle.
    pub extra_camera_slots: &'a [(sim_maplibre::ViewSlotId, sim_maplibre::ConformalFrameStamp)],
    /// The ownship's storm radars, shown on its screens.
    pub storm_radars: Option<&'a crate::flight::StormRadars>,
    /// What the installed avionics show on the screens of the ownship's flight deck.
    pub cockpit_screens: super::HandedScreens<'a>,
    /// The lamps that they light on it.
    pub cockpit_lamps: crate::flight::LitLamps<'a>,
    /// Ownship control surfaces, propeller, gear, and lights.
    pub articulation: AirframeArticulation,
    /// Active window camera in `sim-render` convention.
    pub otw_camera: Camera,
    /// The same camera with the head straight ahead, however it is turned in `otw_camera`.
    /// `None` where nobody asks what the crew sees of its screens.
    pub ahead_camera: Option<Camera>,
    /// Sun, Moon, stars, and twilight for the scene and relief lighting.
    pub sky: &'a SkyFrame<'a>,
    /// Supervisor holding OSM airport diagrams, virtual camera presets, and surveillance belief.
    pub supervisor: &'a SupervisorRig,
    /// Whether the 3D cockpit airframe is shown in `OperatorViewportMode::Cockpit`.
    pub show_cockpit_interior: bool,
    /// Optional explicit per-tail OpenUSD ownship livery override (`(aircraft_id, livery_id, gen)`).
    pub ownship_livery_override: Option<crate::livery_session::OwnshipLiveryRef<'a>>,
    /// Something else is drawn where the instrument dock's maps would be seen.
    pub dock_covered: bool,
    /// Evaluated non-player ground and flying aircraft for `TruthSceneMap`.
    pub npcs: Vec<crate::npc_fleet::EvaluatedNpc>,
    /// Pre-evaluated per-group runway lighting levels (`None` falls back to automatic gating).
    pub runway_lights: Option<sim_scenery::RunwayLightGroupLevels>,
}

impl MapFrameInput<'_> {
    pub(super) fn apply_runway_lighting(
        &self,
        truth: &mut sim_maplibre::TruthSceneMap,
        runway: Option<&sim_scenery::LandingRunwayGeometry>,
    ) {
        if let Some(levels) = self.runway_lights {
            truth.set_weather_runway_lighting(runway, levels);
        } else {
            truth.set_weather_runway(runway);
        }
    }
}

impl super::MapLibreRig {
    pub(crate) fn uses_live_ground(&self) -> bool {
        self.live_ground.is_some()
    }

    /// Only offline scenery has a ground model independent of drawn DEM tiles.
    pub(crate) fn catalog_backed(&self) -> bool {
        self.catalog.is_some() && self.live_ground.is_none()
    }

    pub(crate) fn invalidate_window_history(&mut self) {
        self.truth.invalidate_window_history();
    }

    pub(super) fn retain_window(&mut self, input: &MapFrameInput<'_>) -> bool {
        if !input.retain_scenery || self.truth.last_otw_stamp().is_none() {
            return false;
        }
        let role = self.window_role(input);
        role == SlotCameraRole::HudForward
            || self
                .truth
                .refresh_dials(role, input.articulation.instrument_needles)
    }
}
