//! The one display of the made-up avionics: a field of a single colour, over the lower half
//! of the window or all of it.

use std::cell::RefCell;
use std::rc::Rc;

use sim_avionics_bay::InstalledAvionics;
use sim_render::{ColorTransfer, OverlayQuad, QuadFilter, ViewportRect};

use super::TwoAxis;
use crate::avionics_panel::{AvionicsPanel, Finger, FingerPhase, PanelFrame, Unit};

/// The colour of the display, eight bits a channel.
pub(crate) const COLOUR: [u8; 4] = [0, 255, 0, 255];
/// The turn of the selected heading by one notch of the wheel, degrees.
pub(crate) const NOTCH_DEG: f64 = 5.0;

/// What a test can see of the panel, and set of it.
#[derive(Default)]
pub(crate) struct Watch {
    /// The set of avionics it was last told of.
    pub(crate) unit: Option<u32>,
    pub(crate) attended: u32,
    pub(crate) drawn: u32,
    /// The margins it keeps from the edges of the window.
    pub(crate) margins_px: [f32; 4],
    /// The terrain zoom of the maps it was given, while it has them.
    pub(crate) maps: Option<Option<u8>>,
    /// Another device shows it.
    pub(crate) elsewhere: bool,
    whole: bool,
    held: Option<u64>,
}

/// The panel, which a test watches from outside.
#[derive(Default)]
pub(crate) struct TwoAxisPanel {
    pub(crate) watch: Rc<RefCell<Watch>>,
    screen: Option<wgpu::TextureView>,
    window_px: [u32; 2],
}

impl TwoAxisPanel {
    fn rect(&self) -> ViewportRect {
        if self.watch.borrow().whole {
            ViewportRect::FULL
        } else {
            ViewportRect {
                x: 0.0,
                y: 0.5,
                width: 1.0,
                height: 0.5,
            }
        }
    }

    fn covers(&self, [x, y]: [f64; 2]) -> bool {
        let rect = self.rect();
        let [width, height] = self.window_px.map(f64::from);
        let top = f64::from(rect.y) * height;
        (0.0..width).contains(&x) && (top..height).contains(&y)
    }
}

impl AvionicsPanel for TwoAxisPanel {
    fn attend(&mut self, unit: Option<Unit<'_>>) {
        let mut watch = self.watch.borrow_mut();
        watch.attended += 1;
        watch.unit = unit.map(|unit| {
            // The avionics are its own maker's, or this is no such type.
            TwoAxis::of_mut(unit.avionics);
            unit.number
        });
    }

    fn draw(&mut self, avionics: &dyn InstalledAvionics, frame: &PanelFrame<'_>) {
        assert!(!TwoAxis::of(avionics).state.registration.is_empty());
        self.window_px = frame.window_px;
        let mut watch = self.watch.borrow_mut();
        watch.drawn += 1;
        watch.margins_px = frame.margins_px(8.0);
        if watch.maps.is_none() {
            watch.maps = frame.maps().map(|maps| maps.offline_dem_zoom);
        }
        self.screen.get_or_insert_with(|| {
            let texture = frame.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("made-up display"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            frame.queue.write_texture(
                texture.as_image_copy(),
                &COLOUR,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: None,
                },
                wgpu::Extent3d::default(),
            );
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        });
    }

    fn quads(&self) -> Vec<OverlayQuad<'_>> {
        let quad = self.screen.as_ref().map(|view| OverlayQuad {
            rect: self.rect(),
            view,
            transfer: ColorTransfer::SrgbEncodedUnorm,
            filter: QuadFilter::Linear,
            opaque: true,
            bezel: false,
            opacity: 1.0,
            premultiplied: false,
        });
        quad.into_iter().collect()
    }

    /// A finger put down has the autopilot hold the present heading.
    fn touch(&mut self, avionics: &mut dyn InstalledAvionics, finger: Finger) -> bool {
        let down = finger.phase == FingerPhase::Down && self.covers(finger.at_px);
        let mut watch = self.watch.borrow_mut();
        if !down && watch.held != Some(finger.id) {
            return false;
        }
        let set = TwoAxis::of_mut(avionics);
        match finger.phase {
            FingerPhase::Down => {
                watch.held = Some(finger.id);
                let heading_deg = set.state.seen.as_ref().map_or(0.0, |s| s.heading_deg);
                set.hold(heading_deg);
            }
            FingerPhase::Move => {}
            FingerPhase::Up | FingerPhase::Cancel => watch.held = None,
        }
        true
    }

    fn turn(
        &mut self,
        avionics: &mut dyn InstalledAvionics,
        at_px: [f64; 2],
        notches: f64,
    ) -> bool {
        let there = self.covers(at_px);
        if there {
            let set = TwoAxis::of_mut(avionics);
            set.hold(set.state.selected_deg + notches * NOTCH_DEG);
        }
        there
    }

    fn next_size(&mut self) {
        let mut watch = self.watch.borrow_mut();
        watch.whole = !watch.whole;
    }

    fn fills_window(&self) -> bool {
        self.watch.borrow().whole
    }

    fn drop_maps(&mut self) {
        self.watch.borrow_mut().maps = None;
    }

    fn shown_elsewhere(&self) -> bool {
        self.watch.borrow().elsewhere
    }
}
