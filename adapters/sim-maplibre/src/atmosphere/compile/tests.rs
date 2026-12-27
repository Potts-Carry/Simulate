use super::checked;

fn module(device: &wgpu::Device, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("checked"),
        source: wgpu::ShaderSource::Wgsl(source.to_owned().into()),
    })
}

#[test]
fn what_the_device_refuses_is_returned_and_does_not_reach_its_handler()
-> Result<(), Box<dyn std::error::Error>> {
    // Without a handler of its own, a device panics on an error that nobody caught.
    let gpu = crate::tests::gpu::validation_gpu()?;
    let refused = checked(&gpu.device, || module(&gpu.device, "fn broken( {"));
    assert!(refused.is_err());
    let built = checked(&gpu.device, || module(&gpu.device, "fn fine() {}"));
    assert!(built.is_ok(), "an earlier refusal must not stick");
    Ok(())
}
