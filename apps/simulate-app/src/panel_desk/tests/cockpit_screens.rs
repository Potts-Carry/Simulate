//! Avionics on the screens of the Longitude's flight deck, on a real graphics device.

use sim_avionics_bay::{AvionicsMaker, PanelControl, PowerOn, Tail};
use sim_render::OverlayQuad;
use sim_scenario::{OperatorViewportMode, ScenarioWorld};

use super::*;
use crate::avionics_panel::{
    AvionicsPanel, CockpitScreen, Finger, FingerPhase, PanelFrame, ScreenPicture, ScreenPlace,
    ScreenTouch, Unit,
};
use crate::camera_view::LookOffset;
use crate::cockpit_rig::SightedFinger;
use crate::sky_rig::SkyFrame;

mod card;
mod overlay;

pub(super) const WINDOW: [u32; 2] = [960, 540];

/// Fits the made-up autopilot into one aircraft.
struct Fitter {
    maker: TwoAxisMaker,
    aircraft: String,
}

impl AvionicsMaker for Fitter {
    fn fits(&self, tail: &Tail<'_>) -> bool {
        tail.aircraft == self.aircraft
    }

    fn controls(&self, tail: &Tail<'_>) -> Vec<PanelControl> {
        self.maker.controls(tail)
    }

    fn switch_on(&self, tail: &Tail<'_>, power: PowerOn) -> Box<dyn InstalledAvionics> {
        self.maker.switch_on(tail, power)
    }
}

/// What a test sees of the panel, and has it do.
#[derive(Default)]
pub(super) struct Deck {
    pub(super) places: Vec<ScreenPlace>,
    /// Whether it draws in blue.
    pub(super) blue: bool,
    /// What it draws in instead: at the top left and right, and at the bottom.
    pub(super) quarters: Option<[[u8; 4]; 4]>,
    pub(super) dark: bool,
    /// The steps to tell in place of the avionics' own.
    pub(super) stopped_at: Option<u64>,
    /// Whether it hands over no screen at all.
    pub(super) empty: bool,
    /// What it was told of fingers on its screens.
    pub(super) touches: Vec<(String, FingerPhase, [f64; 2])>,
    /// Whether it leaves the fingers alone.
    no_touch_screens: bool,
    /// The graphics device it keeps its pictures on; in memory without one.
    pub(super) card: Option<wgpu::Device>,
    /// Whether it lies over the window while the crew has none of its screens in view.
    lies_over: bool,
}

/// Fills every screen of the flight deck with one colour.
#[derive(Default)]
struct Colours {
    deck: Rc<RefCell<Deck>>,
    pictures: Vec<(ScreenPlace, Vec<u8>)>,
    /// The same pictures on a graphics device, or none.
    textures: Vec<wgpu::Texture>,
    /// What lies over the window.
    over: Option<wgpu::TextureView>,
    blue: bool,
    steps: u64,
    dark: bool,
    empty: bool,
}

impl AvionicsPanel for Colours {
    fn attend(&mut self, _unit: Option<Unit<'_>>) {}

    fn draw(&mut self, avionics: &dyn InstalledAvionics, frame: &PanelFrame<'_>) {
        let places = frame.cockpit_screens();
        let mut deck = self.deck.borrow_mut();
        if self.pictures.len() != places.len() || self.blue != deck.blue {
            self.blue = deck.blue;
            let colour = if deck.blue {
                [0, 0, 255, 255]
            } else {
                [0, 255, 0, 255]
            };
            let quarters = deck.quarters.unwrap_or([colour; 4]);
            let fill = |place: ScreenPlace| {
                let [wide, high] = place.size_px;
                let row = |y| (0..wide).map(move |x| [2 * x / wide, 2 * y / high]);
                let pixels = (0..high).flat_map(row);
                let rgba = pixels.flat_map(|[x, y]| quarters[(2 * y + x) as usize]);
                (place, rgba.collect())
            };
            self.pictures = places.iter().cloned().map(fill).collect();
            self.textures.clear();
        }
        match &deck.card {
            Some(device) if self.textures.is_empty() => {
                let pictures = self.pictures.iter();
                let to_card = |(place, rgba): &(ScreenPlace, Vec<u8>)| {
                    texture_of(device, frame.queue, place.size_px, rgba)
                };
                self.textures = pictures.map(to_card).collect();
            }
            Some(_) => {}
            None => self.textures.clear(),
        }
        self.dark = deck.dark;
        self.empty = deck.empty;
        let seen = places.iter().any(|place| place.in_view);
        self.over = (deck.lies_over && !seen).then(|| {
            let texture = texture_of(frame.device, frame.queue, [1, 1], &[0, 255, 0, 255]);
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        });
        deck.places = places;
        self.steps = deck.stopped_at.unwrap_or(TwoAxis::of(avionics).state.steps);
    }

    fn quads(&self) -> Vec<OverlayQuad<'_>> {
        let over = self.over.iter();
        over.map(OverlayQuad::full_map).collect()
    }

