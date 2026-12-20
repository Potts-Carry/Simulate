//! Minimalist instanced renderer for animal-inspired flocking and schooling scenes.
//!
//! Deliberately decoupled from `sim-flock`: callers supply packed [`FlockInstance`]
//! POD structs (position relative to camera, orientation, bank angle, phase, and
//! linear colour), optional predator instances, and optional wake ribbon triangles.
//! Supports `4×` MSAA offscreen showcase captures and `1×` interactive windows over
//! the same reversed-Z infinite-far camera convention used by the rest of `sim-render`.

use bytemuck::{Pod, Zeroable, cast_slice};
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use self::geometry::{build_aquatic_fusiform, build_avian_chevron, build_predator_delta};
use self::pipelines::{FlockPipelines, build_uniforms, create_uniform_layout};
use crate::RenderError;

mod geometry;
mod pipelines;
mod target;
#[cfg(test)]
mod tests;

pub use target::FlockTarget;

/// Default sRGB colour format for offscreen flock targets.
pub const FLOCK_COLOUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Per-agent GPU instance payload (64 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct FlockInstance {
    /// Camera-relative position in metres.
    pub pos_rel: [f32; 3],
    /// Uniform silhouette scale factor (half-length / half-span scale in metres).
    pub scale: f32,
    /// Unit forward heading vector in world space.
    pub forward: [f32; 3],
    /// Additional bank roll angle in radians applied around `forward` (`0.0` if `up` is already banked).
    pub bank_rad: f32,
    /// Reference dorsal up vector in world space.
    pub up: [f32; 3],
    /// Wing-flap or caudal-undulation phase in radians.
    pub phase: f32,
    /// Linear-light RGBA tint (`a` is usually `1.0`).
    pub color_rgba: [f32; 4],
}

/// One triangle-list vertex for translucent predator wake / attack-vector ribbons.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct FlockTrailVertex {
    /// Camera-relative position in metres.
    pub pos_rel: [f32; 3],
    /// Linear-light colour with alpha opacity.
    pub color_rgba: [f32; 4],
}

/// Minimalist procedural silhouette family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlockBodyKind {
    /// Swept-back dihedral V-wing starling dart.
    AvianChevron,
    /// Countershaded pelagic diamond-spindle fish with forked caudal fin.
    AquaticFusiform,
    /// Aggressive swept-delta predator dart (falcon / pelagic hunter).
    PredatorDelta,
}

impl FlockBodyKind {
    pub(super) const fn shader_id(self) -> f32 {
        match self {
            Self::AvianChevron => 0.0,
            Self::AquaticFusiform => 1.0,
            Self::PredatorDelta => 2.0,
        }
    }
}

/// Procedural fullscreen atmospheric or underwater backdrop mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlockBackdropMode {
    /// Warm amber-peach-rose dusk horizon fading to deep twilight indigo with soft ridge silhouette.
    AvianDuskSky,
    /// Deep cobalt-navy ocean fading up to sunlit turquoise Snell's window with god-rays and bokeh.
    PelagicOcean,
    /// Clean dark slate-navy scientific contrast backdrop.
    CleanLab,
}

impl FlockBackdropMode {
    pub(super) const fn shader_id(self) -> f32 {
        match self {
            Self::AvianDuskSky => 0.0,
            Self::PelagicOcean => 1.0,
            Self::CleanLab => 2.0,
        }
    }
}

/// Camera and lighting parameters for one rendered flock frame.
#[derive(Clone, Copy, Debug)]
pub struct FlockFrameParams {
    /// Camera world position in metres (instances passed to the pass are already camera-relative).
    pub eye_m: Vec3,
    /// Look-at target in world space metres.
    pub target_m: Vec3,
    /// World up hint (typically `+Y`).
    pub up_hint: Vec3,
    /// Vertical field of view in radians.
    pub fov_y_rad: f32,
    /// Near clip distance in metres (infinite far reversed-Z).
    pub z_near_m: f32,
    /// Direction vector pointing toward the sun or overhead ocean surface light.
    pub sun_dir: Vec3,
    /// Exponential atmospheric / pelagic depth fog density (`1 / metres`).
    pub fog_density: f32,
    /// Linear fog colour override (`None` uses mode-matched dusk/ocean/lab default).
    pub fog_color: Option<[f32; 3]>,
    /// Linear ambient fill colour (`None` uses mode-matched default).
    pub ambient_color: Option<[f32; 3]>,
    /// Directional sunlight / surface beam intensity scalar.
    pub sun_intensity: f32,
    /// Procedural wing-flap or tail-undulation amplitude.
    pub flap_amp: f32,
    /// Grazing Fresnel rim-light strength.
    pub rim_strength: f32,
    /// Exposure multiplier before ACES filmic tone-mapping.
    pub exposure: f32,
    /// Elapsed simulation time in seconds (drives subtle sky wisps / ocean rays).
    pub time_s: f32,
    /// Primary flock silhouette geometry.
    pub body_kind: FlockBodyKind,
    /// Procedural background mode.
    pub backdrop: FlockBackdropMode,
}

