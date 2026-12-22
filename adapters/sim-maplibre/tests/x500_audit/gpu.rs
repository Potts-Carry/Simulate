//! Offscreen `wgpu` 3-light PBR audit harness reusing `usd_pass/shading.wgsl`.

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use sim_core::AirframeArticulation;
use sim_maplibre::{PartRole, PartSurface, SlotCameraRole, UsdAircraftAsset};
use wgpu::util::DeviceExt;

#[path = "gpu_io.rs"]
mod gpu_io;

pub(super) use gpu_io::read_texture_png;
use gpu_io::{pipeline, skin_layout, targets, uniform_layout, upload_skin};

const AUDIT_WGSL: &str = concat!(
    "const TARGET_ENCODES: bool = true;\n",
    include_str!("../../src/usd_pass/shading.wgsl"),
    include_str!("audit.wgsl"),
);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct GpuVertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    occlusion: f32,
    tangent: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    key_dir: [f32; 4],
    key_col: [f32; 4],
    rim_dir: [f32; 4],
    rim_col: [f32; 4],
    fill_col: [f32; 4],
    sky_top: [f32; 4],
    sky_hor: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawUniform {
    model: [[f32; 4]; 4],
    base_color: [f32; 4],
    emissive: [f32; 4],
    params: [f32; 4],
    detail: [f32; 4],
    soot: [f32; 4],
}

#[derive(Clone, Copy)]
pub(super) struct Regime {
    pub(super) key_dir: [f32; 3],
    pub(super) key_col: [f32; 3],
    pub(super) rim_dir: [f32; 3],
    pub(super) rim_col: [f32; 3],
    pub(super) fill_col: [f32; 3],
    pub(super) sky_top: [f32; 3],
    pub(super) sky_hor: [f32; 3],
}

pub(super) struct Shot<'a> {
    pub(super) name: &'a str,
    pub(super) eye: [f32; 3],
    pub(super) target: [f32; 3],
    pub(super) fov_deg: f32,
    pub(super) regime: Regime,
    pub(super) art: AirframeArticulation,
}

pub(super) struct AuditRig {
    u_layout: wgpu::BindGroupLayout,
    skin_bg: wgpu::BindGroup,
    bg_pipe: wgpu::RenderPipeline,
    op_pipe: wgpu::RenderPipeline,
    gl_pipe: wgpu::RenderPipeline,
    meshes: Vec<(wgpu::Buffer, wgpu::Buffer, u32)>,
}

impl AuditRig {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asset: &UsdAircraftAsset,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("x500 audit"),
            source: wgpu::ShaderSource::Wgsl(AUDIT_WGSL.into()),
        });
        let u_layout = uniform_layout(device);
        let s_layout = skin_layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("audit pl"),
            bind_group_layouts: &[Some(&u_layout), Some(&s_layout)],
            immediate_size: 0,
        });
        let skin_bg = upload_skin(device, queue, &s_layout, asset);
        let meshes = asset
            .parts()
            .iter()
            .map(|p| {
                let verts: Vec<GpuVertex> = p
                    .vertices
                    .iter()
                    .map(|v| GpuVertex {
                        position: v.position,
                        normal: v.normal,
                        uv: v.uv,
                        occlusion: v.occlusion,
                        tangent: v.tangent,
                    })
                    .collect();
                let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("vb"),
                    contents: bytemuck::cast_slice(&verts),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("ib"),
                    contents: bytemuck::cast_slice(&p.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                (vb, ib, p.indices.len() as u32)
            })
            .collect();
        Self {
            u_layout,
            skin_bg,
            bg_pipe: pipeline(device, &pl, &shader, "vs_bg", "fs_bg", None, false),
            op_pipe: pipeline(device, &pl, &shader, "vs", "fs_opaque", None, true),
            gl_pipe: pipeline(
                device,
                &pl,
                &shader,
                "vs",
                "fs_glass",
                Some(wgpu::BlendState::ALPHA_BLENDING),
                false,
            ),
            meshes,
        }
    }
}

pub(super) fn create_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let adapter = pollster::block_on(
        wgpu::Instance::default().request_adapter(&wgpu::RequestAdapterOptions::default()),
    )
    .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

