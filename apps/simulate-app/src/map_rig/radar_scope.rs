//! The weather radar's picture on the ownship's scopes.

use sim_core::{SimInstant, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::{LIVE_FACE_BAND_PX, LIVE_FACE_PX};
use sim_radar::{PpiScreen, PpiStyle, RadarError, ScopeUp, WeatherRadar};

use super::{MapFrameInput, MapLibreRig};
use crate::error::AppSimError;

#[cfg(test)]
mod tests;

/// Name the ownship's scope faces carry.
const FACE: &str = "weather_radar_ppi";
/// Longest step between frames that still reads as a moving picture, seconds.
const CUT_S: f64 = 0.5;

/// One picture shared by every scope aboard, redrawn a band per frame.
pub(super) struct RadarScope {
    screen: PpiScreen,
    next_row: u32,
    drawn_at: Option<SimInstant>,
}

impl RadarScope {
    fn new() -> Result<Self, RadarError> {
        Ok(Self {
            screen: PpiScreen::new(PpiStyle {
                size_px: LIVE_FACE_PX,
                ..PpiStyle::default()
            })?,
            next_row: 0,
            drawn_at: None,
        })
    }

    /// The rows to show at `at` and the first one's number: the next band, or the whole
    /// picture when time was cut.
    fn rows(&mut self, radar: &WeatherRadar, up: ScopeUp, at: SimInstant) -> (u32, &[u8]) {
        let flows = self
            .drawn_at
            .replace(at)
            .is_some_and(|last| at >= last && at.duration_since(last).as_seconds() <= CUT_S);
        let (first, count) = if flows {
            (self.next_row, LIVE_FACE_BAND_PX)
        } else {
            (0, LIVE_FACE_PX)
        };
        self.next_row = (first + count) % LIVE_FACE_PX;
        (
            first,
            self.screen.draw_rows(radar, up, first..first + count),
        )
    }
}

fn heading_deg(vehicle: &VehicleState) -> f64 {
    let frame = LocalFrame::at(&ecef_to_geodetic(vehicle.position_ecef));
    let nose = frame.ecef_to_ned_vector(vehicle.attitude * glam::DVec3::X);
    nose.y.atan2(nose.x).to_degrees()
}

impl MapLibreRig {
    /// Shows the ownship's weather radar, nose up, on each scope face it has.
    pub(super) fn show_radar_scope(
        &mut self,
        input: &MapFrameInput<'_>,
    ) -> Result<(), AppSimError> {
        let Some(radar) = input.weather_radar else {
            self.radar_scope = None;
            return Ok(());
        };
        let mut scope = match self.radar_scope.take() {
            Some(scope) => scope,
            None => RadarScope::new()?,
        };
        let up = ScopeUp::Heading(heading_deg(&input.vehicle));
        let (first, rgba) = scope.rows(radar, up, input.timestamp);
        self.truth.redraw_ownship_face(FACE, first, rgba)?;
        self.radar_scope = Some(scope);
        Ok(())
    }
}