    fn cockpit_screens(&self) -> Vec<CockpitScreen<'_>> {
        let pictures = self.pictures.iter().enumerate();
        let pictures = pictures.filter(|_| !self.empty);
        pictures
            .map(|(nth, (place, rgba))| CockpitScreen {
                name: &place.name,
                primary: place.name.starts_with("pfd_") && !place.name.contains("controller"),
                steps: self.steps,
                picture: if self.dark {
                    ScreenPicture::Dark
                } else if let Some(texture) = self.textures.get(nth) {
                    ScreenPicture::Texture {
                        texture,
                        drawing: 1 + u64::from(self.blue),
                    }
                } else {
                    ScreenPicture::Srgb {
                        size_px: place.size_px,
                        rgba,
                        drawing: 1 + u64::from(self.blue),
                    }
                },
            })
            .collect()
    }

    fn credits(&self) -> Vec<&str> {
        vec!["a maker of maps"]
    }

    fn touch(&mut self, _avionics: &mut dyn InstalledAvionics, _finger: Finger) -> bool {
        false
    }

    fn touch_screen(&mut self, _: &mut dyn InstalledAvionics, touch: ScreenTouch<'_>) -> bool {
        let mut deck = self.deck.borrow_mut();
        let told = (touch.screen.to_owned(), touch.phase, touch.at_px);
        deck.touches.push(told);
        !deck.no_touch_screens
    }

    fn turn(&mut self, _: &mut dyn InstalledAvionics, _: [f64; 2], _: f64) -> bool {
        false
    }
}

/// A texture of `device` with the sRGB picture `rgba`, which `queue` writes if it is one of
/// that device.
fn texture_of(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    [width, height]: [u32; 2],
    rgba: &[u8],
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a maker's picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(width * 4),
        rows_per_image: None,
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    queue.write_texture(texture.as_image_copy(), rgba, layout, texture.size());
    drop(scope);
    texture
}

/// The Longitude with such avionics, or nothing on a computer that cannot draw.
fn longitude() -> Option<(Bench, Rc<RefCell<Deck>>)> {
    seated_in("longitude", Equipment::default())
}

/// The same for the aircraft of the package `id`, with other `equipment` beside them.
pub(super) fn seated_in(id: &str, equipment: Equipment) -> Option<(Bench, Rc<RefCell<Deck>>)> {
    seated_with(id, equipment, Vec::new())
}

/// The same with avionics that bring these `controls`.
pub(super) fn seated_with(
    id: &str,
    equipment: Equipment,
    controls: Vec<PanelControl>,
) -> Option<(Bench, Rc<RefCell<Deck>>)> {
    let panel = Colours::default();
    let deck = Rc::clone(&panel.deck);
    let maker = Fitter {
        maker: TwoAxisMaker::for_livery("none").with_controls(controls),
        aircraft: id.to_owned(),
    };
    let equipment = equipment.with(Rc::new(maker), Box::new(panel));
    let mut bench = Bench::over(ScenerySource::Catalog, equipment, WINDOW).unwrap()?;
    bench.take_aircraft(id).unwrap();
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_show_conformal_hud(false);
    let supervisor = rig.supervisor_mut();
    supervisor.set_viewport_mode(OperatorViewportMode::Cockpit);
    draw(&mut bench, 3);
    Some((bench, deck))
}

pub(super) fn head_down(down_deg: f64) -> LookOffset {
    let mut look = LookOffset::default();
    look.nudge(0.0, -down_deg.to_radians());
    look
}

/// Has the mouse do `phase` at a pixel of the window, with the head 25 degrees down. Returns
/// whether a screen has it.
fn point(bench: &mut Bench, phase: FingerPhase, at_px: [f64; 2]) -> bool {
    let sight = bench.flight.cockpit_ray(&head_down(25.0), at_px, WINDOW);
    let finger = SightedFinger {
        id: Finger::MOUSE,
        phase,
        sight,
        control_m: None,
    };
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.touch_screen(&mut bench.flight, finger)
}

