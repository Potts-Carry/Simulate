//! Pipeline and bind-group-layout builders for `ATMOSPHERE_SKY_PASS` and depth resolve.

use std::num::NonZeroU64;

use super::super::{gpu::UNIFORM_BYTES, ground_textures::GroundTextures};

/// Depth of the nearest surface in a pixel and the share of the pixel that it covers.
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
const DEPTH_RESOLVE_MS_SHADER: &str = include_str!("../depth_resolve_ms.wgsl");
const DEPTH_RESOLVE_1X_SHADER: &str = include_str!("../depth_resolve_1x.wgsl");
const SKY_TERRAIN_SHADER: &str = concat!(
    include_str!("../uniform.wgsl"),
    include_str!("../surface.wgsl"),
    include_str!("../sunlight.wgsl"),
    include_str!("../mountain_shade.wgsl"),
    include_str!("../terrain_shadow.wgsl"),
    include_str!("../../water/shore_domain.wgsl"),
    include_str!("../terrain_material.wgsl"),
    include_str!("../ground_detail.wgsl"),
    include_str!("../sky_terrain.wgsl"),
    include_str!("../lightning.wgsl"),
    include_str!("../cloud_field.wgsl"),
    include_str!("../cumulus.wgsl")
);
const BLIT_SRGB_SHADER: &str = include_str!("../blit_srgb.wgsl");

/// Compiled GPU pipelines for `ATMOSPHERE_SKY_PASS` and shared depth resolve.
pub(crate) struct SkyPassPipelines {
    pub(crate) depth_resolve_ms_layout: wgpu::BindGroupLayout,
    pub(crate) depth_resolve_ms_pipe: wgpu::RenderPipeline,
    pub(crate) depth_resolve_1x_layout: wgpu::BindGroupLayout,
    pub(crate) depth_resolve_1x_pipe: wgpu::RenderPipeline,
    pub(crate) empty_coast: wgpu::TextureView,
    pub(crate) sky_layout: wgpu::BindGroupLayout,
    pub(crate) sky_pipe: wgpu::RenderPipeline,
    pub(crate) blit_layout: wgpu::BindGroupLayout,
    pub(crate) blit_pipe: wgpu::RenderPipeline,
}

impl SkyPassPipelines {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let (depth_resolve_ms_layout, depth_resolve_ms_pipe) =
            build_depth_resolve(device, true, DEPTH_RESOLVE_MS_SHADER);
        let (depth_resolve_1x_layout, depth_resolve_1x_pipe) =
            build_depth_resolve(device, false, DEPTH_RESOLVE_1X_SHADER);

        let sky_layout = sky_bind_group_layout(device);
        let sky_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmo sky terrain"),
            bind_group_layouts: &[Some(&sky_layout)],
            immediate_size: 0,
        });
        let sky_src = format!(
            "const TARGET_ENCODES: bool = {};\n{SKY_TERRAIN_SHADER}",
            format.is_srgb()
        );
        let sky_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmo sky terrain"),
            source: wgpu::ShaderSource::Wgsl(sky_src.into()),
        });
        let sky_pipe = build_fullscreen_pipe(
            device,
            "atmo sky terrain",
            &sky_pipe_layout,
            &sky_mod,
            wgpu::TextureFormat::Rgba16Float,
            1,
        );

        let blit_layout = blit_bind_group_layout(device);
        let blit_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmo blit srgb"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let blit_src = format!(
            "const TARGET_ENCODES: bool = {};\n{BLIT_SRGB_SHADER}",
            format.is_srgb()
        );
        let blit_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmo blit srgb"),
            source: wgpu::ShaderSource::Wgsl(blit_src.into()),
        });
        let blit_pipe = build_fullscreen_pipe(
            device,
            "atmo blit srgb",
            &blit_pipe_layout,
            &blit_mod,
            format,
            samples,
        );

        Self {
            empty_coast: crate::water::empty_coast(device),
            depth_resolve_ms_layout,
            depth_resolve_ms_pipe,
            depth_resolve_1x_layout,
            depth_resolve_1x_pipe,
            sky_layout,
            sky_pipe,
            blit_layout,
            blit_pipe,
        }
    }

    pub(crate) fn resolve_depth(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_texture: &wgpu::Texture,
        dst_view: &wgpu::TextureView,
    ) {
        let depth_only_view = depth_texture.create_view(&wgpu::TextureViewDescriptor {
            aspect: wgpu::TextureAspect::DepthOnly,
            ..Default::default()
        });
        let msaa = depth_texture.sample_count() > 1;
        let (layout, pipe) = if msaa {
            (&self.depth_resolve_ms_layout, &self.depth_resolve_ms_pipe)
        } else {
            (&self.depth_resolve_1x_layout, &self.depth_resolve_1x_pipe)
        };
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmo depth resolve"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&depth_only_view),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("atmo_depth_resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn build_depth_resolve(
    device: &wgpu::Device,
    multisampled: bool,
    wgsl: &str,
) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo depth resolve"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled,
            },
            count: None,
        }],
    });
    let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("atmo depth resolve"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("atmo depth resolve"),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let pipe = build_fullscreen_pipe(
        device,
        "atmo depth resolve",
        &pipe_layout,
        &module,
        DEPTH_FORMAT,
        1,
    );
    (layout, pipe)
}

