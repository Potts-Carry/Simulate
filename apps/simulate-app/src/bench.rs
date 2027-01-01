//! A flight without a window, for a program to try its [`Equipment`] on.
//!
//! It flies the aircraft and steps its systems and the avionics as the app does, in frames
//! of the length asked for, with the tablet beside them. [`Bench::with_screen`] draws the
//! cockpit too, into pictures.

mod aircraft;
mod crew;
mod hands;
mod screen;

use std::path::Path;

use sim_avionics_bay::InstalledAvionics;
use sim_core::{ControlInputs, VehicleState};
use sim_scenario::SimTimeScale;

use crate::avionics_panel::AvionicsPanel;
use crate::camera_view::LookOffset;
use crate::efb_plan::EfbWorkspace;
use crate::efb_plan::tokens::known_place;
use crate::equipment::Equipment;
use crate::error::AppSimError;
use crate::esc_menu::HubCatalog;
use crate::flight::{Flight, SpawnMode};
use crate::map_rig::ScenerySource;
use crate::panel_desk::PanelDesk;
use screen::Screen;

/// The aircraft on the bench until another is taken.
const AIRCRAFT: &str = "c172s";

/// An aircraft in flight with the equipment to try, and the tablet beside it: the Cessna
/// 172 until [`Bench::take_aircraft`] puts another on the bench.
pub struct Bench {
    pub(crate) flight: Flight,
    pub(crate) desk: PanelDesk,
    pub(crate) tablet: EfbWorkspace,
    catalog: HubCatalog,
    pub(crate) screen: Option<Screen>,
    look: LookOffset,
}

/// What the avionics on the bench bring that the drawn cockpit has no place for, each by its
/// unit and its name on it with a dot between.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unplaced {
    /// The keys and knobs that no hand reaches there. The set still reads them, at rest.
    pub controls: Vec<String>,
    /// The lamps that are seen nowhere.
    pub lamps: Vec<String>,
}

/// Why the simulator could not go on.
#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    /// The flight, the cockpit or a picture of it failed.
    #[error(transparent)]
    Simulator(#[from] AppSimError),
    /// The simulator's database lacks an airport that was asked for.
    #[error("the simulator's database has no airport {code}")]
    NoAirport {
        /// What it was called.
        code: String,
    },
    /// The simulator has no aircraft whose package has the id that was asked for.
    #[error("the simulator has no aircraft {id}")]
    NoAircraft {
        /// The id asked for.
        id: String,
    },
    /// The aircraft on the bench has no systems, so there is no cockpit to work.
    #[error("the aircraft {id} has no systems")]
    NoSystems {
        /// The id of its package.
        id: String,
    },
}

impl Bench {
    /// A flight in the air with `equipment` and nothing to see of it.
    ///
    /// # Errors
    ///
    /// Returns why the flight could not begin.
    pub fn new(equipment: Equipment) -> Result<Self, BenchError> {
        Self::around(Flight::new()?, equipment, None)
    }

    /// The same drawn in a window of `size_px` that is on no screen; `None` on a computer
    /// without a graphics device for it.
    ///
    /// # Errors
    ///
    /// Returns why the flight could not begin or the cockpit could not be built.
    pub fn with_screen(
        equipment: Equipment,
        size_px: [u32; 2],
    ) -> Result<Option<Self>, BenchError> {
        Self::over(ScenerySource::from_environment(), equipment, size_px)
    }

    /// The same over the ground of `scenery`.
    pub(crate) fn over(
        scenery: ScenerySource,
        equipment: Equipment,
        size_px: [u32; 2],
    ) -> Result<Option<Self>, BenchError> {
        let Some((screen, surface)) = Screen::new(scenery, size_px)? else {
            return Ok(None);
        };
        let flight = Flight::with_surface(surface)?;
        Self::around(flight, equipment, Some(screen)).map(Some)
    }

