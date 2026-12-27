//! Browser display resolution and pixel-ratio capping, plus window-to-surface
//! coordinate conversion when the rendering surface is smaller than raw Retina pixels.

use std::sync::Arc;

use sim_render::{RenderError, Renderer, VectorScenePass};
use winit::window::Window;

use super::FlightApp;
use crate::map_rig::device_tier;

/// The window's renderer and the vector pass compiled on its device, once for each owner.
///
/// The pass is built here, asynchronously, because pipeline validation awaits a
/// browser promise on `WebGPU` and cannot block.
pub struct GpuReady {
    /// The window renderer.
    pub renderer: Renderer,
    /// Vector pass for the conformal HUD.
    pub hud_pass: VectorScenePass,
    /// Vector pass for the `Esc` menu.
    pub menu_pass: VectorScenePass,
    /// Final classification including the adapter's buffer limit and software fallback.
    pub(super) handheld: bool,
}

impl GpuReady {
    /// Creates the renderer for `window` and compiles the vector pass on its device.
    pub async fn new(window: Arc<Window>, width: u32, height: u32) -> Result<Self, RenderError> {
        let renderer = Renderer::new(window, width, height).await?;
        let tier = device_tier::choose_for(renderer.adapter());
        let samples = tier.vector_samples();
        let hud_pass = VectorScenePass::with_sample_count(renderer.device(), samples).await?;
        let menu_pass = hud_pass.clone();
        Ok(Self {
            renderer,
            hud_pass,
            menu_pass,
            handheld: tier.direct_avionics(),
        })
    }
}

// A 4x RGBA8 + Depth32Float pair costs 32 bytes per pixel, once for each size in use, and
// the output of each layer 4 more. Two window layers and two panels together stay under
// 171 MiB on desktop Web.
// This bounds vector attachments alone. The maps separately budget their caches.
const BROWSER_MAX_PIXELS: u64 = 2_560 * 1_440;
const BROWSER_PANEL_PIXELS: u64 = 1_024 * 768;
const BROWSER_MAX_EDGE: u32 = 8_192;

fn fit_browser(size: [u32; 2], pixels: u64) -> [u32; 2] {
    let [w, h] = fit_scenery(size, pixels);
    // The area limit alone misses an extremely wide or tall, thin canvas.
    let edge = w.max(h);
    if edge > BROWSER_MAX_EDGE {
        [w, h]
            .map(|v| (f64::from(v) * f64::from(BROWSER_MAX_EDGE) / f64::from(edge)).max(1.0) as u32)
    } else {
        [w, h]
    }
}

/// Bound separately laid-out web panels too, including a page's independent canvases.
pub(crate) fn panel_target_size(size: [u32; 2]) -> [u32; 2] {
    if cfg!(target_arch = "wasm32") {
        fit_browser(size, BROWSER_PANEL_PIXELS)
    } else {
        size
    }
}

/// Maximum pixel ratio used on handheld browsers (`3×` Retina canvases still keep crisp `2×`
/// swapchain vector instruments without `3×` fill-rate cost).
pub const HANDHELD_MAX_PIXEL_RATIO: f64 = 2.0;

/// Maximum swapchain pixel budget on handheld browsers (`~2.07 MP`, `1920×1080`) for crisp
/// direct-to-swapchain PFD/HSI vector gauges and HUD.
pub const HANDHELD_MAX_PIXELS: u64 = 1_920 * 1_080;

/// Maximum offscreen 3D OTW pixel budget on handheld browsers (`~0.92 MP`, `1280×720`) so
/// WebGPU terrain/aircraft shading stays cool while overlay vectors remain sharp at `2×`.
pub const HANDHELD_OTW_MAX_PIXELS: u64 = 1_280 * 720;

/// Returns `(surface_px, effective_pixel_ratio)` for a window reporting `window_px`
/// physical pixels and `scale_factor`. Native windows keep their physical resolution.
#[must_use]
pub fn capped_surface_size(
    window_px: [u32; 2],
    scale_factor: f64,
    handheld: bool,
) -> ([u32; 2], f64) {
    surface_for_host(
        window_px,
        scale_factor,
        handheld,
        cfg!(target_arch = "wasm32"),
    )
}