/// Draws the flight deck as the pilot sees it with the head `down_deg` below level.
pub(super) fn look_down(bench: &mut Bench, down_deg: f64) {
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    bench.attend();
    let flight = &bench.flight;
    let mode = OperatorViewportMode::Cockpit;
    let ahead = flight.display_camera(mode).unwrap();
    let look = head_down(down_deg);
    let truth = flight.display_vehicle_state();
    let camera = look.apply_on(flight.world().body(), mode, ahead, &truth);
    let screen = bench.screen.as_mut().unwrap();
    let sky = SkyFrame::of_world(flight.world());
    let queue = &screen.gpu.queue;
    let drawn = screen
        .rig
        .prepare_frame(queue, WINDOW, flight, &camera, &sky, &[]);
    drawn.unwrap();
    let device = &screen.gpu.device;
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
}

pub(super) fn draw(bench: &mut Bench, frames: usize) {
    for _ in 0..frames {
        bench.fly(0.1, FRAME_S, CRUISE).unwrap();
        bench.draw_blocking(1).unwrap();
    }
}

/// How many pixels of the outside view are lit in the colour of the screens.
pub(super) fn green(bench: &Bench) -> usize {
    let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
    let truth = maps.truth();
    let rgba = truth.read_slot_rgba(truth.otw_slot()).unwrap();
    let pixels = rgba.as_chunks::<4>().0.iter();
    pixels
        .filter(|[r, g, b, _]| *g > 60 && *g / 2 > *r && *g / 2 > *b)
        .count()
}

pub(super) fn quads(bench: &Bench) -> usize {
    let rig = &bench.screen.as_ref().unwrap().rig;
    rig.overlay_quads(ScenarioWorld::EarthGlobe).len()
}

#[test]
fn the_flight_deck_shows_the_avionics_and_the_dock_gives_way() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    assert_eq!(deck.borrow().places.len(), 11);
    let docked = quads(&bench);
    look_down(&mut bench, 25.0);
    let lit = green(&bench);
    assert!(lit > 40_000, "{lit} pixels of the screens are seen");
    assert!(quads(&bench) < docked, "the captain reads the flight deck");

    // Straight ahead only the tops of the screens are in the window.
    draw(&mut bench, 1);
    assert_eq!(quads(&bench), docked);

    // Hidden instruments leave the flight deck as it is.
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_show_instruments(false);
    look_down(&mut bench, 25.0);
    assert!(green(&bench) * 10 > lit * 9);
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_show_instruments(true);

    deck.borrow_mut().dark = true;
    look_down(&mut bench, 25.0);
    let dark = green(&bench);
    assert!(dark * 20 < lit, "{dark} of {lit} pixels are left");
    assert_eq!(quads(&bench), docked, "the docked instruments are back");
}

#[test]
fn avionics_that_nobody_sees_do_not_draw_and_come_back_with_a_new_picture() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    look_down(&mut bench, 25.0);
    let lit = green(&bench);
    assert!(lit > 40_000, "{lit} pixels of the screens are seen");
    let view = |bench: &mut Bench, mode| {
        let rig = &mut bench.screen.as_mut().unwrap().rig;
        rig.supervisor_mut().set_viewport_mode(mode);
    };

    view(&mut bench, OperatorViewportMode::ChartMap);
    draw(&mut bench, 3);
    assert!(deck.borrow().places.is_empty(), "no screen is asked for");
    deck.borrow_mut().blue = true;
    view(&mut bench, OperatorViewportMode::Cockpit);
    look_down(&mut bench, 25.0);
    assert_eq!(deck.borrow().places.len(), 11);
    let old = green(&bench);
    assert!(
        old * 100 < lit,
        "{old} of {lit} pixels show the old picture"
    );
}

#[test]
fn the_bench_shows_what_the_pilot_turns_to() {
    let Some((mut bench, _)) = longitude() else {
        return;
    };
    let (ahead, docked) = (green(&bench), quads(&bench));
    bench.look(0.0, -25.0);
    draw(&mut bench, 1);
    let down = green(&bench);
    assert!(
        down > 40_000 && down > ahead,
        "{down} pixels, {ahead} ahead"
    );
    assert!(quads(&bench) < docked, "the captain reads the flight deck");

    // Out of the left window there are no screens.
    bench.look(-90.0, 0.0);
    draw(&mut bench, 1);
    let left = green(&bench);
    assert!(left * 20 < down, "{left} of {down} pixels");

    // It is told from straight ahead, not from where the head was.
    bench.look(f64::NAN, 0.0);
    draw(&mut bench, 1);
    assert!(green(&bench).abs_diff(ahead) * 10 < ahead);
    assert_eq!(quads(&bench), docked);
}

