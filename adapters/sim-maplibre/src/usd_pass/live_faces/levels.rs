//! Averages the coarser mip levels of live faces on the GPU, from the finest one that was
//! uploaded.

/// Rows of a live face that changed on an atlas's finest level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stripe {
    /// Top left texel of the face.
    pub(super) face: [u32; 2],
    /// Side of the face, texels.
    pub(super) side: u32,
    /// The first changed row of the face, and the one after the last.
    pub(super) rows: [u32; 2],
}

impl Stripe {
    /// What of level `mip` the stripe reaches, as `[x, y, width, height]`; `None` once the
    /// face no longer covers whole texels.
    pub(super) const fn on(self, mip: u32) -> Option<[u32; 4]> {
        if self.side.trailing_zeros() < mip {
            return None;
        }
        let ([x, y], [first, end]) = (self.face, self.rows);
        let first = first >> mip;
        let rows = end.div_ceil(1 << mip) - first;
        Some([x >> mip, (y >> mip) + first, self.side >> mip, rows])
    }
}

/// The pipeline that draws a level, shared by all atlases.
pub(super) struct LevelPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl LevelPipeline {
    /// Builds the pipeline for atlases of `format`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let label = Some("live face levels");
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label,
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
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("levels.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }
}

/// One atlas level to draw, and the next finer one to draw it from.
struct Level {
    mip: u32,
    target: wgpu::TextureView,
    finer: wgpu::BindGroup,
}

/// The levels of one atlas below its finest, finest first.
pub(super) struct Levels(Vec<Level>);

impl Levels {
    /// The levels of `atlas`, to be drawn by `pipeline`.
    pub(super) fn of(
        device: &wgpu::Device,
        pipeline: &LevelPipeline,
        atlas: &wgpu::Texture,
    ) -> Self {
        let view = |mip| {
            atlas.create_view(&wgpu::TextureViewDescriptor {
                label: Some("live face level"),
                base_mip_level: mip,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let levels = (0..atlas.mip_level_count()).zip(1..atlas.mip_level_count());
        let levels = levels.map(|(finer, mip)| Level {
            mip,
            target: view(mip),
            finer: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("live face level"),
                layout: &pipeline.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(finer)),
                }],
            }),
        });
        Self(levels.collect())
    }

    /// Draws every level of `stripes` anew, each from the one before.
    pub(super) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &LevelPipeline,
        stripes: &[Stripe],
    ) {
        for level in &self.0 {
            let mut reached = stripes.iter().filter_map(|stripe| stripe.on(level.mip));
            let Some(first) = reached.next() else {
                return;
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("live face level"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &level.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline.pipeline);
            pass.set_bind_group(0, &level.finer, &[]);
            for [x, y, width, height] in std::iter::once(first).chain(reached) {
                pass.set_scissor_rect(x, y, width, height);
                pass.draw(0..3, 0..1);
            }
        }
    }
}