    fn around(
        mut flight: Flight,
        equipment: Equipment,
        mut screen: Option<Screen>,
    ) -> Result<Self, BenchError> {
        let mut desk = PanelDesk::new(equipment, &mut flight)?;
        if let Some(screen) = &mut screen {
            screen.rig.install_panels(desk.take_panels());
        }
        Ok(Self {
            flight,
            desk,
            tablet: EfbWorkspace::default(),
            catalog: HubCatalog::with_global_airports(),
            screen,
            look: LookOffset::default(),
        })
    }

    /// Gives the aircraft another livery, in flight as well.
    ///
    /// # Errors
    ///
    /// Returns why there is no such livery.
    pub fn wear(&mut self, livery: &str) -> Result<(), BenchError> {
        let aircraft = self.aircraft().to_owned();
        let liveries = self.flight.liveries_mut();
        liveries.select_livery(&aircraft, livery)?;
        Ok(())
    }

    /// Begins the flight again.
    ///
    /// # Errors
    ///
    /// Returns why it could not begin.
    pub fn restart(&mut self) -> Result<(), BenchError> {
        Ok(self.flight.restart()?)
    }

    /// Begins a flight on the first runway of the airport called `code`.
    ///
    /// # Errors
    ///
    /// Returns why it could not begin, or that there is no such airport.
    pub fn stand_at(&mut self, code: &str) -> Result<(), BenchError> {
        self.spawn_at(code, SpawnMode::Threshold)
    }

    /// Starts cold and dark at the airport ramp, using the normal flight setup.
    ///
    /// # Errors
    ///
    /// Returns why it could not begin, or that there is no such airport.
    pub fn park_at(&mut self, code: &str) -> Result<(), BenchError> {
        self.spawn_at(code, SpawnMode::Ramp)
    }

    fn spawn_at(&mut self, code: &str, start: SpawnMode) -> Result<(), BenchError> {
        let airports = sim_scenery::builtin_airport_database();
        let Some((_, airport)) = airports.by_code(code) else {
            return Err(BenchError::NoAirport {
                code: code.to_owned(),
            });
        };
        Ok(self.flight.spawn_at_airport_record(airport, 0, start)?)
    }

    /// Flies `seconds` in frames of `frame_s` with `controls` held.
    ///
    /// # Errors
    ///
    /// Returns why the flight model stopped.
    pub fn fly(
        &mut self,
        seconds: f64,
        frame_s: f64,
        controls: ControlInputs,
    ) -> Result<(), BenchError> {
        for _ in 0..(seconds / frame_s).round() as u32 {
            self.attend();
            let real = SimTimeScale::RealTime;
            self.flight.advance_by(frame_s, controls, real)?;
        }
        Ok(())
    }

    /// One frame of all that passes between the avionics, their panel and the tablet, in
    /// which no time goes by.
    pub fn attend(&mut self) {
        let rig = self.screen.as_mut().map(|screen| &mut screen.rig);
        let tablet = (&mut self.tablet, &self.catalog);
        self.desk.step(&mut self.flight, rig, tablet);
        let tablet = (&mut self.tablet, &self.catalog);
        self.desk.hand_autopilot_over(&mut self.flight, tablet);
    }

    /// Takes the flight back by about `seconds`, and returns by how many it did.
    ///
    /// # Errors
    ///
    /// Returns why a part of the flight could not go back.
    pub fn rewind(&mut self, seconds: f64) -> Result<f64, BenchError> {
        Ok(self.flight.rewind_by_seconds(seconds)?)
    }

    /// Takes the flight back to the oldest moment it remembers.
    ///
    /// # Errors
    ///
    /// Returns why a part of the flight could not go back.
    pub fn rewind_fully(&mut self) -> Result<(), BenchError> {
        self.flight.scrub_to_fraction(0.0)?;
        Ok(())
    }

    /// How the aircraft moves in truth.
    #[must_use]
    pub fn vehicle_state(&self) -> VehicleState {
        self.flight.vehicle_state()
    }

    /// Height above the terrain under the displayed vehicle, in metres, where known.
    #[must_use]
    pub fn clearance_m(&self) -> Option<f64> {
        let state = self.flight.display_vehicle_state();
        let height = sim_geo::ecef_to_geodetic(state.position_ecef).height_m;
        self.flight
            .display_ground_height_m()
            .map(|ground| height - ground)
    }

