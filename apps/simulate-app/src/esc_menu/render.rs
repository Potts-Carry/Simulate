//! GPU side of the hub: a `4×` MSAA premultiplied vector target the size of the window.

use sim_cockpit_page::Drawing;
use sim_render::{VectorScenePass, VectorTarget};

use super::cockpit_page::{DrawnPage, tessellate_page};
use super::flight_chrome::{
    LoadingChrome, tessellate_attribution_overlay, tessellate_flight_chrome,
};
use super::scene::{Highlights, tessellate_banner, tessellate_hub};
use super::view::HubView;
use crate::cockpit_rig::Performance;
use crate::cockpit_rig::efb_chrome::EfbChrome;
use crate::error::AppSimError;
use crate::flight::SpaceHudChrome;

/// What the overlay shows this frame.
#[derive(Debug, Clone, Copy)]
pub enum OverlayContent<'a> {
    /// Nothing.
    Hidden,
    /// The open hub.
    Hub {
        /// The laid-out hub.
        view: &'a HubView,
        /// Focus and hover.
        highlights: Highlights,
    },
    /// The open hub with required Google 3D Tiles attribution kept visible above the overlay.
    HubWithAttribution {
        /// The laid-out hub.
        view: &'a HubView,
        /// Focus and hover.
        highlights: Highlights,
        /// Active provider copyright attribution.
        attribution: Option<&'a str>,
    },
    /// A one-line banner over the flight.
    Banner(&'a str),
    /// The flat page of the cockpit over the whole view, with the required Google 3D Tiles
    /// attribution above it.
    CockpitPage {
        /// The picture of the page.
        drawing: &'a Drawing,
        /// Active provider copyright attribution.
        attribution: Option<&'a str>,
    },
    /// In-flight chrome: the optional takeover banner, the EFB's bezel and buttons, the
    /// spaceflight HUD overlay, top-left Google attribution, and scenery warmup progress card.
    FlightChrome {
        /// Takeover banner text, if shown.
        banner: Option<&'a str>,
        /// The EFB's chrome, if the EFB is shown.
        efb: Option<&'a EfbChrome>,
        /// Spaceflight HUD overlay (`FDAI / Navball`, 3D `Orrery`, `AerospikePlumeVisual`), if in spaceflight.
        space: Option<&'a SpaceHudChrome>,
        /// Subtle Google 3D Tiles attribution caption along the top-left edge, when active.
        attribution: Option<&'a str>,
        /// Scenery loading progress card shown during startup or teleport warmup.
        loading: Option<&'a LoadingChrome>,
        /// Infrequently refreshed outside-view pacing, when requested.
        performance: Option<Performance>,
    },
}

#[derive(Default, PartialEq)]
struct CachedFlightChrome {
    surface_px: [u32; 2],
    banner: Option<String>,
    efb: Option<EfbChrome>,
    space: Option<SpaceHudChrome>,
    attribution: Option<String>,
    loading: Option<LoadingChrome>,
    performance: Option<Performance>,
}

impl CachedFlightChrome {
    fn matches(&self, surface_px: [u32; 2], content: OverlayContent<'_>) -> bool {
        let OverlayContent::FlightChrome {
            banner,
            efb,
            space,
            attribution,
            loading,
            performance,
        } = content
        else {
            return false;
        };
        self.surface_px == surface_px
            && self.banner.as_deref() == banner
            && self.efb.as_ref() == efb
            && self.space.as_ref() == space
            && self.attribution.as_deref() == attribution
            && self.loading.as_ref() == loading
            && self.performance == performance
    }
}

/// The hub's vector pass and its window-sized target.
pub struct MenuOverlay {
    pass: VectorScenePass,
    target: Option<VectorTarget>,
    shown: bool,
    cached_chrome: Option<CachedFlightChrome>,
    /// The page of the cockpit that is on the target now.
    drawn_page: Option<DrawnPage>,
}

impl MenuOverlay {
    /// Wraps a compiled vector pass; the target is allocated on the first shown frame.
    #[must_use]
    pub const fn new(pass: VectorScenePass) -> Self {
        Self {
            pass,
            target: None,
            shown: false,
            cached_chrome: None,
            drawn_page: None,
        }
    }