impl Default for FlockFrameParams {
    fn default() -> Self {
        Self {
            eye_m: Vec3::new(0.0, 12.0, 68.0),
            target_m: Vec3::ZERO,
            up_hint: Vec3::Y,
            fov_y_rad: 42.0_f32.to_radians(),
            z_near_m: 0.25,
            sun_dir: Vec3::new(0.55, 0.16, -0.82).normalize(),
            fog_density: 0.0042,
            fog_color: None,
            ambient_color: None,
            sun_intensity: 1.35,
            flap_amp: 0.16,
            rim_strength: 0.85,
            exposure: 1.0,
            time_s: 0.0,
            body_kind: FlockBodyKind::AvianChevron,
            backdrop: FlockBackdropMode::AvianDuskSky,
        }
    }
}

/// Camera-relative right-handed orthonormal basis and reversed-Z projection matrix.
#[derive(Clone, Copy, Debug)]
pub struct FlockCameraBasis {
    /// Camera right unit vector.
    pub right: Vec3,
    /// Camera up unit vector.
    pub up: Vec3,
    /// Camera forward unit vector.
    pub forward: Vec3,
    /// Infinite-far reversed-Z view-projection matrix (camera sits at origin).
    pub view_proj: Mat4,
    /// `tan(fov_y / 2)`.
    pub tan_half_fov_y: f32,
    /// Viewport width / height aspect ratio.
    pub aspect: f32,
}

/// Builds a camera-relative infinite-far reversed-Z projection basis (`z = 1` at `z_near`, `z = 0` at infinity).
#[must_use]
pub fn build_camera_basis(params: &FlockFrameParams, aspect: f32) -> FlockCameraBasis {
    let raw_fwd = params.target_m - params.eye_m;
    let forward = if raw_fwd.length_squared() > 1e-8 {
        raw_fwd.normalize()
    } else {
        Vec3::NEG_Z
    };
    let mut up_hint = if params.up_hint.length_squared() > 1e-8 {
        params.up_hint.normalize()
    } else {
        Vec3::Y
    };
    if forward.dot(up_hint).abs() > 0.99 {
        up_hint = if forward.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
    }
    let right = forward.cross(up_hint).normalize();
    let up = right.cross(forward).normalize();
    let safe_aspect = aspect.max(0.05);
    let tan_half_fov_y = (params.fov_y_rad.clamp(0.1, 2.2) * 0.5).tan().max(1e-4);
    let f = 1.0 / tan_half_fov_y;
    let fx = f / safe_aspect;
    let z_near = params.z_near_m.max(0.02);

    let view_proj = Mat4::from_cols(
        Vec4::new(right.x * fx, up.x * f, 0.0, forward.x),
        Vec4::new(right.y * fx, up.y * f, 0.0, forward.y),
        Vec4::new(right.z * fx, up.z * f, 0.0, forward.z),
        Vec4::new(0.0, 0.0, z_near, 0.0),
    );
    FlockCameraBasis {
        right,
        up,
        forward,
        view_proj,
        tan_half_fov_y,
        aspect: safe_aspect,
    }
}

struct MeshBuffer {
    buffer: wgpu::Buffer,
    vertex_count: u32,
}

impl MeshBuffer {
    fn upload(device: &wgpu::Device, label: &str, verts: &[geometry::FlockVertex]) -> Self {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: cast_slice(verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Self {
            buffer,
            vertex_count: u32::try_from(verts.len()).unwrap_or(0),
        }
    }
}

/// Shared stateless renderer for instanced minimalist flock/school silhouettes.
pub struct FlockPass {
    layout: wgpu::BindGroupLayout,
    pipelines: FlockPipelines,
    avian: MeshBuffer,
    aquatic: MeshBuffer,
    predator: MeshBuffer,
    color_format: wgpu::TextureFormat,
    sample_count: u32,
}

impl FlockPass {
    /// Compiles and validates the flock rendering pipelines for `color_format` and `sample_count` (`1` or `4`).
    pub async fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Result<Self, RenderError> {
        let sample_count = if sample_count >= 4 { 4 } else { 1 };
        let layout = create_uniform_layout(device);
        let pipelines = FlockPipelines::build(device, &layout, color_format, sample_count).await?;
        let avian = MeshBuffer::upload(device, "flock avian mesh", &build_avian_chevron());
        let aquatic = MeshBuffer::upload(device, "flock aquatic mesh", &build_aquatic_fusiform());
        let predator = MeshBuffer::upload(device, "flock predator mesh", &build_predator_delta());
        Ok(Self {
            layout,
            pipelines,
            avian,
            aquatic,
            predator,
            color_format,
            sample_count,
        })
    }

    /// Allocates an offscreen [`FlockTarget`] matching this pass's format and MSAA sample count.
    pub fn create_target(
        &self,
        device: &wgpu::Device,
        size_px: [u32; 2],
    ) -> Result<FlockTarget, RenderError> {
        FlockTarget::new(
            device,
            &self.layout,
            size_px,
            self.color_format,
            self.sample_count,
        )
    }

