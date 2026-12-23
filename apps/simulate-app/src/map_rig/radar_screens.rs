//! The storm radars' pictures on the ownship's screens.

use std::ops::Range;

use sim_core::{SimInstant, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim_maplibre::{LIVE_FACE_BAND_PX, LIVE_FACE_PX};
use sim_radar::{PpiScreen, PpiStyle, RadarError, ScopeUp, TailScreen, TailView};

use super::{MapFrameInput, MapLibreRig};
use crate::error::AppSimError;

#[cfg(test)]
mod tests;

/// Name the lower-fuselage radar's scope faces carry.
const SCOPE_FACE: &str = "weather_radar_ppi";
/// Name the tail radar's console face carries.
const CONSOLE_FACE: &str = "doppler_tdr_console";
/// Longest step between frames that still reads as a moving picture, seconds.
const CUT_S: f64 = 0.5;

/// Walks down a picture that is redrawn a band at a time.
#[derive(Default)]
struct Bands {
    next_row: u32,
}

impl Bands {
    /// The rows to draw now: the next band, or the whole picture when time was cut.
    fn next(&mut self, cut: bool) -> Range<u32> {
        let (first, count) = if cut {
            (0, LIVE_FACE_PX)
        } else {
            (self.next_row, LIVE_FACE_BAND_PX)
        };
        self.next_row = (first + count) % LIVE_FACE_PX;
        first..first + count
    }
}

/// One picture for each kind of radar screen aboard, however many show it.
pub(super) struct RadarScreens {
    scope: PpiScreen,
    scope_bands: Bands,
    console: TailScreen,
    console_bands: Bands,
    /// The console changes a sweep at a time, slower than the scope, and gets a band
    /// every other frame.
    console_due: bool,
    drawn_at: Option<SimInstant>,
}

impl RadarScreens {
    fn new() -> Result<Self, RadarError> {
        Ok(Self {
            scope: PpiScreen::new(PpiStyle {
                size_px: LIVE_FACE_PX,
                ..PpiStyle::default()
            })?,
            scope_bands: Bands::default(),
            console: TailScreen::new(LIVE_FACE_PX)?,
            console_bands: Bands::default(),
            console_due: false,
            drawn_at: None,
        })
    }

    /// Rows of the scope and of the console to draw for the frame at `at`.
    fn rows(&mut self, at: SimInstant) -> (Range<u32>, Option<Range<u32>>) {
        let flows = self
            .drawn_at
            .replace(at)
            .is_some_and(|last| at >= last && at.duration_since(last).as_seconds() <= CUT_S);
        self.console_due = !flows || !self.console_due;
        (
            self.scope_bands.next(!flows),
            self.console_due.then(|| self.console_bands.next(!flows)),
        )
    }
}

fn view_of(vehicle: &VehicleState) -> TailView {
    let position = ecef_to_geodetic(vehicle.position_ecef);
    let nose = LocalFrame::at(&position).ecef_to_ned_vector(vehicle.attitude * glam::DVec3::X);
    TailView {
        position,
        heading_deg: nose.y.atan2(nose.x).to_degrees(),
    }
}

impl MapLibreRig {
    /// Shows the ownship's storm radars on each of their screens it has: the scope nose up,
    /// the console level across the flight path.
    pub(super) fn show_radar_screens(
        &mut self,
        input: &MapFrameInput<'_>,
    ) -> Result<(), AppSimError> {
        let Some(radars) = input.storm_radars else {
            self.radar_screens = None;
            return Ok(());
        };
        let mut screens = match self.radar_screens.take() {
            Some(screens) => screens,
            None => RadarScreens::new()?,
        };
        let view = view_of(&input.vehicle);
        let (scope, console) = screens.rows(input.timestamp);
        let first = scope.start;
        let up = ScopeUp::Heading(view.heading_deg);
        let rgba = screens.scope.draw_rows(&radars.lower_fuselage, up, scope);
        self.truth.redraw_ownship_face(SCOPE_FACE, first, rgba)?;
        if let Some(rows) = console {
            let first = rows.start;
            let rgba = screens.console.draw_rows(&radars.tail, &view, rows);
            self.truth.redraw_ownship_face(CONSOLE_FACE, first, rgba)?;
        }
        self.radar_screens = Some(screens);
        Ok(())
    }
}