    /// The avionics installed in the aircraft.
    #[must_use]
    pub fn avionics(&self) -> Option<&dyn InstalledAvionics> {
        self.flight.avionics()
    }

    /// The avionics installed in the aircraft, to work them.
    pub fn avionics_mut(&mut self) -> Option<&mut dyn InstalledAvionics> {
        self.flight.avionics_mut()
    }

    /// The controls and the lamps of the avionics installed that the cockpit of the aircraft
    /// has no place for, the same that the log warns of when the set is switched on. An
    /// aircraft without a drawn cockpit has a place for none. A cockpit that has them all
    /// gives two empty lists, which a maker of avionics can test for. After
    /// [`wear`](Self::wear) it tells of the new set from the next step of the flight on.
    #[must_use]
    pub fn unplaced(&self) -> Unplaced {
        Unplaced {
            controls: self.flight.unplaced_controls(),
            lamps: self.flight.unplaced_lamps(),
        }
    }

    /// The panel of the avionics installed in the aircraft, drawn or not.
    pub fn panel(&mut self) -> Option<&mut dyn AvionicsPanel> {
        let rig = self.screen.as_mut().map(|screen| &mut screen.rig);
        self.desk.panels(rig).of(&self.flight)
    }

    /// Enters the route through the points called `idents` on the tablet, leaving out what
    /// it does not know.
    pub fn enter_on_tablet(&mut self, idents: &[&str]) {
        self.tablet.tokens.clear();
        for ident in idents {
            let id = self.tablet.alloc_fix_id();
            let token = known_place(ident, id, &self.catalog);
            self.tablet.tokens.extend(token);
        }
    }

    /// The names of the points of the tablet's route.
    #[must_use]
    pub fn tablet_route(&self) -> Vec<String> {
        let tokens = self.tablet.tokens.iter();
        tokens.map(|token| token.ident()).collect()
    }

    /// Engages the tablet's autopilot.
    pub fn engage_on_tablet(&mut self) {
        self.tablet.autopilot.engage();
    }

    /// Whether the tablet's autopilot flies.
    #[must_use]
    pub const fn tablet_flies(&self) -> bool {
        self.tablet.autopilot.is_engaged()
    }

    /// Gives the panel its next size.
    pub fn next_panel_size(&mut self) {
        if let Some(panel) = self.panel() {
            panel.next_size();
        }
    }

    /// Turns the pilot's head `right_deg` and `up_deg` away from straight ahead, as far as
    /// the app lets it turn. The frames drawn from then on show what is there. An angle that
    /// is no number counts as straight ahead.
    pub fn look(&mut self, right_deg: f64, up_deg: f64) {
        self.look = LookOffset::default();
        self.look.nudge(right_deg.to_radians(), up_deg.to_radians());
    }

    /// Draws the cockpit `frames` times, between which tiles arrive and no time goes by in
    /// the flight. Without a screen it does nothing.
    ///
    /// # Errors
    ///
    /// Returns why it could not be drawn.
    pub fn draw_blocking(&mut self, frames: usize) -> Result<(), BenchError> {
        for _ in 0..frames {
            self.attend();
            if let Some(screen) = &mut self.screen {
                screen.draw_blocking(&self.flight, self.look)?;
            }
        }
        Ok(())
    }

    /// Saves the cockpit as it was last drawn in `file`. Without a screen it does nothing.
    ///
    /// # Errors
    ///
    /// Returns why it could not be saved. It is refused while the cockpit shows imagery that
    /// may only be looked at.
    pub fn save_picture_blocking(&self, file: &Path) -> Result<(), BenchError> {
        if let Some(screen) = &self.screen {
            screen.save_blocking(&self.flight, file)?;
        }
        Ok(())
    }

    /// Takes the power from the avionics, as closing the app does.
    pub fn close(mut self) {
        let rig = self.screen.as_mut().map(|screen| &mut screen.rig);
        self.desk.switch_off(&mut self.flight, rig);
    }
}