    /// Redraws `content` at `surface_px`, or hides the overlay.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: OverlayContent<'_>,
        surface_px: [u32; 2],
    ) -> Result<(), AppSimError> {
        let surface_px = surface_px.map(|v| v.max(1));
        if let OverlayContent::CockpitPage {
            drawing,
            attribution,
        } = content
        {
            self.cached_chrome = None;
            return self.render_page((device, queue), drawing, attribution, surface_px);
        }
        self.drawn_page = None;
        self.render_hub(device, queue, content, surface_px)
    }

    /// Redraws the hub, or what is over the flight while it is closed.
    fn render_hub(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: OverlayContent<'_>,
        [w, h]: [u32; 2],
    ) -> Result<(), AppSimError> {
        self.shown = false;
        if let OverlayContent::FlightChrome {
            banner,
            efb,
            space,
            attribution,
            loading,
            performance,
        } = content
        {
            if banner.is_none()
                && efb.is_none()
                && space.is_none()
                && attribution.is_none()
                && loading.is_none()
                && performance.is_none()
            {
                self.cached_chrome = None;
                return Ok(());
            }
            if self.target.is_some()
                && self
                    .cached_chrome
                    .as_ref()
                    .is_some_and(|cached| cached.matches([w, h], content))
            {
                self.shown = true;
                return Ok(());
            }
            let vertices = tessellate_flight_chrome(
                banner,
                efb,
                space,
                attribution,
                loading,
                performance,
                [w, h],
            )?;
            self.encode_target(device, queue, [w, h], &vertices)?;
            self.cached_chrome = Some(CachedFlightChrome {
                surface_px: [w, h],
                banner: banner.map(str::to_owned),
                efb: efb.cloned(),
                space: space.cloned(),
                attribution: attribution.map(str::to_owned),
                loading: loading.cloned(),
                performance,
            });
            return Ok(());
        }
        self.cached_chrome = None;
        let vertices = match content {
            OverlayContent::Hidden
            | OverlayContent::FlightChrome { .. }
            | OverlayContent::CockpitPage { .. } => return Ok(()),
            OverlayContent::Hub { view, highlights } => tessellate_hub(view, highlights, [w, h])?,
            OverlayContent::HubWithAttribution {
                view,
                highlights,
                attribution,
            } => {
                let mut verts = tessellate_hub(view, highlights, [w, h])?;
                if let Some(attr) = attribution {
                    verts.extend(tessellate_attribution_overlay(attr, [w, h])?);
                }
                verts
            }
            OverlayContent::Banner(text) => tessellate_banner(text, [w, h])?,
        };
        self.encode_target(device, queue, [w, h], &vertices)
    }

    /// Shows the page of the cockpit, and draws it only when it has changed.
    fn render_page(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        drawing: &Drawing,
        attribution: Option<&str>,
        surface_px: [u32; 2],
    ) -> Result<(), AppSimError> {
        self.shown = false;
        let drawn = self.drawn_page.as_ref();
        if self.target.is_some()
            && drawn.is_some_and(|drawn| drawn.is_of(drawing, attribution, surface_px))
        {
            self.shown = true;
            return Ok(());
        }
        let vertices = tessellate_page(drawing, attribution, surface_px)?;
        self.drawn_page = None;
        self.encode_target(device, queue, surface_px, &vertices)?;
        self.drawn_page = Some(DrawnPage::new(drawing, attribution, surface_px));
        Ok(())
    }

    fn encode_target(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [w, h]: [u32; 2],
        vertices: &[sim_render::VectorVertex],
    ) -> Result<(), AppSimError> {
        let target = match self.target.as_mut() {
            Some(target) => {
                target.ensure_size(device, w, h)?;
                target
            }
            None => self.target.insert(VectorTarget::with_sample_count(
                device,
                "flight hub",
                w,
                h,
                self.pass.sample_count(),
            )?),
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("flight hub"),
        });
        self.pass
            .encode(device, queue, &mut encoder, target, vertices)?;
        queue.submit([encoder.finish()]);
        self.shown = true;
        Ok(())
    }

    /// The resolved premultiplied overlay view, when it drew this frame.
    #[must_use]
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.target
            .as_ref()
            .filter(|_| self.shown)
            .map(VectorTarget::view)
    }
}

#[test]
fn cached_chrome_tracks_only_published_pacing_changes() {
    let content = |performance| OverlayContent::FlightChrome {
        banner: None,
        efb: None,
        space: None,
        attribution: None,
        loading: None,
        performance,
    };
    let mut report = Performance::default();
    report.rates.display_hz = 60.0;
    let size = [1920, 1080];
    let cache = CachedFlightChrome {
        surface_px: size,
        performance: Some(report),
        ..Default::default()
    };
    assert!(cache.matches(size, content(Some(report))));
    assert!(!cache.matches([1280, 720], content(Some(report))));
    assert!(!cache.matches(size, content(None)));
    report.rates.p95_ms = 19.0;
    assert!(!cache.matches(size, content(Some(report))));
}