pub(super) fn render_shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rig: &AuditRig,
    asset: &UsdAircraftAsset,
    shot: &Shot<'_>,
    size: [u32; 2],
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let (color, depth) = targets(device, size);
    let (cv, dv) = (
        color.create_view(&Default::default()),
        depth.create_view(&Default::default()),
    );
    let fb = frame_buffer(device, shot, size);
    let bg_u = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bgu"),
        contents: bytemuck::bytes_of(&DrawUniform {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [0.0; 4],
            emissive: [0.0; 4],
            params: [0.0; 4],
            detail: [0.0; 4],
            soot: [0.0; 4],
        }),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bg_bg = draw_bind_group(device, &rig.u_layout, &fb, &bg_u);
    let draws = asset.evaluate_draws(&shot.art, SlotCameraRole::External);
    let (mut opaque, mut glass) = (Vec::new(), Vec::new());
    for d in &draws {
        let Some(p) = asset.parts().get(d.part_index) else {
            continue;
        };
        if p.role == PartRole::PropellerDisc {
            continue;
        }
        let kind = if p.surface == PartSurface::Skin {
            5.0
        } else {
            0.0
        };
        let db = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("db"),
            contents: bytemuck::bytes_of(&DrawUniform {
                model: d.part_to_aircraft.as_mat4().to_cols_array_2d(),
                base_color: [
                    p.material.diffuse_rgb[0],
                    p.material.diffuse_rgb[1],
                    p.material.diffuse_rgb[2],
                    d.opacity,
                ],
                emissive: [
                    p.material.emissive_rgb[0] * d.emissive_scale,
                    p.material.emissive_rgb[1] * d.emissive_scale,
                    p.material.emissive_rgb[2] * d.emissive_scale,
                    p.material.metallic,
                ],
                params: [p.material.roughness, 0.0, 0.0, kind],
                detail: [0.0; 4],
                soot: [0.0; 4],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = draw_bind_group(device, &rig.u_layout, &fb, &db);
        if p.role == PartRole::CabinGlass {
            glass.push((d.part_index, bg));
        } else {
            opaque.push((d.part_index, bg));
        }
    }
    submit_pass(device, queue, rig, (&cv, &dv), &bg_bg, &opaque, &glass);
    read_texture_png(
        device,
        queue,
        &color,
        size,
        &out_dir.join(format!("{}.png", shot.name)),
    )
}

fn submit_pass(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rig: &AuditRig,
    (cv, dv): (&wgpu::TextureView, &wgpu::TextureView),
    bg_bg: &wgpu::BindGroup,
    opaque: &[(usize, wgpu::BindGroup)],
    glass: &[(usize, wgpu::BindGroup)],
) {
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("x500"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: cv,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(1, &rig.skin_bg, &[]);
        pass.set_pipeline(&rig.bg_pipe);
        pass.set_bind_group(0, bg_bg, &[]);
        pass.draw(0..3, 0..1);
        for (pipe, list) in [(&rig.op_pipe, opaque), (&rig.gl_pipe, glass)] {
            pass.set_pipeline(pipe);
            for (idx, bg) in list {
                if let Some((vb, ib, count)) = rig.meshes.get(*idx) {
                    pass.set_bind_group(0, bg, &[]);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*count, 0, 0..1);
                }
            }
        }
    }
    queue.submit([enc.finish()]);
}

fn frame_buffer(device: &wgpu::Device, shot: &Shot<'_>, size: [u32; 2]) -> wgpu::Buffer {
    let (eye, target) = (Vec3::from_array(shot.eye), Vec3::from_array(shot.target));
    let up = if (target - eye).normalize().z.abs() > 0.96 {
        Vec3::Y
    } else {
        Vec3::Z
    };
    let vp = glam::camera::rh::proj::directx::perspective_infinite_reverse(
        shot.fov_deg.to_radians(),
        size[0] as f32 / size[1] as f32,
        0.02,
    ) * glam::camera::rh::view::look_at_mat4(eye, target - eye, up);
    let r = shot.regime;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("fb"),
        contents: bytemuck::bytes_of(&FrameUniform {
            view_proj: vp.to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            key_dir: [r.key_dir[0], r.key_dir[1], r.key_dir[2], 0.0],
            key_col: [r.key_col[0], r.key_col[1], r.key_col[2], 0.0],
            rim_dir: [r.rim_dir[0], r.rim_dir[1], r.rim_dir[2], 0.0],
            rim_col: [r.rim_col[0], r.rim_col[1], r.rim_col[2], 0.0],
            fill_col: [r.fill_col[0], r.fill_col[1], r.fill_col[2], 0.0],
            sky_top: [r.sky_top[0], r.sky_top[1], r.sky_top[2], 0.0],
            sky_hor: [r.sky_hor[0], r.sky_hor[1], r.sky_hor[2], 0.0],
        }),
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

fn draw_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    fb: &wgpu::Buffer,
    db: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("dbg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: fb.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: db.as_entire_binding(),
            },
        ],
    })
}