fn sky_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex_f = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let tex_nf = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let samp_f = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    };
    let [depth, compare] = super::super::sunlight::layout(11, wgpu::ShaderStages::FRAGMENT);
    let [cumulus, places] = super::super::cumulus::layout(15, wgpu::ShaderStages::FRAGMENT);
    let [tiles, along] = GroundTextures::layout(17);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo sky terrain"),
        entries: &[
            cumulus,
            places,
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(UNIFORM_BYTES as u64),
                },
                count: None,
            },
            depth,
            compare,
            tex_f(1),
            tex_nf(2),
            tex_f(13),
            tex_f(14),
            tex_f(3),
            tex_f(4),
            tex_f(5),
            tiles,
            along,
            super::super::mountain_shade::layout(19),
            wgpu::BindGroupLayoutEntry {
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                ..tex_f(10)
            },
            samp_f(6),
            samp_f(7),
            samp_f(8),
            wgpu::BindGroupLayoutEntry {
                binding: 9,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
        ],
    })
}

fn blit_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("atmo blit srgb"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

pub(crate) fn build_fullscreen_pipe(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    build_fullscreen_targets(device, label, layout, module, [format], samples)
}

pub(in super::super) fn build_fullscreen_targets<const N: usize>(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    formats: [wgpu::TextureFormat; N],
    samples: u32,
) -> wgpu::RenderPipeline {
    fullscreen_entry(device, label, layout, module, formats, samples, "fs_main")
}

pub(in super::super) fn fullscreen_entry<const N: usize>(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    formats: [wgpu::TextureFormat; N],
    samples: u32,
    entry: &str,
) -> wgpu::RenderPipeline {
    let targets = formats.map(|format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: samples,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

#[test]
fn sky_terrain_shader_validates() -> Result<(), String> {
    crate::tests::validate_shader(DEPTH_RESOLVE_1X_SHADER)?;
    crate::tests::validate_shader(DEPTH_RESOLVE_MS_SHADER)?;
    for encoded in [false, true] {
        let source = format!("const TARGET_ENCODES: bool = {encoded};\n{SKY_TERRAIN_SHADER}");
        crate::tests::validate_shader(&source)?;
    }
    Ok(())
}

#[test]
fn terrain_scale_and_rock_lift_require_a_resolved_sunlit_outcrop()
-> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        SKY_TERRAIN_SHADER,
        r"
        let x = vec3<f32>(1.0, 0.0, 0.0);
        let y = vec3<f32>(0.0, 1.0, 0.0);
        let up = vec3<f32>(0.0, 0.0, 1.0);
        if (abs(terrain_texel(x, y) - 1.0) > 0.001) { return 1u; }
        if (abs(terrain_texel(x + up, y + up) - sqrt(3.0)) > 0.001) { return 2u; }
        if (terrain_texel(x, y + up * 50000.0) != MATERIAL_LIMIT_M) { return 3u; }
        let n = vec3<f32>(0.8, 0.0, 0.6);
        let rock = vec4<f32>(1.0, 0.0, 0.0, 0.0);
        let dark = vec3<f32>(0.032, 0.031, 0.029);
        let lift = rock_lift(dark, rock, n, 650.0, n, 1.0);
        if (lift < 0.23 || lift > 0.241) { return 4u; }
        if (rock_lift(dark, rock, n, 650.0, n, 0.85) != 0.0) { return 5u; }
        if (rock_lift(dark, rock, n, 650.0, vec3<f32>(-0.8, 0.0, 0.6), 1.0) != 0.0) { return 6u; }
        if (rock_lift(dark, rock, n, 650.0, x, 1.0) != 0.0) { return 7u; }
        if (rock_lift(dark, rock, up, 650.0, up, 1.0) != 0.0) { return 8u; }
        if (rock_lift(dark, rock, n, 12.0, n, 1.0) != 0.0) { return 9u; }
        if (rock_lift(dark, rock * 0.5, n, 650.0, n, 1.0) != 0.0) { return 10u; }
        if (rock_lift(dark, rock + rock.wxyz, n, 650.0, n, 1.0) != 0.0) { return 11u; }
        if (rock_lift(dark, rock + rock.zwxy, n, 650.0, n, 1.0) != 0.0) { return 12u; }
        if (rock_lift(dark, rock + rock.yzwx, n, 650.0, n, 1.0) != 0.0) { return 13u; }
        if (rock_lift(dark + 0.006 * y, rock, n, 650.0, n, 1.0) != 0.0) { return 14u; }
        if (rock_lift(dark * 6.0, rock, n, 650.0, n, 1.0) != 0.0) { return 15u; }
        if (rock_lift(dark * 0.0, rock, n, 650.0, n, 1.0) != 0.0) { return 16u; }
        let coast = vec4<f32>(20.0, 80.0, 80.0, 80.0);
        if (rock_clearance(coast) != 0.0 || rock_clearance(coast.yzwx) != 0.0) { return 17u; }
        if (rock_clearance(coast.zwxy) != 0.0 || rock_clearance(coast.wxyz) != 0.0) { return 18u; }
        if (rock_clearance(vec4<f32>(80.0)) != 1.0) { return 19u; }
        let white = vec3<f32>(0.9);
        if (abs(photographic_bed(white, 1.0, 0.0) - 1.43) > 0.001) { return 20u; }
        let sand = vec3<f32>(0.98, 0.78, 0.52);
        if (abs(photographic_bed(sand, 1.0, 0.0) - 2.33) > 0.001) { return 21u; }
        if (photographic_bed(dark, 1.0, 0.0) != 0.0) { return 22u; }
        if (photographic_bed(white, 0.0, 0.0) != 0.0 || photographic_bed(white, 1.0, -20.0) != 0.0) { return 23u; }
        if (photographic_bed(sand.grb, 1.0, 0.0) > 0.72) { return 24u; }
    ",
    )
}

// Straight down on calm water, or with the sun right behind the viewer, two of the
// directions in a reflection are equal, and rounding puts their cosine just above one.
#[test]
fn equal_directions_give_a_finite_reflection() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check_complete(
        &format!("const TARGET_ENCODES: bool = false;\n{SKY_TERRAIN_SHADER}"),
        r"
        for (var i = 1u; i < 4000u; i++) {
            let turn = 0.37 * f32(i);
            let v = normalize(vec3<f32>(cos(turn), sin(turn), 0.2 + 0.001 * f32(i)));
            let light = glint(vec3<f32>(0.0, 0.0, 1.0), v, v, 0.14);
            if ((bitcast<u32>(light) & 0x7f800000u) == 0x7f800000u) { return 1u; }
            let facing = pow(grazing(dot(v, v)), 5.0);
            if ((bitcast<u32>(facing) & 0x7f800000u) == 0x7f800000u) { return 2u; }
        }
        if (grazing(1.0000002) != 0.0 || grazing(0.0) != 1.0) { return 3u; }
        ",
    )
}