fn surface_for_host(
    window_px: [u32; 2],
    scale_factor: f64,
    handheld: bool,
    browser: bool,
) -> ([u32; 2], f64) {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let clamped = window_px.map(|n| n.max(1));
    if !handheld {
        let size = if browser {
            fit_browser(clamped, BROWSER_MAX_PIXELS)
        } else {
            clamped
        };
        let [width, _] = size;
        let [raw, _] = clamped;
        return (size, (scale * f64::from(width) / f64::from(raw)).max(1.0));
    }
    let css_w = f64::from(clamped[0]) / scale;
    let css_h = f64::from(clamped[1]) / scale;
    let capped_ratio = scale.clamp(1.0, HANDHELD_MAX_PIXEL_RATIO);
    let size = fit_browser(
        [css_w, css_h].map(|v| (v * capped_ratio).round().max(1.0) as u32),
        HANDHELD_MAX_PIXELS,
    );
    let [width, _] = size;
    let effective_ratio = (f64::from(width) / css_w.max(1.0)).clamp(1.0, capped_ratio);
    (size, effective_ratio)
}

/// Returns the 3D OTW target size for `surface_px`, preserving aspect ratio and capping
/// handheld OTW area to [`HANDHELD_OTW_MAX_PIXELS`] while swapchain vectors stay full-res.
#[must_use]
pub fn capped_otw_size(surface_px: [u32; 2], handheld: bool) -> [u32; 2] {
    let budget = if handheld {
        HANDHELD_OTW_MAX_PIXELS
    } else {
        u64::MAX
    };
    fit_scenery(surface_px, budget)
}

/// Aspect-preserving 3D budget. Vector panels and optical targets keep
/// their own dimensions, even on a high-density display.
pub(crate) fn fit_scenery(surface_px: [u32; 2], budget: u64) -> [u32; 2] {
    let [width, height] = surface_px.map(|n| n.max(1));
    let area = u64::from(width) * u64::from(height);
    if area <= budget {
        return [width, height];
    }
    let w = f64::from(width);
    let h = f64::from(height);
    let shrink = (budget as f64 / area as f64).sqrt();
    [
        (w * shrink).floor().max(1.0) as u32,
        (h * shrink).floor().max(1.0) as u32,
    ]
}

/// Converts a raw winit physical cursor/touch position inside `window_px` into
/// swapchain pixels inside `surface_px`.
#[must_use]
pub fn map_window_pos_to_surface(
    pos_px: [f64; 2],
    window_px: [u32; 2],
    surface_px: [u32; 2],
) -> [f64; 2] {
    let sx = f64::from(surface_px[0].max(1)) / f64::from(window_px[0].max(1));
    let sy = f64::from(surface_px[1].max(1)) / f64::from(window_px[1].max(1));
    [
        if pos_px[0].is_finite() {
            pos_px[0] * sx
        } else {
            0.0
        },
        if pos_px[1].is_finite() {
            pos_px[1] * sy
        } else {
            0.0
        },
    ]
}