#[test]
fn screens_go_dark_when_the_avionics_behind_them_stop() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let lit = green(&bench);
    deck.borrow_mut().stopped_at = Some(3);
    draw(&mut bench, 5);
    assert!(green(&bench) * 2 > lit, "half a second may pass");
    draw(&mut bench, 8);
    assert!(green(&bench) * 20 < lit);
    deck.borrow_mut().stopped_at = None;
    draw(&mut bench, 2);
    assert!(green(&bench) * 2 > lit);
}

#[test]
fn another_aircraft_has_none_of_the_screens() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    bench.take_aircraft("c172s").unwrap();
    draw(&mut bench, 2);
    let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
    assert!(maps.screen_places().is_empty());
    assert!(!maps.reads_cockpit_screens());
    assert_eq!(deck.borrow().places.len(), 11, "it is not drawn there");
}

#[test]
fn a_finger_on_a_screen_reaches_the_avionics_with_its_place_on_the_picture() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    look_down(&mut bench, 25.0);
    // Where in the window the captain's primary display is.
    let grid = (0..27).flat_map(|row| (0..48).map(move |column| [column, row]));
    let mut on_pfd = Vec::new();
    for at in grid.map(|cell| cell.map(|n| f64::from(n) * 20.0 + 10.0)) {
        if point(&mut bench, FingerPhase::Down, at) {
            assert!(point(&mut bench, FingerPhase::Up, at));
            let touches = std::mem::take(&mut deck.borrow_mut().touches);
            let [down, up] = touches.try_into().unwrap();
            assert_eq!((down.1, up.1), (FingerPhase::Down, FingerPhase::Up));
            assert_eq!((&down.0, down.2), (&up.0, up.2));
            if down.0 == "pfd_left" {
                on_pfd.push((at, down.2));
            }
        }
    }
    let [wide, high] = {
        let deck = deck.borrow();
        let pfd = deck.places.iter().find(|place| place.name == "pfd_left");
        pfd.unwrap().size_px.map(f64::from)
    };
    assert!(on_pfd.len() > 20, "{on_pfd:?}");
    for (window, [x, y]) in &on_pfd {
        assert!((0.0..wide).contains(x) && (0.0..high).contains(y));
        for (other, [other_x, other_y]) in &on_pfd {
            if window[1] == other[1] && window[0] < other[0] {
                assert!(x < other_x, "right is right");
            }
            if window[0] == other[0] && window[1] < other[1] {
                assert!(y < other_y, "down is down");
            }
        }
    }

    // One that no screen takes is left to the rest of the cockpit.
    let at = on_pfd[0].0;
    deck.borrow_mut().no_touch_screens = true;
    assert!(!point(&mut bench, FingerPhase::Down, at));
    assert!(!point(&mut bench, FingerPhase::Up, at));
    deck.borrow_mut().no_touch_screens = false;

    // Hands taken off the cockpit ask for nothing.
    assert!(point(&mut bench, FingerPhase::Down, at));
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.let_go_of_screens(&mut bench.flight);
    assert!(!point(&mut bench, FingerPhase::Up, at));
    let last = deck.borrow().touches.last().cloned();
    assert_eq!(last.unwrap().1, FingerPhase::Cancel);
}

#[test]
fn a_picture_is_credited_as_long_as_one_is_drawn() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let credits = |bench: &Bench| {
        let rig = &bench.screen.as_ref().unwrap().rig;
        rig.screen_credits(&bench.flight).len()
    };
    assert_eq!(credits(&bench), 1);
    deck.borrow_mut().dark = true;
    draw(&mut bench, 1);
    assert_eq!(credits(&bench), 0, "every screen is dark");
    deck.borrow_mut().dark = false;
    draw(&mut bench, 1);
    assert_eq!(credits(&bench), 1);
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::ChartMap);
    draw(&mut bench, 1);
    assert_eq!(credits(&bench), 0, "no camera sees the flight deck");
}