#[test]
fn zero_weight_skips_the_noise_volume_and_bed_uses_unmodified_rgb() -> Result<(), String> {
    use wgpu::naga::Statement;
    let source = format!("const TARGET_ENCODES: bool = false;\n{SKY_TERRAIN_SHADER}");
    let (module, _) = crate::tests::validate_shader(&source)?;
    let (_, noise) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("material_noise"))
        .ok_or("missing procedural filter")?;
    let mut guarded = false;
    let mut sampled = false;
    for stmt in noise.body.iter() {
        guarded |= crate::tests::shader_math::returns_at_zero(noise, stmt, 1);
        if let Statement::Call { function, .. } = stmt {
            let f = module
                .functions
                .try_get(*function)
                .map_err(|e| e.to_string())?;
            if f.name.as_deref() == Some("cloud_noise") {
                assert!(guarded, "volume sample before the early return");
                sampled = true;
            }
        }
    }
    assert!(sampled);
    let fragment = module
        .entry_points
        .iter()
        .find(|e| e.name == "fs_main")
        .ok_or("missing terrain fragment")?;
    let mut classification = None;
    let mut bed = None;
    for stmt in fragment.function.body.iter() {
        if let Statement::Call {
            function,
            arguments,
            ..
        } = stmt
        {
            let f = module
                .functions
                .try_get(*function)
                .map_err(|e| e.to_string())?;
            match f.name.as_deref() {
                Some("ground_material") => classification = arguments.get(2),
                Some("photographic_bed") => bed = arguments.first(),
                _ => {}
            }
        }
    }
    assert!(classification.is_some());
    assert_eq!(classification, bed, "both paths must use the same photo");
    Ok(())
}