impl FlightApp {
    /// Applies a capped swapchain resize from raw window physical pixels and syncs the
    /// cockpit rig's effective pixel ratio.
    pub(super) fn apply_window_resize(&mut self, width: u32, height: u32) {
        let scale = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor());
        let ([w, h], effective_ratio) = capped_surface_size([width, height], scale, self.handheld);
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(w, h);
        }
        if let Some(rig) = self.cockpit_rig.as_mut() {
            rig.set_pixel_ratio(effective_ratio);
        }
    }

    /// Recomputes swapchain size and effective pixel ratio using the window's current size
    /// and `scale_factor`.
    pub(super) fn sync_window_surface(&mut self) {
        let Some(size) = self.window.as_ref().map(|window| window.inner_size()) else {
            return;
        };
        self.apply_window_resize(size.width, size.height);
    }

    /// Maps a raw window physical position to swapchain coordinates.
    #[must_use]
    pub(super) fn window_pos_to_surface(&self, pos_px: [f64; 2]) -> [f64; 2] {
        let window_px = self.window.as_ref().map_or(self.surface_size(), |window| {
            let size = window.inner_size();
            [size.width, size.height]
        });
        map_window_pos_to_surface(pos_px, window_px, self.surface_size())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HANDHELD_MAX_PIXEL_RATIO, HANDHELD_MAX_PIXELS, HANDHELD_OTW_MAX_PIXELS, capped_otw_size,
        capped_surface_size, map_window_pos_to_surface,
    };

    #[test]
    fn browser_hidpi_limits_the_window_layers_without_changing_native_windows() {
        let raw = [5120, 2880];
        assert_eq!(
            super::surface_for_host(raw, 4.0, false, true),
            ([2560, 1440], 2.0)
        );
        assert_eq!(super::surface_for_host(raw, 4.0, false, false), (raw, 4.0));
        let ([w, h], _) = super::surface_for_host(raw, 4.0, true, true);
        assert!(u64::from(w) * u64::from(h) <= HANDHELD_MAX_PIXELS);
        let [pw, ph] = super::fit_browser(raw, super::BROWSER_PANEL_PIXELS);
        assert!(u64::from(pw) * u64::from(ph) <= super::BROWSER_PANEL_PIXELS);
        for handheld in [false, true] {
            let ([w, h], _) = super::surface_for_host([40_000, 100], 1.0, handheld, true);
            assert!(w <= super::BROWSER_MAX_EDGE && h > 0);
        }
    }

    #[test]
    fn browser_vector_attachments_fit_the_tier_reserve() -> Result<(), &'static str> {
        use sim_maplibre::CockpitDeviceTier::{Browser, Handheld};
        // Include two detached instruments, even when a normal handheld
        // uses direct vectors and needs only the menu attachment.
        let cost = |pixels: u64, bytes: u64| 2 * (pixels + super::BROWSER_PANEL_PIXELS) * bytes;
        let desktop = cost(super::BROWSER_MAX_PIXELS, 36);
        let mobile = cost(HANDHELD_MAX_PIXELS, 8);
        assert!(desktop * 100 < Browser.available_memory_bytes().ok_or("browser cap")? * 35);
        assert!(mobile * 100 < Handheld.available_memory_bytes().ok_or("mobile cap")? * 7);
        Ok(())
    }

    #[test]
    fn the_world_budget_does_not_upscale_or_change_aspect() {
        let budget = 1440 * 810;
        assert_eq!(super::fit_scenery([1920, 1080], budget), [1440, 810]);
        assert_eq!(super::fit_scenery([1080, 1920], budget), [810, 1440]);
        assert_eq!(super::fit_scenery([1280, 720], budget), [1280, 720]);
        assert_eq!(super::fit_scenery([0, 0], budget), [1, 1]);
    }

    #[test]
    fn desktop_keeps_native_resolution_and_scale() {
        let (px, ratio) = capped_surface_size([2560, 1440], 2.0, false);
        assert_eq!(px, [2560, 1440]);
        assert!((ratio - 2.0).abs() < 1e-12);
        assert_eq!(capped_otw_size([2560, 1440], false), [2560, 1440]);
    }

    #[test]
    fn iphone_retina_3x_caps_dpr_and_pixel_area_while_keeping_aspect() {
        let (px, ratio) = capped_surface_size([1290, 2796], 3.0, true);
        assert_eq!(px, [860, 1864]);
        assert!((ratio - HANDHELD_MAX_PIXEL_RATIO).abs() < 1e-12);

        let (landscape_px, _) = capped_surface_size([2796, 1290], 3.0, true);
        assert_eq!(landscape_px, [1864, 860]);

        let otw = capped_otw_size(landscape_px, true);
        assert!(u64::from(otw[0]) * u64::from(otw[1]) <= HANDHELD_OTW_MAX_PIXELS);
        let src_aspect = landscape_px[0] as f64 / landscape_px[1] as f64;
        let otw_aspect = otw[0] as f64 / otw[1] as f64;
        assert!((src_aspect - otw_aspect).abs() < 0.01);

        let (ipad_px, ipad_ratio) = capped_surface_size([2048, 2732], 2.0, true);
        assert!(u64::from(ipad_px[0]) * u64::from(ipad_px[1]) <= HANDHELD_MAX_PIXELS);
        assert!(ipad_ratio <= HANDHELD_MAX_PIXEL_RATIO);
    }

    #[test]
    fn window_pos_maps_proportionally_to_capped_surface() {
        let mapped = map_window_pos_to_surface([645.0, 1398.0], [1290, 2796], [645, 1398]);
        assert_eq!(mapped, [322.5, 699.0]);
        let invalid = map_window_pos_to_surface([f64::NAN, f64::INFINITY], [100, 100], [50, 50]);
        assert_eq!(invalid, [0.0, 0.0]);
    }
}
