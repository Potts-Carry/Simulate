//! Run small numeric checks against the production WGSL functions. Always
//! validate the probe, including on CI hosts without a compute adapter.

use std::error::Error;
use wgpu::naga::{BinaryOperator, Expression, Function, Literal, Statement};

/// Check the actual IR guard, including the weight argument and exact zero.
pub(crate) fn returns_at_zero(f: &Function, stmt: &Statement, weight: u32) -> bool {
    let Statement::If {
        condition, accept, ..
    } = stmt
    else {
        return false;
    };
    let Ok(Expression::Binary {
        op: BinaryOperator::LessEqual,
        left,
        right,
    }) = f.expressions.try_get(*condition)
    else {
        return false;
    };
    matches!(f.expressions.try_get(*left), Ok(Expression::FunctionArgument(i)) if *i == weight)
        && matches!(
            f.expressions.try_get(*right),
            Ok(Expression::Literal(Literal::F32(0.0)))
        )
        && matches!(accept.last(), Some(Statement::Return { .. }))
}

/// Validate WGSL and translate each entry point to Metal on macOS.
pub(crate) fn validate_probe(source: &str) -> Result<(), Box<dyn Error>> {
    let (module, info) = super::validate_shader(source)?;
    // The Metal code generator also works when the sandbox has no adapter.
    #[cfg(target_os = "macos")]
    {
        use wgpu::naga::back::msl;
        let options = msl::Options {
            lang_version: (2, 3),
            ..Default::default()
        };
        let (_, translation) = msl::write_string(&module, &info, &options, &Default::default())?;
        for entry in translation.entry_point_names {
            entry?;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (module, info);
    Ok(())
}

/// Each check returns its case number on failure, or falls through on success.
pub(crate) fn check(shader: &str, checks: &str) -> Result<(), Box<dyn Error>> {
    check_complete(
        &format!("const TARGET_ENCODES: bool = true;\n{shader}"),
        checks,
    )
}

/// Run a probe on a module that already includes its target-format declarations.
pub(crate) fn check_complete(shader: &str, checks: &str) -> Result<(), Box<dyn Error>> {
    let source = format!(
        "{shader}
         @group(0) @binding(20) var<storage, read_write> verdict: u32;
         fn cases() -> u32 {{ {checks} return 0xffffffffu; }}
         @compute @workgroup_size(1) fn verify_math() {{ verdict = cases(); }}"
    );
    validate_probe(&source)?;
    let Some(gpu) = super::gpu::try_host_gpu() else {
        tracing::info!("No GPU available for numeric shader probe");
        return Ok(());
    };
    let device = &gpu.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shader math"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("verify_math"),
        compilation_options: Default::default(),
        cache: None,
    });
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage,
            mapped_at_creation: false,
        })
    };
    let output = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 20,
            resource: output.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &read, 0, 4);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    read.map_async(wgpu::MapMode::Read, .., move |result| {
        let _sent = tx.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let case = bytemuck::pod_read_unaligned::<u32>(&read.get_mapped_range(..)?);
    assert_eq!(case, u32::MAX, "shader math case {case}");
    Ok(())
}
