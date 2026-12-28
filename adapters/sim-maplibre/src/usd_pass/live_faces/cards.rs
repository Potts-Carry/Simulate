//! Draws pictures that are on the graphics card already over the faces of their screens,
//! texel for texel as the processor cuts a picture in memory into faces.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use super::Place;
use crate::usd_aircraft::{BORDER_PX, Card, LIVE_FACE_PX, TILE_PX};

/// The formats a picture can have. The bytes of all of them are sRGB: a format that does not
/// say so is only read in another way.
const FORMATS: [wgpu::TextureFormat; 4] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Bgra8UnormSrgb,
    wgpu::TextureFormat::Rgba8Unorm,
    wgpu::TextureFormat::Bgra8Unorm,
];

/// What `device` has against `work`, instead of its giving up on it. A browser tells only
/// later, and leaves such work undone.
fn objection(device: &wgpu::Device, work: impl FnOnce()) -> Option<String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    work();
    match pin!(scope.pop()).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(error) => error.map(|error| error.to_string()),
        Poll::Pending => None,
    }
}

/// Why faces cannot be drawn from `texture` on `device`, if they cannot.
pub(crate) fn unfit(device: &wgpu::Device, texture: &wgpu::Texture) -> Option<String> {
    let format = texture.format();
    if !FORMATS.contains(&format) {
        return Some(format!("has the format {format:?}, not one of {FORMATS:?}"));
    }
    let flat = texture.dimension() == wgpu::TextureDimension::D2
        && texture.depth_or_array_layers() == 1
        && texture.sample_count() == 1;
    if !flat {
        return Some("is not one flat picture with one sample a pixel".to_owned());
    }
    if !texture
        .usage()
        .contains(wgpu::TextureUsages::TEXTURE_BINDING)
    {
        return Some("was not made with the usage TEXTURE_BINDING".to_owned());
    }
    // A texture of another device, or a destroyed one, shows only when it is bound.
    objection(device, || {
        let layout = layout(device);
        drop(bind(device, &layout, texture));
    })
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("live screen picture"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let finest = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("live screen picture"),
        mip_level_count: Some(1),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("live screen picture"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&finest),
        }],
    })
}

/// The pipeline that draws faces from pictures on the card, shared by all atlases.
pub(super) struct CardPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl CardPipeline {
    /// Builds the pipeline for atlases of `format`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let label = Some("live screen picture");
        let layout = layout(device);
        let module = device.create_shader_module(wgpu::include_wgsl!("cards.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sizes = [
            ("TILE_PX", f64::from(TILE_PX)),
            ("BORDER_PX", f64::from(BORDER_PX)),
        ];
        let compilation_options = wgpu::PipelineCompilationOptions {
            constants: &sizes,
            ..Default::default()
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: compilation_options.clone(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(format.into())],
                compilation_options,
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }

    /// Draws each of `faces` at its place on the finest level of `atlas`. Returns what the
    /// device has against it, which leaves all of them as they were.
    pub(super) fn draw(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        atlas: &wgpu::Texture,
        faces: &[(Place, &Card)],
    ) -> Option<String> {
        objection(device, || {
            let label = Some("live screen pictures");
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
            let target = atlas.create_view(&wgpu::TextureViewDescriptor {
                label,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            let mut bound = None;
            for (place, card) in faces {
                if bound != Some(&card.texture) {
                    pass.set_bind_group(0, &bind(device, &self.layout, &card.texture), &[]);
                    bound = Some(&card.texture);
                }
                let [x, y] = place.origin;
                let side = LIVE_FACE_PX >> place.dropped;
                pass.set_scissor_rect(x, y, side, side);
                let part = part_of(place, card);
                pass.draw(0..3, part..part + 1);
            }
            drop(pass);
            queue.submit([encoder.finish()]);
        })
    }
}

/// What the shader has to know of a face, packed into the number of its instance.
fn part_of(place: &Place, card: &Card) -> u32 {
    let [column, row] = card.tile;
    let encoded = u32::from(!card.texture.format().is_srgb());
    column | row << 8 | place.dropped << 16 | encoded << 24
}
