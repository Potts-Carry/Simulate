//! The pictures of installed avionics on the screens in the drawn flight deck.

use std::collections::BTreeMap;

use glam::DVec3;
use sim_cockpit_3d::Glass;
use sim_core::SimInstant;
use sim_maplibre::SlotCameraRole;
use sim_scenario::{OperatorViewportMode, ScenarioProfile};
use tracing::warn;

use super::aircraft::{draws_flight_deck, virtual_camera_role};
use super::{MapFrameInput, MapLibreRig};
use crate::avionics_panel::{CockpitScreen, ScreenPicture, ScreenPlace};
use crate::error::AppSimError;
use crate::supervisor_rig::SupervisorRig;

mod glass;
#[cfg(test)]
mod tests;

pub(crate) use glass::glass_of;

/// Longest time of the flight that avionics may stand still behind a lit screen, seconds.
const SILENT_S: f64 = 1.0;

/// What the panel of the aircraft flown hands over in one frame.
#[derive(Default)]
pub struct HandedScreens<'a> {
    /// Which set of avionics it is, of all that have been switched on.
    pub(crate) unit: u32,
    /// Its screens.
    pub(crate) screens: Vec<CockpitScreen<'a>>,
}

/// What a screen shows now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Dark,
    /// Dark, because the picture for it has the wrong size.
    Refused,
    Picture {
        unit: u32,
        drawing: u64,
    },
}

impl Shown {
    /// The avionics whose picture it is, if it is one.
    const fn unit(self) -> Option<u32> {
        match self {
            Self::Picture { unit, .. } => Some(unit),
            Self::Dark | Self::Refused => None,
        }
    }
}

/// The last sign of life from the avionics behind a screen.
#[derive(Clone, Copy)]
struct Pulse {
    unit: u32,
    steps: u64,
    at: SimInstant,
}

struct Screen {
    size_px: [u32; 2],
    shown: Shown,
    /// The frame it was last drawn in.
    drawn_in: u64,
    /// No camera saw it for a while, so its picture may be an old one.
    lost: bool,
    pulse: Option<Pulse>,
}

impl Screen {
    /// A screen nothing was drawn on, which is dark as the model comes.
    const fn blank(size_px: [u32; 2]) -> Self {
        Self {
            size_px,
            shown: Shown::Dark,
            drawn_in: 0,
            lost: false,
            pulse: None,
        }
    }

    /// Whether the avionics have gone on within [`SILENT_S`] before `now`.
    fn hears(&mut self, unit: u32, steps: u64, now: SimInstant) -> bool {
        let last = self
            .pulse
            .filter(|last| (last.unit, last.steps) == (unit, steps) && last.at <= now);
        let last = *self.pulse.insert(last.unwrap_or(Pulse {
            unit,
            steps,
            at: now,
        }));
        now.duration_since(last.at).as_seconds() <= SILENT_S
    }

    /// What `offer` comes to on the screen at `place`.
    fn wanted<'a>(
        &mut self,
        place: &ScreenPlace,
        (unit, offer): (u32, Option<&CockpitScreen<'a>>),
        now: SimInstant,
    ) -> (Shown, &'a [u8]) {
        let live = offer.filter(|offer| self.hears(unit, offer.steps, now));
        let Some(ScreenPicture::Srgb {
            size_px,
            rgba,
            drawing,
        }) = live.map(|offer| offer.picture)
        else {
            return (Shown::Dark, &[]);
        };
        if size_px == place.size_px && rgba.len() as u64 == bytes_of(size_px) {
            return (Shown::Picture { unit, drawing }, rgba);
        }
        if self.shown != Shown::Refused {
            warn!(screen = %place.name, ?size_px, bytes = rgba.len(), wanted = ?place.size_px,
                "a cockpit screen got a picture that does not fit");
        }
        (Shown::Refused, &[])
    }
}

/// What to draw on a screen that changes.
#[derive(Debug, PartialEq, Eq)]
struct Change<'a> {
    /// The place of the screen among those asked for.
    nth: usize,
    /// Its picture; `None` for a dark screen.
    rgba: Option<&'a [u8]>,
}

/// What every screen shows, by name. The scene keeps a picture when the aircraft changes, so
/// this outlives the aircraft too.
#[derive(Default)]
pub(super) struct CockpitScreens {
    screens: BTreeMap<String, Screen>,
    frame: u64,
    /// Whether the avionics were asked for pictures for this frame.
    asked: bool,
    /// Whether the crew can fly by a screen of the present aircraft.
    readable: bool,
}

