//! Synthetic runway with 14 cm inset lamps, a thin ridge and a cabin edge.
//! Reversed depth on the ground is affine in screen y for this level camera.

use super::{Bench, HEIGHT, LAMP_DEPTH, NEAR, Photo, TestResult, View, texture};

fn source(view: &View) -> String {
    let height = LAMP_DEPTH * (3_f32.to_radians().tan() + view.grade) + 0.14;
    let focal = view.focal();
    let grade = view.grade;
    let horizon = HEIGHT / 2;
    format!(
        r#"
@vertex
fn vs(@builtin(vertex_index) id: u32) -> @builtin(position) vec4<f32> {{
    let p = vec2<f32>(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4<f32>(2.0 * p - 1.0, 0.0, 1.0);
}}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 {{
    let x = u32(p.x);
    let y = u32(p.y);
    if ((x == 144u && y == 141u) || (x == 48u && y >= 143u)) {{
        return {NEAR} / 2.0;
    }}
    if ((x == 80u && y == 141u) || (x == 112u && y >= 143u)) {{
        return {NEAR} / 650.0;
    }}
    let slope = (p.y - {horizon}.0) / {focal} + {grade:?};
    return max(0.0, {NEAR} * slope / {height});
}}
"#
    )
}

pub(super) fn render(bench: &Bench, view: &View, samples: u32) -> wgpu::Texture {
    let device = &bench.device;
    let format = wgpu::TextureFormat::Depth32Float;
    let tex = texture(
        device,
        format,
        samples,
        wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lamp depth test"),
        source: wgpu::ShaderSource::Wgsl(source(view).into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lamp depth test"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &tex.create_view(&Default::default()),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    bench.queue.submit([encoder.finish()]);
    tex
}

pub(super) fn check_pixels(clear: &Photo, ground: &Photo) -> TestResult {
    let unlit = ground.pixel(0, 0)?;
    assert_eq!(unlit, [51, 51, 51, 102]);
    // The lower samples hit pavement tens of metres before the emitter.
    let [below, ..] = ground.pixel(16, 143)?;
    assert!(below > 54, "no visible lower halo ({below})");
    for y in 138..=145 {
        assert_eq!(clear.pixel(16, y)?, ground.pixel(16, y)?, "flat halo y={y}");
    }
    // A foreground pixel only under the halo should mask just that pixel.
    for x in [48, 112] {
        assert_eq!(ground.pixel(x, 143)?, unlit);
        assert_eq!(ground.pixel(x, 141)?, clear.pixel(x, 141)?);
        assert_ne!(ground.pixel(x, 141)?, unlit);
    }
    // Just the centre texel behind a ridge or cockpit blocks the entire PSF.
    // The zero-intensity lamp must give the same exact result.
    for x in [80, 144, 176] {
        for dx in x - 3..=x + 3 {
            for y in 138..=145 {
                assert_eq!(
                    ground.pixel(dx, y)?,
                    unlit,
                    "leak from lamp {x} at {dx},{y}"
                );
            }
        }
    }
    let [red, green, blue, a] = ground.pixel(208, 141)?;
    let [rr, gg, bb, aa] = ground.pixel(240, 141)?;
    assert!(red > 190 && green < 90 && blue < 90);
    assert!(rr >= red && gg > 190 && bb > blue);
    assert_eq!([a, aa], [102, 102]);
    Ok(())
}
