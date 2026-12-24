//! Only the opaque, two-sided cockpit shell occludes the water pass.
//! Use the direct view's matrices and mesh layout. This pipeline uses no
//! textures or lighting and writes reciprocal clip distance to a scratch view.

pub(super) fn pipeline(
    device: &wgpu::Device,
    draws: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("cockpit silhouette"),
        bind_group_layouts: &[Some(draws)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cockpit silhouette"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_cabin"),
            buffers: &[Some(crate::usd_pass::vertex::vertex_layout())],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_cabin"),
            targets: &[Some(wgpu::ColorTargetState {
                format: crate::atmosphere::sky_pass::DEPTH_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::RED,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