impl CockpitScreens {
    /// Turns the screens at `places` to what is `handed` over for them, and returns what has
    /// to be drawn for that. Cutting a picture up takes milliseconds, so of the screens that
    /// go on from one picture to the next only the one that waited longest is among them. A
    /// screen that goes dark, comes on or was out of sight never waits.
    fn turn<'a>(
        &mut self,
        places: &[ScreenPlace],
        handed: &HandedScreens<'a>,
        now: SimInstant,
    ) -> Vec<Change<'a>> {
        self.frame = self.frame.wrapping_add(1);
        let mut changes = Vec::new();
        let mut next: Option<(u64, Shown, Change<'a>)> = None;
        for (nth, place) in places.iter().enumerate() {
            let screen = self.screens.entry(place.name.clone());
            let screen = screen.or_insert(Screen::blank(place.size_px));
            let offer = handed.screens.iter().find(|offer| offer.name == place.name);
            let (shown, rgba) = screen.wanted(place, (handed.unit, offer), now);
            let resized = std::mem::replace(&mut screen.size_px, place.size_px) != place.size_px;
            let (was, is) = (screen.shown.unit(), shown.unit());
            let rgba = is.map(|_| rgba);
            let waits = shown != screen.shown;
            let back = std::mem::take(&mut screen.lost) && is.is_some() && waits;
            if !resized && !back && was.is_some() && was == is {
                if waits && next.as_ref().is_none_or(|(at, ..)| screen.drawn_in < *at) {
                    next = Some((screen.drawn_in, shown, Change { nth, rgba }));
                }
                continue;
            }
            screen.shown = shown;
            if resized || back || was != is {
                screen.drawn_in = self.frame;
                changes.push(Change { nth, rgba });
            }
        }
        if let Some((_, shown, change)) = next {
            let name = places.get(change.nth).map(|place| place.name.as_str());
            if let Some(screen) = name.and_then(|name| self.screens.get_mut(name)) {
                screen.shown = shown;
                screen.drawn_in = self.frame;
                changes.push(change);
            }
        }
        changes
    }

    /// Notes that no camera sees the screens in this frame.
    fn lose_sight(&mut self) {
        self.readable = false;
        for screen in self.screens.values_mut() {
            screen.lost = true;
        }
    }

    /// Whether the screen `name` shows a picture.
    fn lit(&self, name: &str) -> bool {
        let screen = self.screens.get(name);
        screen.is_some_and(|screen| screen.shown.unit().is_some())
    }
}

/// Whether the window, which sees the aircraft in the role `window` in `mode`, or the
/// supervisor's camera of the role `other` is drawn the screens.
fn in_sight(mode: OperatorViewportMode, window: SlotCameraRole, other: SlotCameraRole) -> bool {
    let window_drawn = !matches!(
        mode,
        OperatorViewportMode::ChartMap | OperatorViewportMode::SensorAperture
    );
    (window_drawn && window.sees_screens()) || other.sees_screens()
}

/// The bytes of a picture with `width` by `height` pixels.
fn bytes_of([width, height]: [u32; 2]) -> u64 {
    u64::from(width) * u64::from(height) * 4
}

/// Whether the window shows all of `corners`, points in the aircraft frame of the drawn
/// model: right, forward and up from its origin.
fn in_window(input: &MapFrameInput<'_>, corners: impl Iterator<Item = DVec3>) -> bool {
    let camera = &input.otw_camera;
    let [wide, high] = input.surface_size.map(|px| f64::from(px.max(1)));
    let up = (camera.fov_y_rad / 2.0).tan();
    let across = up * wide / high;
    let to_camera = camera.pose.orientation.inverse();
    let eye = camera.pose.position_ecef - input.vehicle.position_ecef;
    let mut corners = corners.peekable();
    corners.peek().is_some()
        && corners.all(|corner| {
            let frd_m = DVec3::new(corner.y, corner.x, -corner.z);
            let from_cg = input.vehicle.attitude * (input.model_origin_from_cg_frd_m + frd_m);
            let seen = to_camera * (from_cg - eye);
            seen.z < 0.0 && seen.x.abs() <= -seen.z * across && seen.y.abs() <= -seen.z * up
        })
}

