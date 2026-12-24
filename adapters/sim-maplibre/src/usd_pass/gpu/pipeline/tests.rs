use wgpu::naga::{front::wgsl, valid};

use super::{per_sample, shader_source};

#[test]
fn the_shader_that_runs_per_sample_validates_and_samples_every_varying() {
    let plain = shader_source(wgpu::TextureFormat::Rgba8UnormSrgb);
    let fine = per_sample(&plain);
    assert_eq!(fine.matches("@interpolate(perspective, sample)").count(), 9);
    assert_eq!(fine.lines().count(), plain.lines().count());
    let module = wgsl::parse_str(&fine).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&fine)));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
}
