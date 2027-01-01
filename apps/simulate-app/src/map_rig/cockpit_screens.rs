//! The pictures of installed avionics on the screens in the drawn flight deck.

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use sim_cockpit_3d::Glass;
use sim_core::SimInstant;
use sim_maplibre::{MapAdapterError, SlotCameraRole};
use sim_render::Camera;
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
    /// Dark, because the picture for it cannot be shown.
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
    /// The avionics and the drawing that the scene could not draw, until it draws another.
    undrawable: Option<(u32, u64)>,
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
            undrawable: None,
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
    ) -> (Shown, Drawn<'a>) {
        let live = offer.filter(|offer| self.hears(unit, offer.steps, now));
        let (size_px, bytes, drawn, drawing) = match live.map(|offer| offer.picture) {
            Some(ScreenPicture::Srgb {
                size_px,
                rgba,
                drawing,
            }) => (size_px, rgba.len() as u64, Drawn::Pixels(rgba), drawing),
            Some(ScreenPicture::Texture { texture, drawing }) => {
                if self.undrawable == Some((unit, drawing)) {
                    return (Shown::Refused, Drawn::Black);
                }
                let size_px = [texture.width(), texture.height()];
                (size_px, bytes_of(size_px), Drawn::Card(texture), drawing)
            }
            _ => return (Shown::Dark, Drawn::Black),
        };
        if size_px == place.size_px && bytes == bytes_of(size_px) {
            return (Shown::Picture { unit, drawing }, drawn);
        }
        if self.shown != Shown::Refused {
            warn!(screen = %place.name, ?size_px, bytes, wanted = ?place.size_px,
                "a cockpit screen got a picture that does not fit");
        }
        (Shown::Refused, Drawn::Black)
    }

    /// Notes that the scene could not draw what the screen was turned to, and goes dark.
    /// Returns whether that is new of these avionics.
    fn refuse(&mut self) -> bool {
        let Shown::Picture { unit, drawing } = std::mem::replace(&mut self.shown, Shown::Refused)
        else {
            return false;
        };
        let before = self.undrawable.replace((unit, drawing));
        before.is_none_or(|(before, _)| before != unit)
    }
}

/// What to draw on a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn<'a> {
    /// The black of a dark screen.
    Black,
    /// A picture in memory.
    Pixels(&'a [u8]),
    /// A picture on the graphics card.
    Card(&'a wgpu::Texture),
}

/// What to draw on a screen that changes.
#[derive(Debug, PartialEq, Eq)]
struct Change<'a> {
    /// The place of the screen among those asked for.
    nth: usize,
    drawn: Drawn<'a>,
}

/// What every screen shows, by name. The scene keeps a picture when the aircraft changes, so
/// this outlives the aircraft too.
#[derive(Default)]
pub(super) struct CockpitScreens {
    screens: BTreeMap<String, Screen>,
    frame: u64,
    /// Whether the avionics were asked for pictures for this frame.
    asked: bool,
    /// Whether the crew can fly by a screen of the present aircraft, now or with the head
    /// back straight ahead.
    readable: bool,
    /// The screens of the present aircraft that the crew has before it, whatever they show.
    in_view: BTreeSet<String>,
    /// Those that it has before it with the head straight ahead.
    in_view_ahead: BTreeSet<String>,
}

impl CockpitScreens {
    /// Turns the screens at `places` to what is `handed` over for them, and returns what has
    /// to be drawn for that. Cutting a picture in memory up takes milliseconds, so of the
    /// screens that go on to another one of those only the one that waited longest is among
    /// them. A screen that goes dark, comes on or was out of sight never waits, nor does one
    /// whose picture is on the graphics card.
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
            let (shown, drawn) = screen.wanted(place, (handed.unit, offer), now);
            let resized = std::mem::replace(&mut screen.size_px, place.size_px) != place.size_px;
            let (was, is) = (screen.shown.unit(), shown.unit());
            let changed = shown != screen.shown;
            let back = std::mem::take(&mut screen.lost) && is.is_some() && changed;
            let goes_on = !resized && !back && was.is_some() && was == is;
            if goes_on && matches!(drawn, Drawn::Pixels(_)) {
                if changed && next.as_ref().is_none_or(|(at, ..)| screen.drawn_in < *at) {
                    next = Some((screen.drawn_in, shown, Change { nth, drawn }));
                }
                continue;
            }
            screen.shown = shown;
            if resized || back || was != is || (goes_on && changed) {
                screen.drawn_in = self.frame;
                changes.push(Change { nth, drawn });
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
        self.put_out_of_view();
        for screen in self.screens.values_mut() {
            screen.lost = true;
        }
    }