impl MapLibreRig {
    /// The live screens of the airframe drawn for ownship.
    pub(crate) fn screen_places(&self) -> Vec<ScreenPlace> {
        let asset = self.truth.active_ownship_asset();
        let screens = asset.iter().flat_map(|asset| asset.live_screens());
        screens
            .map(|(name, size_px)| ScreenPlace {
                name: name.to_owned(),
                size_px,
            })
            .collect()
    }

    /// The same screens, each with its glass in the aircraft frame of the drawn model.
    pub(crate) fn screen_glasses(&self) -> Vec<(ScreenPlace, Glass)> {
        let Some(asset) = self.truth.active_ownship_asset() else {
            return Vec::new();
        };
        let places = self.screen_places().into_iter();
        places
            .filter_map(|place| Some((glass_of(&asset, &place.name)?, place)))
            .map(|(glass, place)| (place, glass))
            .collect()
    }

    /// Whether the crew can fly by a screen of the flight deck last drawn: one with the
    /// primary flight display on it lies whole within the window.
    pub(crate) const fn reads_cockpit_screens(&self) -> bool {
        self.cockpit_screens.readable
    }

    /// Notes that the flight deck was not drawn, so nobody can read its screens.
    pub(crate) const fn lose_cockpit_screens(&mut self) {
        self.cockpit_screens.readable = false;
    }

    /// Whether the avionics have to draw for the screens in the coming frame: whether one of
    /// its cameras sees them.
    pub(crate) fn ask_for_screens(
        &mut self,
        supervisor: &SupervisorRig,
        profile: Option<ScenarioProfile>,
        show_cockpit_interior: bool,
    ) -> bool {
        let asked = self.sees_screens(supervisor, profile, show_cockpit_interior);
        self.cockpit_screens.asked = asked;
        asked
    }

    fn sees_screens(
        &self,
        supervisor: &SupervisorRig,
        profile: Option<ScenarioProfile>,
        show_cockpit_interior: bool,
    ) -> bool {
        let mode = supervisor.viewport_mode();
        let window = self.window_role_in(mode, show_cockpit_interior);
        let (_, other) = supervisor.active_virtual_camera_on_body(profile);
        in_sight(mode, window, virtual_camera_role(&other))
    }

    /// Puts what the avionics hand over on the screens of the ownship's flight deck, and
    /// darkens the others. A changed screen shows with the next fresh drawing of the world,
    /// which is at most a thirtieth of a second away. Leaves the screens alone while no
    /// camera sees them; one that comes back into sight is drawn first.
    pub(super) fn show_cockpit_screens(
        &mut self,
        input: &MapFrameInput<'_>,
    ) -> Result<(), AppSimError> {
        let asked = self.cockpit_screens.asked;
        if !asked
            && !self.sees_screens(input.supervisor, input.profile, input.show_cockpit_interior)
        {
            self.cockpit_screens.lose_sight();
            return Ok(());
        }
        let places = self.screen_places();
        // Seen after all: dark for this frame is better than an old picture.
        let nothing = HandedScreens::default();
        let handed = if asked {
            &input.cockpit_screens
        } else {
            &nothing
        };
        for change in self.cockpit_screens.turn(&places, handed, input.timestamp) {
            let Some(place) = places.get(change.nth) else {
                continue;
            };
            let black;
            let rgba = match change.rgba {
                Some(rgba) => rgba,
                None => {
                    black = vec![0; usize::try_from(bytes_of(place.size_px)).unwrap_or(0)];
                    &black
                }
            };
            self.truth
                .redraw_ownship_screen(&place.name, place.size_px, rgba)?;
        }
        self.cockpit_screens.readable = self.primary_screen_in_window(input);
        Ok(())
    }

    /// Whether the window shows the whole of a lit screen to fly by. It asks for what is drawn
    /// of the aircraft: where the flight deck is left out, its screens are lit in vain.
    fn primary_screen_in_window(&self, input: &MapFrameInput<'_>) -> bool {
        let at_the_seat = draws_flight_deck(self.window_role(input));
        let mut primary = input.cockpit_screens.screens.iter().filter(|screen| {
            at_the_seat && screen.primary && self.cockpit_screens.lit(screen.name)
        });
        let Some(asset) = self.truth.active_ownship_asset() else {
            return false;
        };
        primary.any(|screen| in_window(input, asset.live_screen_corners(screen.name)))
    }
}
