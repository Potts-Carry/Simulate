//! Loading and validating an aircraft package's optional 3D cockpit manifest.

use std::sync::Arc;

use sim_aircraft_systems::{Cockpit, Positions};
use sim_cockpit_3d::{CONTROLS_ASSET_PATH, CockpitScene};
use tracing::{info, warn};

use super::Flight;

/// Validated 3D cockpit scene for the active flight, if the aircraft ships one.
#[derive(Default)]
pub(super) struct LoadedCockpit3d {
    scene: Option<Arc<CockpitScene>>,
    generation: u32,
}

impl Flight {
    /// Loads and validates `cockpit/controls.json` from the active aircraft's package
    /// against its fitted cockpit inventory. Aircraft without one (or whose manifest is
    /// refused) keep `scene = None` and run exactly as before.
    pub(super) fn reload_cockpit_3d(&mut self) {
        let loaded = (|| -> Option<(String, Arc<CockpitScene>)> {
            let fitted = self.fitted()?;
            let vehicle = self.free_vehicle()?;
            let aircraft_id = self.vehicle_aircraft_id(vehicle)?;
            let variant = self.liveries.variant(aircraft_id)?;
            let bytes = variant.package.asset(CONTROLS_ASSET_PATH)?;
            let json = match std::str::from_utf8(bytes) {
                Ok(text) => text,
                Err(error) => {
                    warn!(
                        aircraft = aircraft_id,
                        %error,
                        "3D cockpit controls are not valid UTF-8; falling back to static cockpit"
                    );
                    return None;
                }
            };
            match CockpitScene::from_json(json, fitted.cockpit()) {
                Ok(scene) => Some((aircraft_id.to_owned(), Arc::new(scene))),
                Err(error) => {
                    warn!(
                        aircraft = aircraft_id,
                        %error,
                        "3D cockpit controls refused; falling back to static cockpit"
                    );
                    None
                }
            }
        })();
        if let Some((aircraft_id, scene)) = loaded {
            info!(
                aircraft = %aircraft_id,
                controls = scene.control_count(),
                "loaded 3D cockpit controls"
            );
            self.cockpit_3d.scene = Some(scene);
        } else {
            self.cockpit_3d.scene = None;
        }
        self.cockpit_3d.generation = self.cockpit_3d.generation.wrapping_add(1);
    }

    /// The validated 3D cockpit scene for the active flight, when the package ships one.
    #[must_use]
    pub fn cockpit_3d_scene(&self) -> Option<&Arc<CockpitScene>> {
        self.cockpit_3d.scene.as_ref()
    }

    /// The active flight's fitted cockpit inventory and live control positions.
    #[must_use]
    pub fn cockpit_3d_state(&self) -> Option<(&Cockpit, &Positions)> {
        let fitted = self.fitted()?;
        Some((fitted.cockpit(), fitted.positions()))
    }

    /// Generation bumped whenever the flight reloads its 3D cockpit scene.
    #[must_use]
    pub const fn cockpit_3d_generation(&self) -> u32 {
        self.cockpit_3d.generation
    }
}