    /// Notes that the crew has no screen before it.
    fn put_out_of_view(&mut self) {
        self.readable = false;
        self.in_view.clear();
        self.in_view_ahead.clear();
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

/// Whether the window shows all of `corners` through `camera`, points in the aircraft frame
/// of the drawn model: right, forward and up from its origin.
fn in_window(
    input: &MapFrameInput<'_>,
    camera: &Camera,
    corners: impl Iterator<Item = DVec3>,
) -> bool {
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
                in_view: self.cockpit_screens.in_view.contains(name),
                in_view_ahead: self.cockpit_screens.in_view_ahead.contains(name),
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
    /// primary flight display on it lies whole within the window, or does so as soon as the
    /// pilot who glances aside looks ahead again.
    pub(crate) const fn reads_cockpit_screens(&self) -> bool {
        self.cockpit_screens.readable
    }

    /// Whether a camera sees the flight deck with a picture of the avionics on a screen.
    pub(crate) fn shows_screen_pictures(&self) -> bool {
        let screens = &self.cockpit_screens;
        let mut shown = screens.screens.values().map(|screen| screen.shown);
        screens.asked && shown.any(|shown| shown.unit().is_some())
    }

    /// Notes that the flight deck was not drawn, so nobody has its screens in view.
    pub(crate) fn lose_cockpit_screens(&mut self) {
        self.cockpit_screens.put_out_of_view();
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
            if let Some(place) = places.get(change.nth) {
                self.draw_on_screen(place, change.drawn)?;
            }
        }
        self.note_screens_in_view(input, &places);
        Ok(())
    }

    fn draw_on_screen(&mut self, place: &ScreenPlace, drawn: Drawn<'_>) -> Result<(), AppSimError> {
        let (truth, size_px) = (&mut self.truth, place.size_px);
        match drawn {
            Drawn::Pixels(rgba) => truth.redraw_ownship_screen(&place.name, size_px, rgba)?,
            Drawn::Black => {
                let black = vec![0; usize::try_from(bytes_of(size_px)).unwrap_or(0)];
                truth.redraw_ownship_screen(&place.name, size_px, &black)?;
            }
            Drawn::Card(texture) => {
                let shown = truth.show_on_ownship_screen(&place.name, texture);
                let screen = self.cockpit_screens.screens.get_mut(&place.name);
                match (shown, screen) {
                    (Err(MapAdapterError::LiveScreenTexture { detail, .. }), Some(screen)) => {
                        if screen.refuse() {
                            warn!(screen = %place.name, detail,
                                "a cockpit screen got a texture that cannot be drawn");
                        }
                        return self.draw_on_screen(place, Drawn::Black);
                    }
                    (shown, screen) => {
                        shown?;
                        if let Some(screen) = screen {
                            screen.undrawable = None;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Notes which of the screens at `places` the window shows whole, now and with the head
    /// straight ahead, and whether the crew can fly by one of them. It asks for what is drawn
    /// of the aircraft: where the flight deck is left out, its screens are lit in vain.
    fn note_screens_in_view(&mut self, input: &MapFrameInput<'_>, places: &[ScreenPlace]) {
        let asset = self.truth.active_ownship_asset();
        let asset = asset.filter(|_| draws_flight_deck(self.window_role(input)));
        let whole_through = |camera: &Camera| -> BTreeSet<String> {
            let whole = |place: &&ScreenPlace| {
                let corners = asset.iter();
                let corners = corners.flat_map(|asset| asset.live_screen_corners(&place.name));
                in_window(input, camera, corners)
            };
            let places = places.iter().filter(whole);
            places.map(|place| place.name.clone()).collect()
        };
        let in_view = whole_through(&input.otw_camera);
        let ahead = input.ahead_camera.as_ref();
        let in_view_ahead = ahead.map(whole_through).unwrap_or_default();
        let screens = &mut self.cockpit_screens;
        let mut handed = input.cockpit_screens.screens.iter();
        screens.readable = handed.any(|screen| {
            let before_crew = in_view.contains(screen.name) || in_view_ahead.contains(screen.name);
            screen.primary && screens.lit(screen.name) && before_crew
        });
        screens.in_view = in_view;
        screens.in_view_ahead = in_view_ahead;
    }
}
