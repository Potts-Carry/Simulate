use super::*;

/// The shader and the layout must agree on the tables. The device panics when they don't.
#[test]
fn the_ground_shader_takes_the_tables() -> Result<(), Box<dyn std::error::Error>> {
    let gpu = crate::tests::gpu::validation_gpu()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let _pipelines = crate::atmosphere::sky_pass::SkyPassPipelines::new(&gpu.device, format, 1);
    let _tables = Tables::new(&gpu.device);
    Ok(())
}

#[test]
fn the_eye_is_found_in_both_tables() {
    let eye = Eye {
        at: [0.5223, 0.3521],
        lat: 46.7_f64.to_radians(),
        radius_m: 6_371_000.0,
    };
    let regions = ZOOMS.map(|zoom| Region::around(eye.at, zoom));
    let places = ShadePlaces::new(&eye, regions, 1_500.0);
    for (table, region) in places.tables.iter().zip(regions) {
        assert!((table[0] - 0.5).abs() < 0.04 && (table[1] - 0.5).abs() < 0.04);
        // A whole table is as wide as its cells together.
        let width_m = eye.cell_m(region) * SIDE as f64;
        assert!((f64::from(table[2]) * width_m - 1.0).abs() < 1e-6);
        assert_eq!(table[3], 1_500.0);
    }
    assert_eq!(places.map[1], 1.0);
    assert_eq!(ShadePlaces::default().map[1], 0.0);
}
