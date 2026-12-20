//! Interactive real-time flocking and schooling viewer invoked via `--flock-demo [preset]`.
//!
//! Controls:
//! - `1`–`7`: switch between all 7 bio-inspired presets
//! - `P`: toggle predator attack (peregrine dive / pelagic slash)
//! - `Space`: pause / resume simulation
//! - `R`: reset current preset & camera orbit
//! - `W/A/S/D` or arrow keys / left-drag: orbit camera; scroll wheel: zoom

use std::sync::Arc;
use std::time::Instant;

use sim_flock::{DEFAULT_AGENT_COUNT, FlockPreset, FlockWorld};
use sim_render::{FlockPass, FlockTarget};
use tracing::{error, info};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::error::AppSimError;
use crate::flock_showcase::convert::{
    FlockVisualFrame, build_frame_params, pack_visual_frame, preset_look,
};

const DEMO_SEED: u64 = 2026_0519;

/// Launches the interactive flocking demo window starting at `preset`.
pub fn run_flock_demo(preset: FlockPreset) -> Result<(), AppSimError> {
    let event_loop = EventLoop::new().map_err(|err| AppSimError::Screenshot {
        detail: format!("creating demo event loop: {err}"),
    })?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = FlockDemoApp::new(preset)?;
    event_loop
        .run_app(&mut app)
        .map_err(|err| AppSimError::Screenshot {
            detail: format!("demo event loop error: {err}"),
        })?;
    Ok(())
}

struct DemoGpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pass: FlockPass,
    target: FlockTarget,
}

impl DemoGpu {
    async fn new(window: Arc<Window>) -> Result<Self, AppSimError> {
        let size = window.inner_size();
        let w = size.width.max(1);
        let h = size.height.max(1);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window)
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("creating demo surface: {err}"),
            })?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("requesting demo adapter: {err}"),
            })?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("flock demo device"),
                ..Default::default()
            })
            .await
            .map_err(|err| AppSimError::Screenshot {
                detail: format!("requesting demo device: {err}"),
            })?;
        let mut config =
            surface
                .get_default_config(&adapter, w, h)
                .ok_or_else(|| AppSimError::Screenshot {
                    detail: "surface offers no default config".to_owned(),
                })?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(srgb) = caps.formats.iter().copied().find(|f| f.is_srgb()) {
            config.format = srgb;
        }
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);

        let pass = FlockPass::new(&device, config.format, 1).await?;
        let target = pass.create_target(&device, [w, h])?;
        Ok(Self {
            surface,
            device,
            queue,
            config,
            pass,
            target,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        if let Ok(next) = self.pass.create_target(&self.device, [width, height]) {
            self.target = next;
        }
    }
}

struct FlockDemoApp {
    world: FlockWorld,
    preset: FlockPreset,
    window: Option<Arc<Window>>,
    gpu: Option<DemoGpu>,
    visual: FlockVisualFrame,
    azimuth: f32,
    elevation: f32,
    zoom: f32,
    paused: bool,
    dragging: bool,
    last_cursor: Option<(f64, f64)>,
    last_frame: Instant,
    title_timer: f32,
    fps_ema: f32,
}

impl FlockDemoApp {
    fn new(preset: FlockPreset) -> Result<Self, AppSimError> {
        let world = FlockWorld::new(preset, DEFAULT_AGENT_COUNT, DEMO_SEED).map_err(|err| {
            AppSimError::Screenshot {
                detail: format!("initializing flock demo: {err}"),
            }
        })?;
        let look = preset_look(preset);
        Ok(Self {
            world,
            preset,
            window: None,
            gpu: None,
            visual: FlockVisualFrame {
                instances: Vec::new(),
                predators: Vec::new(),
                trails: Vec::new(),
            },
            azimuth: look.cam_azimuth,
            elevation: look.cam_elevation,
            zoom: 1.0,
            paused: false,
            dragging: false,
            last_cursor: None,
            last_frame: Instant::now(),
            title_timer: 0.0,
            fps_ema: 60.0,
        })
    }