    /// Uploads frame data and encodes backdrop + prey flock + predator + trail ribbons into `encoder`.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_pass(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut FlockTarget,
        params: &FlockFrameParams,
        instances: &[FlockInstance],
        predators: &[FlockInstance],
        trails: &[FlockTrailVertex],
    ) {
        let [w, h] = target.size_px();
        let aspect = w as f32 / h.max(1) as f32;
        let body_u = build_uniforms(params, aspect, params.body_kind, params.flap_amp);
        let pred_u = build_uniforms(params, aspect, FlockBodyKind::PredatorDelta, 0.14);
        target.upload_frame(
            device, queue, &body_u, &pred_u, instances, predators, trails,
        );

        let (color_view, resolve_target, store) = match target.msaa_view() {
            Some(msaa) => (msaa, Some(target.view()), wgpu::StoreOp::Discard),
            None => (target.view(), None, wgpu::StoreOp::Store),
        };
        self.record_draw(
            encoder,
            color_view,
            resolve_target,
            store,
            target,
            params.body_kind,
            instances.len(),
            predators.len(),
            trails.len(),
        );
    }

    /// Uploads frame data and renders directly into an external `1×` colour attachment (e.g. a swapchain view).
    #[allow(clippy::too_many_arguments)]
    pub fn encode_into_view(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut FlockTarget,
        color_view: &wgpu::TextureView,
        params: &FlockFrameParams,
        instances: &[FlockInstance],
        predators: &[FlockInstance],
        trails: &[FlockTrailVertex],
    ) {
        let [w, h] = target.size_px();
        let aspect = w as f32 / h.max(1) as f32;
        let body_u = build_uniforms(params, aspect, params.body_kind, params.flap_amp);
        let pred_u = build_uniforms(params, aspect, FlockBodyKind::PredatorDelta, 0.14);
        target.upload_frame(
            device, queue, &body_u, &pred_u, instances, predators, trails,
        );
        self.record_draw(
            encoder,
            color_view,
            None,
            wgpu::StoreOp::Store,
            target,
            params.body_kind,
            instances.len(),
            predators.len(),
            trails.len(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn record_draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        resolve_target: Option<&wgpu::TextureView>,
        store: wgpu::StoreOp,
        target: &FlockTarget,
        body_kind: FlockBodyKind,
        instance_len: usize,
        predator_len: usize,
        trail_len: usize,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("flock pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target.depth_view(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // 1. Procedural atmospheric / pelagic / lab backdrop.
        pass.set_pipeline(&self.pipelines.backdrop);
        pass.set_bind_group(0, target.uniform_bg(), &[]);
        pass.draw(0..3, 0..1);

        // 2. Instanced flock / school silhouettes.
        if let Ok(inst_count) = u32::try_from(instance_len)
            && inst_count > 0
        {
            let mesh = self.mesh_for(body_kind);
            pass.set_pipeline(&self.pipelines.body);
            pass.set_bind_group(0, target.uniform_bg(), &[]);
            pass.set_vertex_buffer(0, mesh.buffer.slice(..));
            pass.set_vertex_buffer(1, target.instance_buf().slice(..));
            pass.draw(0..mesh.vertex_count, 0..inst_count);
        }

        // 3. Instanced predator delta silhouettes.
        if let Ok(pred_count) = u32::try_from(predator_len)
            && pred_count > 0
        {
            pass.set_pipeline(&self.pipelines.body);
            pass.set_bind_group(0, target.pred_uniform_bg(), &[]);
            pass.set_vertex_buffer(0, self.predator.buffer.slice(..));
            pass.set_vertex_buffer(1, target.pred_instance_buf().slice(..));
            pass.draw(0..self.predator.vertex_count, 0..pred_count);
        }

        // 4. Translucent predator wake / attack-vector ribbon.
        let whole_tris = trail_len - trail_len % 3;
        if let Ok(trail_count) = u32::try_from(whole_tris)
            && trail_count > 0
        {
            pass.set_pipeline(&self.pipelines.trail);
            pass.set_bind_group(0, target.uniform_bg(), &[]);
            pass.set_vertex_buffer(0, target.trail_buf().slice(..));
            pass.draw(0..trail_count, 0..1);
        }
    }

    /// Convenience helper rendering one complete offscreen frame and reading back tight `RGBA8` pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn render_offscreen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &mut FlockTarget,
        params: &FlockFrameParams,
        instances: &[FlockInstance],
        predators: &[FlockInstance],
        trails: &[FlockTrailVertex],
    ) -> Result<Vec<u8>, RenderError> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("flock offscreen"),
        });
        self.encode_pass(
            device,
            queue,
            &mut encoder,
            target,
            params,
            instances,
            predators,
            trails,
        );
        queue.submit([encoder.finish()]);
        let _ = target.format();
        target.readback_rgba(device, queue)
    }

    const fn mesh_for(&self, kind: FlockBodyKind) -> &MeshBuffer {
        match kind {
            FlockBodyKind::AvianChevron => &self.avian,
            FlockBodyKind::AquaticFusiform => &self.aquatic,
            FlockBodyKind::PredatorDelta => &self.predator,
        }
    }
}
