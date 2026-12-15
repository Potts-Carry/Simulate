//! Optical capture is required unless a window explicitly owns a disposable preview.

use sim_geo::BodyEllipsoid;
use sim_scenario::OperatorViewportMode;

use super::CockpitRig;
use crate::flight::Flight;

/// Policy for the extra GPU slot only. Simulation exposures always run on their own clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SensorRenderPolicy {
    /// Batch rendering, recorded runs and optical navigation keep the original schedule.
    #[default]
    Required,
    /// A live window must register any reader before draining its first exposure.
    OnDemand { optical_consumer: bool },
}

impl SensorRenderPolicy {
    fn idle(self, mode: OperatorViewportMode, rewound: bool) -> bool {
        matches!(
            self,
            Self::OnDemand {
                optical_consumer: false
            }
        ) && mode != OperatorViewportMode::SensorAperture
            && !rewound
    }
}

impl CockpitRig {
    pub(crate) fn set_sensor_render_policy(&mut self, policy: SensorRenderPolicy) {
        self.presentation.sensor_policy = policy;
    }

    pub(crate) fn preview_is_idle(&self, flight: &Flight) -> bool {
        !self.presentation.has_pending_exposure()
            && self.presentation.sensor_policy.idle(
                self.supervisor.viewport_mode(),
                flight.rewind_offset_s() > 0.0,
            )
    }

    /// Online aircraft pin terrain from the last set of drawn DEM tiles. Keep streaming
    /// that world until ground residency can advance independently of the map renderer.
    pub(crate) fn can_skip_presentation(&self, flight: &Flight) -> bool {
        let needs_ground = flight.world().body() == BodyEllipsoid::WGS84
            && !flight.in_space()
            && self
                .maps
                .as_ref()
                .is_some_and(|maps| maps.uses_live_ground());
        self.preview_is_idle(flight) && !needs_ground
    }

    pub(crate) fn resume_window(&mut self) {
        self.presentation.invalidate_window();
        self.invalidate_chart();
        if let Some(maps) = self.maps.as_mut() {
            maps.invalidate_window_history();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unobserved_live_preview_can_be_elided() {
        let idle = SensorRenderPolicy::OnDemand {
            optical_consumer: false,
        };
        let reader = SensorRenderPolicy::OnDemand {
            optical_consumer: true,
        };
        for mode in [
            OperatorViewportMode::Cockpit,
            OperatorViewportMode::HudForward,
            OperatorViewportMode::Chase,
            OperatorViewportMode::ChartMap,
            OperatorViewportMode::VolumetricScene,
            OperatorViewportMode::SensorAperture,
        ] {
            assert!(!SensorRenderPolicy::default().idle(mode, false));
            assert!(!reader.idle(mode, false));
            assert!(!idle.idle(mode, true));
            assert_eq!(
                idle.idle(mode, false),
                mode != OperatorViewportMode::SensorAperture
            );
        }
    }
}