    fn switch_preset(&mut self, preset: FlockPreset) {
        let Ok(next) = FlockWorld::new(preset, DEFAULT_AGENT_COUNT, DEMO_SEED) else {
            return;
        };
        let look = preset_look(preset);
        self.preset = preset;
        self.world = next;
        self.azimuth = look.cam_azimuth;
        self.elevation = look.cam_elevation;
        self.zoom = 1.0;
        info!(preset = preset.label(), "switched flock demo preset");
    }

    fn render_frame(&mut self) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0005, 0.05);
        self.last_frame = now;
        let inst_fps = 1.0 / dt;
        self.fps_ema = self.fps_ema * 0.9 + inst_fps * 0.1;

        if !self.paused {
            self.world.step(1.0 / 60.0);
        }

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let params = build_frame_params(&self.world, self.azimuth, self.elevation, self.zoom);
        pack_visual_frame(&self.world, params.eye_m, &mut self.visual);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("flock demo frame"),
            });
        gpu.pass.encode_into_view(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &mut gpu.target,
            &view,
            &params,
            &self.visual.instances,
            &self.visual.predators,
            &self.visual.trails,
        );
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);

        self.title_timer += dt;
        if self.title_timer >= 0.25 {
            self.title_timer = 0.0;
            if let Some(win) = &self.window {
                let m = self.world.compute_metrics();
                win.set_title(&format!(
                    "Simulate Flock Demo | {} | N={} | {:.0} FPS | P={:.2} M={:.2} | 1-7 Preset, P Pred, Space Pause",
                    self.preset.label(),
                    self.world.len(),
                    self.fps_ema,
                    m.polarization,
                    m.milling_rotation,
                ));
            }
        }
    }

    fn handle_key(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) {
        match code {
            KeyCode::Escape => event_loop.exit(),
            KeyCode::Digit1 => self.switch_preset(FlockPreset::StarlingMurmurationRibbon),
            KeyCode::Digit2 => self.switch_preset(FlockPreset::StarlingTurnWaveIsm),
            KeyCode::Digit3 => self.switch_preset(FlockPreset::FalconPredatorSplit),
            KeyCode::Digit4 => self.switch_preset(FlockPreset::FishMillingTorus),
            KeyCode::Digit5 => self.switch_preset(FlockPreset::FishFountainVacuole),
            KeyCode::Digit6 => self.switch_preset(FlockPreset::FishParallelStream),
            KeyCode::Digit7 => self.switch_preset(FlockPreset::ClassicBoidsBaseline),
            KeyCode::KeyP => self.world.toggle_predator(),
            KeyCode::Space => self.paused = !self.paused,
            KeyCode::KeyR => self.switch_preset(self.preset),
            KeyCode::KeyA | KeyCode::ArrowLeft => self.azimuth -= 0.08,
            KeyCode::KeyD | KeyCode::ArrowRight => self.azimuth += 0.08,
            KeyCode::KeyW | KeyCode::ArrowUp => self.elevation = (self.elevation + 0.06).min(1.45),
            KeyCode::KeyS | KeyCode::ArrowDown => {
                self.elevation = (self.elevation - 0.06).max(-1.25);
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for FlockDemoApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Simulate Flock Demo")
            .with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(err) => {
                error!(%err, "failed creating flock demo window");
                event_loop.exit();
                return;
            }
        };
        match pollster::block_on(DemoGpu::new(Arc::clone(&window))) {
            Ok(gpu) => {
                self.gpu = Some(gpu);
                self.window = Some(window);
            }
            Err(err) => {
                error!(%err, "failed initializing flock demo GPU");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.handle_key(code, event_loop);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = state == ElementState::Pressed;
                if !self.dragging {
                    self.last_cursor = None;
                }
            }
            WindowEvent::CursorMoved { position, .. } if self.dragging => {
                if let Some((lx, ly)) = self.last_cursor {
                    self.azimuth -= (position.x - lx) as f32 * 0.0055;
                    self.elevation =
                        (self.elevation + (position.y - ly) as f32 * 0.0045).clamp(-1.25, 1.45);
                }
                self.last_cursor = Some((position.x, position.y));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => dy,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 * 0.04,
                };
                self.zoom = (self.zoom * (1.0 - y * 0.08)).clamp(0.42, 3.2);
            }
            WindowEvent::RedrawRequested => self.render_frame(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(win) = &self.window {
            win.request_redraw();
        }
    }
}
